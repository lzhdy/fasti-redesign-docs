pub const SOMATIC_FATIGUE_ACTION_BASE: f32 = 1.0;
pub const SOMATIC_FATIGUE_ENERGY_NUMERATOR: f32 = 0.5;
pub const SOMATIC_FATIGUE_ACTION_CAP: f32 = 20.0;
pub const SOMATIC_DAMAGE_STEP: f32 = 0.1;
pub const SOMATIC_REPAIR_STEP: f32 = 0.1;
pub const SOMATIC_SLEEP_PRESSURE_STEP: f32 = 10.0;
pub const SOMATIC_MAINTENANCE_PRESSURE_STEP: f32 = 5.0;
pub const SOMATIC_SLEEP_TRIGGER: f32 = 80.0;
pub const SOMATIC_FATIGUE_RECOVERY: f32 = 25.0;
pub const SOMATIC_SLEEP_ENERGY_RECOVERY: f32 = 25.0;
pub const SOMATIC_FATIGUE_GOAL_BLOCK: f32 = 70.0;
pub const SOMATIC_INTEGRITY_MAINTAIN_TRIGGER: f32 = 0.8;
pub const SOMATIC_INTEGRITY_RISK_BLOCK: f32 = 0.8;
pub const SOMATIC_HIGH_RISK_THRESHOLD: f32 = 0.2;
pub const SOMATIC_RATE_SCALE_BP: u16 = 10_000;
pub const SOMATIC_MAX_RATE_BP: u16 = 20_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SomaticSnapshot {
    pub energy: f32,
    pub integrity: f32,
    pub fatigue: f32,
    pub sleep_pressure: f32,
    pub current_action: u16,
    pub reflex_state: u16,
    pub reflex_updated_ns: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SomaticRegulationSnapshot {
    pub fatigue_bp: u16,
    pub sleep_pressure_bp: u16,
    pub integrity_bp: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SomaticField {
    Energy = 0,
    /// Retained as an explicit future adapter slot. No fake thermal value is stored.
    Thermal = 1,
    Integrity = 2,
    Fatigue = 3,
    SleepPressure = 4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SomaticError {
    InvalidInput,
    OutOfRange,
    UnsupportedField,
    InvalidReflexSnapshot {
        current_action: u16,
        reflex_state: u16,
    },
}

#[derive(Clone, Debug)]
pub struct SomaticState {
    energy: f32,
    integrity: f32,
    fatigue: f32,
    sleep_pressure: f32,
    current_action: u16,
    reflex_state: u16,
    reflex_updated_ns: u64,
}

impl Default for SomaticState {
    fn default() -> Self {
        Self {
            energy: 100.0,
            integrity: 1.0,
            fatigue: 0.0,
            sleep_pressure: 0.0,
            current_action: 0,
            reflex_state: 0,
            reflex_updated_ns: 0,
        }
    }
}

impl SomaticState {
    pub fn snapshot(&self) -> SomaticSnapshot {
        SomaticSnapshot {
            energy: self.energy,
            integrity: self.integrity,
            fatigue: self.fatigue,
            sleep_pressure: self.sleep_pressure,
            current_action: self.current_action,
            reflex_state: self.reflex_state,
            reflex_updated_ns: self.reflex_updated_ns,
        }
    }

    pub fn regulation_snapshot(&self) -> SomaticRegulationSnapshot {
        SomaticRegulationSnapshot {
            fatigue_bp: percentage_to_bp(self.fatigue),
            sleep_pressure_bp: percentage_to_bp(self.sleep_pressure),
            integrity_bp: unit_to_bp(self.integrity),
        }
    }

    pub fn request_change(&mut self, field: SomaticField, value: f32) -> Result<(), SomaticError> {
        if !value.is_finite() || value.is_sign_negative() {
            return Err(SomaticError::InvalidInput);
        }
        if field == SomaticField::Thermal {
            return Err(SomaticError::UnsupportedField);
        }
        let (min, max) = self.bounds_for(field);
        if !(min..=max).contains(&value) {
            return Err(SomaticError::OutOfRange);
        }
        match field {
            SomaticField::Energy => self.energy = value,
            SomaticField::Thermal => {
                unreachable!("thermal is an explicit unsupported interface slot")
            }
            SomaticField::Integrity => self.integrity = value,
            SomaticField::Fatigue => self.fatigue = value,
            SomaticField::SleepPressure => self.sleep_pressure = value,
        }
        Ok(())
    }

    pub fn consume_energy(&mut self, amount: f32) -> Result<(), SomaticError> {
        if !amount.is_finite() || amount.is_sign_negative() {
            return Err(SomaticError::InvalidInput);
        }
        self.energy = (self.energy - amount).max(0.0);
        Ok(())
    }

    pub fn restore_energy(&mut self, amount: f32) -> Result<(), SomaticError> {
        if !amount.is_finite() || amount.is_sign_negative() {
            return Err(SomaticError::InvalidInput);
        }
        self.request_change(SomaticField::Energy, (self.energy + amount).min(100.0))
    }

    pub fn record_action_load(&mut self, energy_cost_bp: u16) -> Result<f32, SomaticError> {
        self.record_action_load_with_rate(energy_cost_bp, SOMATIC_RATE_SCALE_BP)
    }

    pub fn record_action_load_with_rate(
        &mut self,
        energy_cost_bp: u16,
        rate_bp: u16,
    ) -> Result<f32, SomaticError> {
        if rate_bp == 0 || rate_bp > SOMATIC_MAX_RATE_BP {
            return Err(SomaticError::InvalidInput);
        }
        let energy_percent = energy_cost_bp as f32 / 100.0;
        let base_increment =
            SOMATIC_FATIGUE_ACTION_BASE + energy_percent * SOMATIC_FATIGUE_ENERGY_NUMERATOR;
        let increment = (base_increment * rate_bp as f32 / SOMATIC_RATE_SCALE_BP as f32)
            .min(SOMATIC_FATIGUE_ACTION_CAP);
        self.fatigue = (self.fatigue + increment).min(100.0);
        Ok(increment)
    }

    pub fn record_damage(&mut self, amount: f32) -> Result<(), SomaticError> {
        if !amount.is_finite() || amount <= 0.0 {
            return Err(SomaticError::InvalidInput);
        }
        self.integrity = (self.integrity - amount).max(0.0);
        Ok(())
    }

    pub fn repair_integrity(&mut self, amount: f32) -> Result<(), SomaticError> {
        if !amount.is_finite() || amount <= 0.0 {
            return Err(SomaticError::InvalidInput);
        }
        self.integrity = (self.integrity + amount).min(1.0);
        Ok(())
    }

    pub fn add_sleep_pressure(&mut self, amount: f32) -> Result<(), SomaticError> {
        if !amount.is_finite() || amount.is_sign_negative() {
            return Err(SomaticError::InvalidInput);
        }
        self.request_change(
            SomaticField::SleepPressure,
            (self.sleep_pressure + amount).min(100.0),
        )
    }

    pub fn regulate_sleep(&mut self) -> Result<(f32, f32, f32), SomaticError> {
        self.regulate_sleep_with_rate(SOMATIC_RATE_SCALE_BP)
    }

    pub fn regulate_sleep_with_rate(
        &mut self,
        rate_bp: u16,
    ) -> Result<(f32, f32, f32), SomaticError> {
        if rate_bp == 0 || rate_bp > SOMATIC_MAX_RATE_BP {
            return Err(SomaticError::InvalidInput);
        }
        let recovery_budget =
            SOMATIC_FATIGUE_RECOVERY * rate_bp as f32 / SOMATIC_RATE_SCALE_BP as f32;
        let recovered_fatigue = self.fatigue.min(recovery_budget);
        self.fatigue = (self.fatigue - recovered_fatigue).max(0.0);
        let cleared_pressure = self.sleep_pressure;
        self.sleep_pressure = 0.0;
        let recovered_energy = (100.0 - self.energy).min(SOMATIC_SLEEP_ENERGY_RECOVERY);
        self.energy += recovered_energy;
        Ok((recovered_fatigue, cleared_pressure, recovered_energy))
    }

    pub fn record_reflex_snapshot(
        &mut self,
        current_action: u16,
        reflex_state: u16,
        now_ns: u64,
    ) -> Result<(), SomaticError> {
        if current_action == 0 || reflex_state > 1 {
            return Err(SomaticError::InvalidReflexSnapshot {
                current_action,
                reflex_state,
            });
        }
        self.current_action = current_action;
        self.reflex_state = reflex_state;
        self.reflex_updated_ns = now_ns;
        Ok(())
    }

    fn bounds_for(&self, field: SomaticField) -> (f32, f32) {
        match field {
            SomaticField::Energy | SomaticField::Fatigue | SomaticField::SleepPressure => {
                (0.0, 100.0)
            }
            SomaticField::Integrity => (0.0, 1.0),
            SomaticField::Thermal => (0.0, 0.0),
        }
    }
}

fn percentage_to_bp(value: f32) -> u16 {
    (value.clamp(0.0, 100.0) * 100.0).round() as u16
}

fn unit_to_bp(value: f32) -> u16 {
    (value.clamp(0.0, 1.0) * 10_000.0).round() as u16
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::port_contracts::SomaticPort;
    use crate::ports::PortError;

    #[test]
    fn rejects_invalid_and_out_of_range_inputs() {
        let mut state = SomaticState::default();
        assert!(state
            .request_change(SomaticField::Energy, f32::NAN)
            .is_err());
        assert!(state.request_change(SomaticField::Energy, 101.0).is_err());
        assert!(state.request_change(SomaticField::Integrity, 1.1).is_err());
        assert!(state.request_change(SomaticField::Fatigue, -1.0).is_err());
    }

    #[test]
    fn thermal_is_an_explicit_unsupported_interface_slot() {
        let mut state = SomaticState::default();
        assert_eq!(
            state.request_change(SomaticField::Thermal, 42.0),
            Err(SomaticError::UnsupportedField)
        );
        assert_eq!(
            SomaticPort::request_change(&mut state, SomaticField::Thermal, 42.0),
            Err(PortError::Unavailable)
        );
        assert!(!format!("{:?}", state.snapshot()).contains("thermal"));
    }

    #[test]
    fn energy_consumption_and_restore_are_bounded() {
        let mut state = SomaticState::default();
        state.consume_energy(30.0).expect("consume");
        assert_eq!(state.snapshot().energy, 70.0);
        state.restore_energy(40.0).expect("restore");
        assert_eq!(state.snapshot().energy, 100.0);
        assert!(state.consume_energy(f32::INFINITY).is_err());
    }

    #[test]
    fn action_load_damage_repair_and_sleep_regulation_are_deterministic() {
        let mut state = SomaticState::default();
        let increment = state.record_action_load(1_000).expect("action load");
        assert_eq!(increment, 6.0);
        assert_eq!(state.snapshot().fatigue, 6.0);

        state.record_damage(0.3).expect("damage");
        assert_eq!(state.snapshot().integrity, 0.7);
        state.repair_integrity(0.1).expect("repair");
        assert_eq!(state.snapshot().integrity, 0.8);

        state
            .add_sleep_pressure(SOMATIC_SLEEP_PRESSURE_STEP)
            .expect("pressure");
        let (recovered_fatigue, cleared_pressure, recovered_energy) =
            state.regulate_sleep().expect("sleep");
        assert_eq!(recovered_fatigue, 6.0);
        assert_eq!(cleared_pressure, 10.0);
        assert_eq!(recovered_energy, 0.0);
        assert_eq!(state.snapshot().fatigue, 0.0);
        assert_eq!(state.snapshot().sleep_pressure, 0.0);
        assert_eq!(state.snapshot().energy, 100.0);
    }

    #[test]
    fn sleep_recovers_bounded_energy_and_saturates() {
        let mut state = SomaticState::default();
        state
            .request_change(SomaticField::Energy, 10.0)
            .expect("low energy");
        let (_, _, recovered_energy) = state.regulate_sleep().expect("sleep");
        assert_eq!(recovered_energy, 25.0);
        assert_eq!(state.snapshot().energy, 35.0);

        let (_, _, saturated_recovery) = state.regulate_sleep().expect("second sleep");
        assert_eq!(saturated_recovery, 25.0);
        assert_eq!(state.snapshot().energy, 60.0);

        state
            .request_change(SomaticField::Energy, 90.0)
            .expect("near cap energy");
        let (_, _, capped_recovery) = state.regulate_sleep().expect("capped sleep");
        assert_eq!(capped_recovery, 10.0);
        assert_eq!(state.snapshot().energy, 100.0);
    }

    #[test]
    fn regulation_snapshot_maps_to_bounded_bp_values() {
        let mut state = SomaticState::default();
        state
            .request_change(SomaticField::Fatigue, 70.0)
            .expect("fatigue");
        state
            .request_change(SomaticField::SleepPressure, 80.0)
            .expect("sleep");
        state.record_damage(0.25).expect("damage");
        let load = state.regulation_snapshot();
        assert_eq!(load.fatigue_bp, 7_000);
        assert_eq!(load.sleep_pressure_bp, 8_000);
        assert_eq!(load.integrity_bp, 7_500);
    }

    #[test]
    fn metabolic_rate_scales_fatigue_and_sleep_recovery() {
        let mut slow = SomaticState::default();
        let increment = slow
            .record_action_load_with_rate(1_000, 12_500)
            .expect("action load");
        assert_eq!(increment, 7.5);
        slow.request_change(SomaticField::Fatigue, 100.0)
            .expect("fatigue");
        let (recovered, _, _) = slow
            .regulate_sleep_with_rate(7_500)
            .expect("sleep recovery");
        assert_eq!(recovered, 18.75);

        let mut fast = SomaticState::default();
        let increment = fast
            .record_action_load_with_rate(1_000, 7_500)
            .expect("action load");
        assert_eq!(increment, 4.5);
        assert!(slow.record_action_load_with_rate(1_000, 0).is_err());
    }

    #[test]
    fn records_only_valid_reflex_snapshots() {
        let mut state = SomaticState::default();
        assert!(state.record_reflex_snapshot(0, 1, 10).is_err());
        assert!(state.record_reflex_snapshot(2, 2, 10).is_err());
        state
            .record_reflex_snapshot(2, 1, 12)
            .expect("valid reflex");
        let snapshot = state.snapshot();
        assert_eq!(snapshot.current_action, 2);
        assert_eq!(snapshot.reflex_state, 1);
        assert_eq!(snapshot.reflex_updated_ns, 12);
    }
}
