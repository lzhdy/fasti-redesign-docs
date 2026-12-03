//! M29 deterministic neural plane.
//!
//! This module owns fast event subscription routing, bounded neuromodulator
//! parameters, arousal/autonomic state, salience and the fixed protective
//! reflex decision. It contains no storage, I/O, long-term memory, personality
//! labels or high-level decision logic.

use std::collections::VecDeque;

use crate::event::{
    KIND_NEURAL_AUTONOMIC_CHANGED, KIND_NEURAL_MODE_BROADCAST, KIND_NEURAL_REFLEX,
    KIND_NEURAL_SALIENCE,
};
use crate::port_contracts::NeuralSignal;
use crate::ports::PortError;

pub const MAX_NEURAL_SUBSCRIBERS: usize = 64;
pub const NEURAL_MAILBOX_CAPACITY: usize = 64;
pub const NEURAL_MODULATOR_COUNT: usize = 4;
pub const NEURAL_BASELINE_BP: u16 = 5_000;
pub const NEURAL_SALIENCE_THRESHOLD_BP: u16 = 5_000;
pub const NEURAL_REFLEX_THREAT_THRESHOLD_BP: u16 = 8_000;
pub const NEURAL_REFLEX_ACTION_KIND_CODE: u16 = 2;
pub const NEURAL_REFLEX_STATE: u16 = 1;
pub const NEURAL_MODE_DECAY_STEP_BP: u16 = 250;
pub const NEURAL_AUTONOMIC_DECAY_STEP_BP: u16 = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Neuromodulator {
    Dopamine = 0,
    Serotonin = 1,
    Norepinephrine = 2,
    Acetylcholine = 3,
}

impl Neuromodulator {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub const fn from_code(code: u16) -> Option<Self> {
        match code {
            0 => Some(Self::Dopamine),
            1 => Some(Self::Serotonin),
            2 => Some(Self::Norepinephrine),
            3 => Some(Self::Acetylcholine),
            _ => None,
        }
    }

