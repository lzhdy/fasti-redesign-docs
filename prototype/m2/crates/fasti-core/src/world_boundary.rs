use std::collections::VecDeque;

use crate::clock::LogicalClock;
use crate::event::{
    Event, Payload, KIND_WORLD_ACTION, KIND_WORLD_EVENT, MODULE_ACTION, MODULE_NEURAL, MODULE_WORLD,
};
use crate::ports::PortError;

pub const WORLD_PROTOCOL_VERSION: u16 = 1;
pub const DEFAULT_ENVIRONMENT_OBSERVER_ID: u16 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum WorldObserverRole {
    Environment = 1,
    Other = 2,
    Observer = 3,
}

impl WorldObserverRole {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub fn try_from_code(code: u16) -> Result<Self, PortError> {
        match code {
            1 => Ok(Self::Environment),
            2 => Ok(Self::Other),
            3 => Ok(Self::Observer),
            _ => Err(PortError::InvalidInput),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldInputRequest {
    pub observer_id: u16,
    pub observer_role: WorldObserverRole,
    pub threat: f64,
    pub content: u64,
    pub correlation_id: u32,
}

impl WorldInputRequest {
    pub const fn environment(threat: f64, content: u64) -> Self {
        Self {
            observer_id: DEFAULT_ENVIRONMENT_OBSERVER_ID,
            observer_role: WorldObserverRole::Environment,
            threat,
            content,
            correlation_id: 0,
        }
    }

    pub const fn other(observer_id: u16, threat: f64, content: u64, correlation_id: u32) -> Self {
        Self {
            observer_id,
            observer_role: WorldObserverRole::Other,
            threat,
            content,
            correlation_id,
        }
    }

    pub const fn observer(
        observer_id: u16,
        threat: f64,
        content: u64,
        correlation_id: u32,
    ) -> Self {
        Self {
            observer_id,
            observer_role: WorldObserverRole::Observer,
            threat,
            content,
            correlation_id,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldInput {
    pub source: u16,
    pub kind: u16,
    pub payload: Payload,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldAction {
    pub candidate_id: u32,
    pub kind: u16,
    pub reversible: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldOutcome {
    pub delivered: bool,
    pub evidence: u64,
}

pub trait WorldPort {
    fn perceive(&mut self) -> Result<Option<WorldInput>, PortError>;
    fn act(&mut self, action: WorldAction) -> Result<WorldOutcome, PortError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldActionReceipt {
    pub delivered: bool,
    pub evicted_output: bool,
    pub sequence: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldEnvelopeMeta {
    pub protocol_version: u16,
    pub observer_id: u16,
    pub observer_role: WorldObserverRole,
    pub correlation_id: u32,
}

#[derive(Debug)]
pub struct WorldBoundary {
    input_capacity: usize,
    inputs: VecDeque<Event>,
    output_capacity: usize,
    outputs: VecDeque<Event>,
    accepted_inputs: u64,
    rejected_inputs: u64,
    delivered_actions: u64,
    rejected_actions: u64,
    evicted_outputs: u64,
}

impl WorldBoundary {
    pub fn new(capacity: usize) -> Self {
        Self::with_capacities(capacity, capacity)
    }

    pub fn with_capacities(input_capacity: usize, output_capacity: usize) -> Self {
        Self {
            input_capacity,
            inputs: VecDeque::with_capacity(input_capacity),
            output_capacity,
            outputs: VecDeque::with_capacity(output_capacity),
            accepted_inputs: 0,
            rejected_inputs: 0,
            delivered_actions: 0,
            rejected_actions: 0,
            evicted_outputs: 0,
        }
    }

    pub fn inject(
        &mut self,
        clock: &mut LogicalClock,
        request: WorldInputRequest,
    ) -> Result<Event, PortError> {
        self.validate_input(request)?;
        if self.input_capacity == 0 || self.inputs.len() >= self.input_capacity {
            self.rejected_inputs = self.rejected_inputs.saturating_add(1);
            return Err(PortError::Capacity);
        }

        let event = clock.make_event(
            MODULE_WORLD,
            MODULE_NEURAL,
            KIND_WORLD_EVENT,
            encode_world_payload(request),
        );
        self.inputs.push_back(event);
        self.accepted_inputs = self.accepted_inputs.saturating_add(1);
        Ok(event)
    }

    pub fn perceive_event(&mut self) -> Option<Event> {
        self.inputs.pop_front()
    }

    pub fn accept_action(&mut self, action: Event) -> Result<WorldActionReceipt, PortError> {
        self.validate_action(&action)?;
        if self.output_capacity == 0 {
            self.rejected_actions = self.rejected_actions.saturating_add(1);
            return Err(PortError::Capacity);
        }

        let evicted_output = if self.outputs.len() >= self.output_capacity {
            self.outputs.pop_front();
            self.evicted_outputs = self.evicted_outputs.saturating_add(1);
            true
        } else {
            false
        };
        self.outputs.push_back(action);
        self.delivered_actions = self.delivered_actions.saturating_add(1);
        Ok(WorldActionReceipt {
            delivered: true,
            evicted_output,
            sequence: self.delivered_actions,
        })
    }

    pub fn validate_action(&mut self, action: &Event) -> Result<(), PortError> {
        if action.source != MODULE_ACTION
            || action.target != MODULE_WORLD
            || action.kind != KIND_WORLD_ACTION
            || action.payload.word(0) == 0
        {
            self.rejected_actions = self.rejected_actions.saturating_add(1);
            return Err(PortError::InvalidInput);
        }
        Ok(())
    }

    pub fn outputs(&self) -> impl Iterator<Item = &Event> {
        self.outputs.iter()
    }

    pub fn drain_outputs(&mut self) -> Vec<Event> {
        self.outputs.drain(..).collect()
    }

    pub fn pending_len(&self) -> usize {
        self.inputs.len()
    }

    pub fn output_len(&self) -> usize {
        self.outputs.len()
    }

    pub const fn input_capacity(&self) -> usize {
        self.input_capacity
    }

    pub const fn output_capacity(&self) -> usize {
        self.output_capacity
    }

    pub const fn accepted_inputs(&self) -> u64 {
        self.accepted_inputs
    }

    pub const fn rejected_inputs(&self) -> u64 {
        self.rejected_inputs
    }

    pub const fn delivered_actions(&self) -> u64 {
        self.delivered_actions
    }

    pub const fn rejected_actions(&self) -> u64 {
        self.rejected_actions
    }

    pub const fn evicted_outputs(&self) -> u64 {
        self.evicted_outputs
    }

    fn validate_input(&mut self, request: WorldInputRequest) -> Result<(), PortError> {
        if request.observer_id == 0
            || !request.threat.is_finite()
            || !(0.0..=1.0).contains(&request.threat)
        {
            self.rejected_inputs = self.rejected_inputs.saturating_add(1);
            return Err(PortError::InvalidInput);
        }
        Ok(())
    }
}

impl WorldPort for WorldBoundary {
    fn perceive(&mut self) -> Result<Option<WorldInput>, PortError> {
        match self.perceive_event() {
            Some(event) => {
                let meta = decode_world_envelope(event.payload)?;
                Ok(Some(WorldInput {
                    source: meta.observer_id,
                    kind: meta.observer_role.code(),
                    payload: event.payload,
                }))
            }
            None => Ok(None),
        }
    }

    fn act(&mut self, action: WorldAction) -> Result<WorldOutcome, PortError> {
        if action.candidate_id == 0 || action.kind == 0 {
            self.rejected_actions = self.rejected_actions.saturating_add(1);
            return Err(PortError::InvalidInput);
        }
        if self.output_capacity == 0 || self.outputs.len() >= self.output_capacity {
            self.rejected_actions = self.rejected_actions.saturating_add(1);
            return Err(PortError::Capacity);
        }
        self.delivered_actions = self.delivered_actions.saturating_add(1);
        Ok(WorldOutcome {
            delivered: true,
            evidence: self.delivered_actions,
        })
    }
}

pub fn encode_world_payload(request: WorldInputRequest) -> Payload {
    let observer = u64::from(request.observer_role.code()) | (u64::from(request.observer_id) << 16);
    let protocol = u64::from(WORLD_PROTOCOL_VERSION) | (u64::from(request.correlation_id) << 32);
    Payload::new(
        request.threat.to_bits(),
        request.content,
        observer,
        protocol,
    )
}

pub fn decode_world_envelope(payload: Payload) -> Result<WorldEnvelopeMeta, PortError> {
    let protocol_version = payload.word(3) as u16;
    if protocol_version != WORLD_PROTOCOL_VERSION {
        return Err(PortError::InvalidInput);
    }
    let observer_role = WorldObserverRole::try_from_code(payload.word(2) as u16)?;
    let observer_id = (payload.word(2) >> 16) as u16;
    if observer_id == 0 {
        return Err(PortError::InvalidInput);
    }
    let correlation_id = (payload.word(3) >> 32) as u32;
    Ok(WorldEnvelopeMeta {
        protocol_version,
        observer_id,
        observer_role,
        correlation_id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_envelope_is_queued_and_decoded_in_fifo_order() {
        let mut clock = LogicalClock::new();
        let mut boundary = WorldBoundary::new(4);
        let first = boundary
            .inject(&mut clock, WorldInputRequest::other(7, 0.25, 42, 99))
            .unwrap();
        let second = boundary
            .inject(&mut clock, WorldInputRequest::observer(8, 0.0, 43, 100))
            .unwrap();

        assert_eq!(boundary.pending_len(), 2);
        assert_eq!(boundary.perceive_event(), Some(first));
        let event = boundary.perceive_event().expect("second event");
        assert_eq!(event, second);
        let meta = decode_world_envelope(event.payload).unwrap();
        assert_eq!(meta.observer_id, 8);
        assert_eq!(meta.observer_role, WorldObserverRole::Observer);
        assert_eq!(meta.correlation_id, 100);
        assert_eq!(meta.protocol_version, WORLD_PROTOCOL_VERSION);
        assert_eq!(boundary.pending_len(), 0);
    }

    #[test]
    fn invalid_inputs_are_rejected_before_event_ids_are_consumed() {
        let mut clock = LogicalClock::new();
        let mut boundary = WorldBoundary::new(2);
        let invalid_observer = WorldInputRequest {
            observer_id: 0,
            observer_role: WorldObserverRole::Environment,
            threat: 0.1,
            content: 1,
            correlation_id: 0,
        };
        assert_eq!(
            boundary.inject(&mut clock, invalid_observer),
            Err(PortError::InvalidInput)
        );
        assert_eq!(
            boundary.inject(&mut clock, WorldInputRequest::environment(f64::NAN, 2),),
            Err(PortError::InvalidInput)
        );
        assert_eq!(
            boundary.inject(&mut clock, WorldInputRequest::environment(1.01, 3),),
            Err(PortError::InvalidInput)
        );
        let event = boundary
            .inject(&mut clock, WorldInputRequest::environment(0.1, 4))
            .unwrap();
        assert_eq!(event.id, 1);
        assert_eq!(boundary.accepted_inputs(), 1);
        assert_eq!(boundary.rejected_inputs(), 3);
    }

    #[test]
    fn input_queue_is_bounded() {
        let mut clock = LogicalClock::new();
        let mut boundary = WorldBoundary::new(1);
        boundary
            .inject(&mut clock, WorldInputRequest::environment(0.1, 1))
            .unwrap();
        assert_eq!(
            boundary.inject(&mut clock, WorldInputRequest::environment(0.2, 2)),
            Err(PortError::Capacity)
        );
        assert_eq!(boundary.pending_len(), 1);
    }

    #[test]
    fn action_output_validates_envelope_and_evicts_oldest() {
        let mut clock = LogicalClock::new();
        let mut boundary = WorldBoundary::with_capacities(2, 1);
        let valid = clock.make_event(
            MODULE_ACTION,
            MODULE_WORLD,
            KIND_WORLD_ACTION,
            Payload::new(1, 0, 2, 0),
        );
        let receipt = boundary.accept_action(valid).unwrap();
        assert!(receipt.delivered);
        assert!(!receipt.evicted_output);

        let next = clock.make_event(
            MODULE_ACTION,
            MODULE_WORLD,
            KIND_WORLD_ACTION,
            Payload::new(2, 0, 2, 0),
        );
        let receipt = boundary.accept_action(next).unwrap();
        assert!(receipt.evicted_output);
        assert_eq!(boundary.outputs().copied().collect::<Vec<_>>(), [next]);
        assert_eq!(boundary.evicted_outputs(), 1);

        let wrong_target = clock.make_event(
            MODULE_ACTION,
            MODULE_NEURAL,
            KIND_WORLD_ACTION,
            Payload::new(3, 0, 2, 0),
        );
        assert_eq!(
            boundary.accept_action(wrong_target),
            Err(PortError::InvalidInput)
        );
        let zero_id = clock.make_event(
            MODULE_ACTION,
            MODULE_WORLD,
            KIND_WORLD_ACTION,
            Payload::new(0, 0, 2, 0),
        );
        assert_eq!(
            boundary.accept_action(zero_id),
            Err(PortError::InvalidInput)
        );
        assert_eq!(boundary.rejected_actions(), 2);
    }

    #[test]
    fn world_port_trait_rejects_invalid_contract_action() {
        let mut boundary = WorldBoundary::new(2);
        assert_eq!(
            WorldPort::act(
                &mut boundary,
                WorldAction {
                    candidate_id: 0,
                    kind: 1,
                    reversible: true,
                }
            ),
            Err(PortError::InvalidInput)
        );
        let outcome = WorldPort::act(
            &mut boundary,
            WorldAction {
                candidate_id: 1,
                kind: 1,
                reversible: true,
            },
        )
        .unwrap();
        assert!(outcome.delivered);
        assert_eq!(outcome.evidence, 1);
    }
}
