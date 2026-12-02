#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotivationState {
    pressure: f32,
}

impl Default for MotivationState {
    fn default() -> Self {
        Self { pressure: 0.0 }
    }
}

impl MotivationState {
    pub const fn pressure(&self) -> f32 {
        self.pressure
    }

    pub fn add_pressure(&mut self, amount: f32) -> Result<(), MotivationError> {
        if !amount.is_finite() || amount < 0.0 {
            return Err(MotivationError { amount });
        }
        self.pressure = (self.pressure + amount).min(1.0);
        Ok(())
    }

    pub fn propose_interrupt(&mut self, urgency: f32) -> Result<bool, MotivationError> {
        if !urgency.is_finite() || !(0.0..=1.0).contains(&urgency) {
            return Err(MotivationError { amount: urgency });
        }
        let effective = self.pressure.max(urgency);
        if effective < 0.5 {
            return Ok(false);
        }
        self.pressure = (self.pressure - 0.2).max(0.0);
        Ok(true)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotivationError {
    pub amount: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pressure_is_bounded() {
        let mut state = MotivationState::default();
        state.add_pressure(0.8).unwrap();
        state.add_pressure(0.8).unwrap();
        assert_eq!(state.pressure(), 1.0);
    }

    #[test]
    fn low_urgency_does_not_interrupt() {
        let mut state = MotivationState::default();
        assert!(!state.propose_interrupt(0.2).unwrap());
    }
}