    const fn reflex_value_bp(self) -> u16 {
        match self {
            Self::Dopamine => 6_000,
            Self::Serotonin => 3_000,
            Self::Norepinephrine => 9_000,
            Self::Acetylcholine => 7_000,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NeuromodulatorSnapshot {
    pub dopamine_bp: u16,
    pub serotonin_bp: u16,
    pub norepinephrine_bp: u16,
    pub acetylcholine_bp: u16,
}

impl Default for NeuromodulatorSnapshot {
    fn default() -> Self {
        Self {
            dopamine_bp: NEURAL_BASELINE_BP,
            serotonin_bp: NEURAL_BASELINE_BP,
            norepinephrine_bp: NEURAL_BASELINE_BP,
            acetylcholine_bp: NEURAL_BASELINE_BP,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AutonomicSnapshot {
    pub sympathetic_bp: u16,
    pub parasympathetic_bp: u16,
    pub arousal_bp: u16,
}

impl Default for AutonomicSnapshot {
    fn default() -> Self {
        Self {
            sympathetic_bp: NEURAL_BASELINE_BP,
            parasympathetic_bp: NEURAL_BASELINE_BP,
            arousal_bp: NEURAL_BASELINE_BP,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NeuralPlaneSnapshot {
    pub modulators: NeuromodulatorSnapshot,
    pub autonomic: AutonomicSnapshot,
    pub subscriber_count: usize,
    pub signals_published: u64,
    pub handler_faults: u64,
    pub salience_signals: u64,
    pub reflex_count: u64,
    pub last_reflex_ns: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NeuralFaultReason {
    HandlerFault = 0,
    MailboxFull = 1,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NeuralFault {
    pub subscriber_id: u32,
    pub event_kind: u16,
    pub reason: NeuralFaultReason,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeuralDeliveryReport {
    pub delivered_subscriber_ids: Vec<u32>,
    pub faults: Vec<NeuralFault>,
}

impl NeuralDeliveryReport {
    pub fn delivered_count(&self) -> usize {
        self.delivered_subscriber_ids.len()
    }

    pub fn fault_count(&self) -> usize {
        self.faults.len()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NeuralModeBroadcast {
    pub modulator: Neuromodulator,
    pub value_bp: u16,
    pub reason_code: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NeuralAutonomicBroadcast {
    pub sympathetic_bp: u16,
    pub parasympathetic_bp: u16,
    pub arousal_bp: u16,
    pub reason_code: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NeuralSalienceBroadcast {
    pub salience_bp: u16,
    pub reason_code: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NeuralReflexRequest {
    pub parent_event_id: u32,
    pub threat_bp: u16,
    pub now_ns: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NeuralReflexDecision {
    pub parent_event_id: u32,
    pub salience_bp: u16,
    pub action_kind_code: u16,
    pub reflex_state: u16,
    pub reason_code: u16,
    pub modes: [NeuralModeBroadcast; NEURAL_MODULATOR_COUNT],
    pub autonomic: NeuralAutonomicBroadcast,
    pub time_ns: u64,
}

#[derive(Debug)]
struct NeuralSubscription {
    id: u32,
    kind: u16,
    mailbox: VecDeque<NeuralSignal>,
    handler_faulty: bool,
    delivered: u64,
}

#[derive(Debug)]
pub struct NeuralPlane {
    next_subscriber_id: u32,
    subscriptions: Vec<NeuralSubscription>,
    modulators: [u16; NEURAL_MODULATOR_COUNT],
    sympathetic_bp: u16,
    parasympathetic_bp: u16,
    arousal_bp: u16,
    signals_published: u64,
    handler_faults: u64,
    salience_signals: u64,
    reflex_count: u64,
    last_reflex_ns: u64,
}

impl Default for NeuralPlane {
    fn default() -> Self {
        Self::new()
    }
}

impl NeuralPlane {
    pub fn new() -> Self {
        Self {
            next_subscriber_id: 1,
            subscriptions: Vec::new(),
            modulators: [NEURAL_BASELINE_BP; NEURAL_MODULATOR_COUNT],
            sympathetic_bp: NEURAL_BASELINE_BP,
            parasympathetic_bp: NEURAL_BASELINE_BP,
            arousal_bp: NEURAL_BASELINE_BP,
            signals_published: 0,
            handler_faults: 0,
            salience_signals: 0,
            reflex_count: 0,
            last_reflex_ns: 0,
        }
    }

    pub fn subscribe(&mut self, kind: u16) -> Result<u32, PortError> {
        if kind == 0 {
            return Err(PortError::InvalidInput);
        }
        if self.subscriptions.len() >= MAX_NEURAL_SUBSCRIBERS {
            return Err(PortError::Capacity);
        }
        let id = self.next_subscriber_id;
        self.next_subscriber_id = self
            .next_subscriber_id
            .checked_add(1)
            .ok_or(PortError::Capacity)?;
        self.subscriptions.push(NeuralSubscription {
            id,
            kind,
            mailbox: VecDeque::with_capacity(NEURAL_MAILBOX_CAPACITY),
            handler_faulty: false,
            delivered: 0,
        });
        Ok(id)
    }

    pub fn subscriber_count(&self) -> usize {
        self.subscriptions.len()
    }

    pub fn publish(&mut self, signal: NeuralSignal) -> Result<NeuralDeliveryReport, PortError> {
        if signal.source == 0 || signal.kind == 0 {
            return Err(PortError::InvalidInput);
        }
        self.signals_published = self.signals_published.saturating_add(1);
        let mut report = NeuralDeliveryReport {
            delivered_subscriber_ids: Vec::new(),
            faults: Vec::new(),
        };

        for subscription in &mut self.subscriptions {
            if subscription.kind != signal.kind {
                continue;
            }
            if subscription.handler_faulty {
                report.faults.push(NeuralFault {
                    subscriber_id: subscription.id,
                    event_kind: signal.kind,
                    reason: NeuralFaultReason::HandlerFault,
                });
                continue;
            }
            if subscription.mailbox.len() >= NEURAL_MAILBOX_CAPACITY {
                report.faults.push(NeuralFault {
                    subscriber_id: subscription.id,
                    event_kind: signal.kind,
                    reason: NeuralFaultReason::MailboxFull,
                });
                continue;
            }
            subscription.mailbox.push_back(signal);
            subscription.delivered = subscription.delivered.saturating_add(1);
            report.delivered_subscriber_ids.push(subscription.id);
        }
        self.handler_faults = self
            .handler_faults
            .saturating_add(report.fault_count() as u64);
        Ok(report)
    }

    pub fn drain(&mut self, subscriber_id: u32) -> Result<Vec<NeuralSignal>, PortError> {
        let subscription = self
            .subscriptions
            .iter_mut()
            .find(|subscription| subscription.id == subscriber_id)
            .ok_or(PortError::InvalidInput)?;
        Ok(subscription.mailbox.drain(..).collect())
    }

    pub fn set_handler_fault(&mut self, subscriber_id: u32, faulty: bool) -> Result<(), PortError> {
        let subscription = self
            .subscriptions
            .iter_mut()
            .find(|subscription| subscription.id == subscriber_id)
            .ok_or(PortError::InvalidInput)?;
        subscription.handler_faulty = faulty;
        Ok(())
    }

    pub fn delivered_count(&self, subscriber_id: u32) -> Result<u64, PortError> {
        self.subscriptions
            .iter()
            .find(|subscription| subscription.id == subscriber_id)
            .map(|subscription| subscription.delivered)
            .ok_or(PortError::InvalidInput)
    }

    pub fn set_modulator(
        &mut self,
        modulator: Neuromodulator,
        value_bp: u16,
    ) -> Result<NeuralModeBroadcast, PortError> {
        validate_bp(value_bp)?;
        self.modulators[modulator.code() as usize] = value_bp;
        Ok(NeuralModeBroadcast {
            modulator,
            value_bp,
            reason_code: KIND_NEURAL_MODE_BROADCAST,
        })
    }

    pub fn modulator(&self, modulator: Neuromodulator) -> u16 {
        self.modulators[modulator.code() as usize]
    }

    pub fn observe_salience(&mut self, threat_bp: u16) -> Option<NeuralSalienceBroadcast> {
        if threat_bp < NEURAL_SALIENCE_THRESHOLD_BP {
            return None;
        }
        self.salience_signals = self.salience_signals.saturating_add(1);
        Some(NeuralSalienceBroadcast {
            salience_bp: threat_bp,
            reason_code: KIND_NEURAL_SALIENCE,
        })
    }

    pub fn trigger_reflex(&mut self, request: NeuralReflexRequest) -> Option<NeuralReflexDecision> {
        if request.threat_bp < NEURAL_REFLEX_THREAT_THRESHOLD_BP {
            return None;
        }
        self.reflex_count = self.reflex_count.saturating_add(1);
        self.last_reflex_ns = request.now_ns;
        self.sympathetic_bp = 8_000;
        self.parasympathetic_bp = 2_000;
        self.arousal_bp = 8_000;

        let modes = [
            self.set_modulator(
                Neuromodulator::Dopamine,
                Neuromodulator::Dopamine.reflex_value_bp(),
            )
            .expect("reflex constant is valid"),
            self.set_modulator(
                Neuromodulator::Serotonin,
                Neuromodulator::Serotonin.reflex_value_bp(),
            )
            .expect("reflex constant is valid"),
            self.set_modulator(
                Neuromodulator::Norepinephrine,
                Neuromodulator::Norepinephrine.reflex_value_bp(),
            )
            .expect("reflex constant is valid"),
            self.set_modulator(
                Neuromodulator::Acetylcholine,
                Neuromodulator::Acetylcholine.reflex_value_bp(),
            )
            .expect("reflex constant is valid"),
        ];

        Some(NeuralReflexDecision {
            parent_event_id: request.parent_event_id,
            salience_bp: request.threat_bp,
            action_kind_code: NEURAL_REFLEX_ACTION_KIND_CODE,
            reflex_state: NEURAL_REFLEX_STATE,
            reason_code: KIND_NEURAL_REFLEX,
            modes,
            autonomic: NeuralAutonomicBroadcast {
                sympathetic_bp: self.sympathetic_bp,
                parasympathetic_bp: self.parasympathetic_bp,
                arousal_bp: self.arousal_bp,
                reason_code: KIND_NEURAL_AUTONOMIC_CHANGED,
            },
            time_ns: request.now_ns,
        })
    }

    pub fn advance(&mut self, ticks: u64) {
        let mode_step = NEURAL_MODE_DECAY_STEP_BP.saturating_mul(ticks.min(40) as u16);
        for value in &mut self.modulators {
            *value = approach_baseline(*value, NEURAL_BASELINE_BP, mode_step);
        }
        let autonomic_step = NEURAL_AUTONOMIC_DECAY_STEP_BP.saturating_mul(ticks.min(20) as u16);
        self.sympathetic_bp =
            approach_baseline(self.sympathetic_bp, NEURAL_BASELINE_BP, autonomic_step);
        self.parasympathetic_bp =
            approach_baseline(self.parasympathetic_bp, NEURAL_BASELINE_BP, autonomic_step);
        self.arousal_bp = approach_baseline(self.arousal_bp, NEURAL_BASELINE_BP, autonomic_step);
    }

    pub fn snapshot(&self) -> NeuralPlaneSnapshot {
        NeuralPlaneSnapshot {
            modulators: NeuromodulatorSnapshot {
                dopamine_bp: self.modulators[Neuromodulator::Dopamine.code() as usize],
                serotonin_bp: self.modulators[Neuromodulator::Serotonin.code() as usize],
                norepinephrine_bp: self.modulators[Neuromodulator::Norepinephrine.code() as usize],
                acetylcholine_bp: self.modulators[Neuromodulator::Acetylcholine.code() as usize],
            },
            autonomic: AutonomicSnapshot {
                sympathetic_bp: self.sympathetic_bp,
                parasympathetic_bp: self.parasympathetic_bp,
                arousal_bp: self.arousal_bp,
            },
            subscriber_count: self.subscriptions.len(),
            signals_published: self.signals_published,
            handler_faults: self.handler_faults,
            salience_signals: self.salience_signals,
            reflex_count: self.reflex_count,
            last_reflex_ns: self.last_reflex_ns,
        }
    }
}

fn validate_bp(value_bp: u16) -> Result<(), PortError> {
    if value_bp <= 10_000 {
        Ok(())
    } else {
        Err(PortError::InvalidInput)
    }
}

fn approach_baseline(current: u16, baseline: u16, step: u16) -> u16 {
    if current > baseline {
        current.saturating_sub(step).max(baseline)
    } else if current < baseline {
        current.saturating_add(step).min(baseline)
    } else {
        baseline
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signal(kind: u16) -> NeuralSignal {
        NeuralSignal {
            source: 2,
            kind,
            payload: crate::event::Payload::new(kind as u64, 0, 0, 0),
        }
    }

    #[test]
    fn subscriptions_receive_only_matching_event_kinds() {
        let mut plane = NeuralPlane::new();
        let first = plane.subscribe(KIND_NEURAL_REFLEX).unwrap();
        let second = plane.subscribe(KIND_NEURAL_SALIENCE).unwrap();
        let report = plane.publish(signal(KIND_NEURAL_REFLEX)).unwrap();
        assert_eq!(report.delivered_subscriber_ids, [first]);
        assert_eq!(plane.drain(first).unwrap().len(), 1);
        assert!(plane.drain(second).unwrap().is_empty());
    }

    #[test]
    fn faulty_subscriber_does_not_block_healthy_subscriber() {
        let mut plane = NeuralPlane::new();
        let faulty = plane.subscribe(KIND_NEURAL_REFLEX).unwrap();
        let healthy = plane.subscribe(KIND_NEURAL_REFLEX).unwrap();
        plane.set_handler_fault(faulty, true).unwrap();
        let report = plane.publish(signal(KIND_NEURAL_REFLEX)).unwrap();
        assert_eq!(report.delivered_subscriber_ids, [healthy]);
        assert_eq!(report.faults[0].subscriber_id, faulty);
        assert_eq!(report.faults[0].reason, NeuralFaultReason::HandlerFault);
        assert_eq!(plane.snapshot().handler_faults, 1);
        assert_eq!(plane.delivered_count(healthy).unwrap(), 1);
    }

    #[test]
    fn full_mailbox_is_reported_without_blocking_other_subscribers() {
        let mut plane = NeuralPlane::new();
        let full = plane.subscribe(KIND_NEURAL_REFLEX).unwrap();
        let healthy = plane.subscribe(KIND_NEURAL_REFLEX).unwrap();
        for _ in 0..NEURAL_MAILBOX_CAPACITY {
            plane.publish(signal(KIND_NEURAL_REFLEX)).unwrap();
        }
        plane.drain(healthy).unwrap();
        let report = plane.publish(signal(KIND_NEURAL_REFLEX)).unwrap();
        assert_eq!(report.delivered_subscriber_ids, [healthy]);
        assert_eq!(report.faults[0].subscriber_id, full);
        assert_eq!(report.faults[0].reason, NeuralFaultReason::MailboxFull);
        assert_eq!(plane.drain(full).unwrap().len(), NEURAL_MAILBOX_CAPACITY);
    }

    #[test]
    fn invalid_subscription_and_signal_are_rejected() {
        let mut plane = NeuralPlane::new();
        assert_eq!(plane.subscribe(0), Err(PortError::InvalidInput));
        let mut invalid = signal(1);
        invalid.source = 0;
        assert_eq!(plane.publish(invalid), Err(PortError::InvalidInput));
    }

    #[test]
    fn modulator_rejects_out_of_range_and_returns_broadcast() {
        let mut plane = NeuralPlane::new();
        assert_eq!(
            plane.set_modulator(Neuromodulator::Dopamine, 10_001),
            Err(PortError::InvalidInput)
        );
        let broadcast = plane
            .set_modulator(Neuromodulator::Acetylcholine, 7_200)
            .unwrap();
        assert_eq!(broadcast.modulator, Neuromodulator::Acetylcholine);
        assert_eq!(plane.modulator(Neuromodulator::Acetylcholine), 7_200);
    }

    #[test]
    fn reflex_requires_threshold_and_sets_deterministic_state() {
        let mut first = NeuralPlane::new();
        assert!(first
            .trigger_reflex(NeuralReflexRequest {
                parent_event_id: 1,
                threat_bp: NEURAL_REFLEX_THREAT_THRESHOLD_BP - 1,
                now_ns: 10,
            })
            .is_none());
        let decision = first
            .trigger_reflex(NeuralReflexRequest {
                parent_event_id: 1,
                threat_bp: NEURAL_REFLEX_THREAT_THRESHOLD_BP,
                now_ns: 10,
            })
            .unwrap();
        assert_eq!(decision.action_kind_code, NEURAL_REFLEX_ACTION_KIND_CODE);
        assert_eq!(decision.reflex_state, NEURAL_REFLEX_STATE);
        assert_eq!(first.snapshot().reflex_count, 1);
        assert_eq!(first.snapshot().autonomic.sympathetic_bp, 8_000);
        assert_eq!(first.snapshot().modulators.norepinephrine_bp, 9_000);

        let mut second = NeuralPlane::new();
        let second_decision = second
            .trigger_reflex(NeuralReflexRequest {
                parent_event_id: 1,
                threat_bp: NEURAL_REFLEX_THREAT_THRESHOLD_BP,
                now_ns: 10,
            })
            .unwrap();
        assert_eq!(decision, second_decision);
        assert_eq!(first.snapshot(), second.snapshot());
    }

    #[test]
    fn advance_returns_state_to_baseline() {
        let mut plane = NeuralPlane::new();
        plane
            .trigger_reflex(NeuralReflexRequest {
                parent_event_id: 1,
                threat_bp: NEURAL_REFLEX_THREAT_THRESHOLD_BP,
                now_ns: 1,
            })
            .unwrap();
        plane.advance(1);
        let snapshot = plane.snapshot();
        assert_eq!(snapshot.modulators.dopamine_bp, 5_750);
        assert_eq!(snapshot.autonomic.sympathetic_bp, 7_500);
        plane.advance(100);
        let recovered = plane.snapshot();
        assert_eq!(recovered.modulators, NeuromodulatorSnapshot::default());
        assert_eq!(recovered.autonomic, AutonomicSnapshot::default());
    }
}
