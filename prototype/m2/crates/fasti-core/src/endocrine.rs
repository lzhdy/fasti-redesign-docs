#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EndocrineSnapshot {
    pub hpa: f64,
    pub hpt: f64,
    pub social: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndocrineChannel {
    Hpa,
    Hpt,
    Social,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EndocrineError {
    pub channel: EndocrineChannel,
    pub intensity: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EndocrineState {
    hpa: f64,
    hpt: f64,
    social: f64,
}

impl Default for EndocrineState {
    fn default() -> Self {
        Self {
            hpa: 0.1,
            hpt: 0.5,
            social: 0.5,
        }
    }
}

impl EndocrineState {
    pub const fn snapshot(&self) -> EndocrineSnapshot {
        EndocrineSnapshot {
            hpa: self.hpa,
            hpt: self.hpt,
            social: self.social,
        }
    }

    pub fn trigger(
        &mut self,
        channel: EndocrineChannel,
        intensity: f64,
    ) -> Result<(), EndocrineError> {
        if !intensity.is_finite() || intensity < 0.0 {
            return Err(EndocrineError { channel, intensity });
        }
        let value = match channel {
            EndocrineChannel::Hpa => &mut self.hpa,
            EndocrineChannel::Hpt => &mut self.hpt,
            EndocrineChannel::Social => &mut self.social,
        };
        *value = (*value + intensity).min(1.0);
        Ok(())
    }

    pub fn advance_ticks(&mut self, ticks: u64) {
        if ticks == 0 {
            return;
        }
        let hpa_decay = 0.98_f64.powf(ticks as f64);
        let hpt_decay = 0.999_f64.powf(ticks as f64);
        let social_decay = 0.995_f64.powf(ticks as f64);
        self.hpa = 0.1 + (self.hpa - 0.1) * hpa_decay;
        self.hpt = 0.5 + (self.hpt - 0.5) * hpt_decay;
        self.social = 0.5 + (self.social - 0.5) * social_decay;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hpa_rises_and_decays() {
        let mut state = EndocrineState::default();
        let baseline = state.snapshot().hpa;
        state.trigger(EndocrineChannel::Hpa, 0.5).unwrap();
        let peak = state.snapshot().hpa;
        state.advance_ticks(10);
        let recovered = state.snapshot().hpa;

        assert!(peak > baseline);
        assert!(recovered < peak);
        assert!(recovered > baseline);
    }

    #[test]
    fn rejects_negative_intensity() {
        let mut state = EndocrineState::default();
        assert!(state.trigger(EndocrineChannel::Hpa, -0.1).is_err());
    }
}
