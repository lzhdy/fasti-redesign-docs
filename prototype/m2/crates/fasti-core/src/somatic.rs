#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SomaticSnapshot {
    pub energy: f32,
    pub thermal: f32,
    pub integrity: f32,
    pub fatigue: f32,
    pub sleep_pressure: f32,
    pub current_action: u16,
    pub reflex_state: u16,
    pub reflex_updated_ns: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SomaticField {
    Energy,
    Thermal,
    Integrity,
    Fatigue,
    SleepPressure,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SomaticError {
    OutOfRange {
        field: SomaticField,
        value: f32,
    },
    InvalidReflexSnapshot {
        current_action: u16,
        reflex_state: u16,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SomaticState {
    energy: f32,
    thermal: f32,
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
            thermal: 0.0,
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
    pub const fn snapshot(&self) -> SomaticSnapshot {
        SomaticSnapshot {
            energy: self.energy,
            thermal: self.thermal,
            integrity: self.integrity,
            fatigue: self.fatigue,
            sleep_pressure: self.sleep_pressure,
            current_action: self.current_action,
            reflex_state: self.reflex_state,
            reflex_updated_ns: self.reflex_updated_ns,
        }
    }

    pub fn request_change(&mut self, field: SomaticField, value: f32) -> Result<(), SomaticError> {
        let (low, high) = field.range();
        if !value.is_finite() || !(low..=high).contains(&value) {
            return Err(SomaticError::OutOfRange { field, value });
        }
        match field {
            SomaticField::Energy => self.energy = value,
            SomaticField::Thermal => self.thermal = value,
            SomaticField::Integrity => self.integrity = value,
            SomaticField::Fatigue => self.fatigue = value,
            SomaticField::SleepPressure => self.sleep_pressure = value,
        }
        Ok(())
    }

    pub fn record_reflex_snapshot(
        &mut self,
        current_action: u16,
        reflex_state: u16,
        now_ns: u64,
    ) -> Result<(), SomaticError> {
        if current_action == 0 || !matches!(reflex_state, 0 | 1) {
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

    pub fn consume_energy(&mut self, amount: f32) -> Result<(), SomaticError> {
        self.request_change(SomaticField::Energy, self.energy - amount)
    }

    pub fn restore_energy(&mut self, amount: f32) -> Result<(), SomaticError> {
        if !amount.is_finite() || amount < 0.0 {
            return Err(SomaticError::OutOfRange {
                field: SomaticField::Energy,
                value: amount,
            });
        }
        self.request_change(SomaticField::Energy, (self.energy + amount).min(100.0))
    }

    pub fn add_sleep_pressure(&mut self, amount: f32) -> Result<(), SomaticError> {
        self.request_change(SomaticField::SleepPressure, self.sleep_pressure + amount)
    }
}

impl SomaticField {
    pub const fn range(self) -> (f32, f32) {
        match self {
            SomaticField::Energy => (0.0, 100.0),
            SomaticField::Thermal => (0.0, 100.0),
            SomaticField::Integrity => (0.0, 1.0),
            SomaticField::Fatigue => (0.0, 100.0),
            SomaticField::SleepPressure => (0.0, 100.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_out_of_range_values() {
        let mut state = SomaticState::default();
        assert!(state.request_change(SomaticField::Energy, 101.0).is_err());
        assert!(state.request_change(SomaticField::Integrity, 1.1).is_err());
        assert_eq!(state.snapshot().energy, 100.0);
    }

    #[test]
    fn restores_energy_with_saturation_and_rejects_negative() {
        let mut state = SomaticState::default();
        state.consume_energy(30.0).unwrap();
        state.restore_energy(10.0).unwrap();
        assert_eq!(state.snapshot().energy, 80.0);
        state.restore_energy(50.0).unwrap();
        assert_eq!(state.snapshot().energy, 100.0);
        assert!(state.restore_energy(-1.0).is_err());
        assert_eq!(state.snapshot().energy, 100.0);
    }

    #[test]
    fn consumes_energy_through_single_writer() {
        let mut state = SomaticState::default();
        state.consume_energy(5.0).unwrap();
        assert_eq!(state.snapshot().energy, 95.0);
    }
}
