pub const ENDOCRINE_HOME_HPA: f64 = 0.1;
pub const ENDOCRINE_HOME_HPT: f64 = 0.5;
pub const ENDOCRINE_HOME_SOCIAL: f64 = 0.5;
pub const ENDOCRINE_CHRONIC_SHIFT_RATIO: f64 = 0.02;
pub const ENDOCRINE_BASELINE_DECAY: f64 = 0.9999;
pub const ENDOCRINE_HPA_BASELINE_MAX: f64 = 0.3;
pub const ENDOCRINE_HPT_BASELINE_MIN: f64 = 0.4;
pub const ENDOCRINE_HPT_BASELINE_MAX: f64 = 0.6;
pub const ENDOCRINE_SOCIAL_BASELINE_MIN: f64 = 0.4;
pub const ENDOCRINE_SOCIAL_BASELINE_MAX: f64 = 0.6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EndocrineSnapshot {
    pub hpa: f64,
    pub hpt: f64,
    pub social: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EndocrineBaselineSnapshot {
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
pub struct EndocrineTriggerReport {
    pub channel: EndocrineChannel,
    pub intensity: f64,
    pub before: f64,
    pub after: f64,
    pub baseline_before: f64,
    pub baseline_after: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EndocrineAdvanceReport {
    pub ticks: u64,
    pub before: EndocrineSnapshot,
    pub after: EndocrineSnapshot,
    pub baselines_before: EndocrineBaselineSnapshot,
    pub baselines_after: EndocrineBaselineSnapshot,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EndocrineState {
    hpa: f64,
    hpt: f64,
    social: f64,
    hpa_baseline: f64,
    hpt_baseline: f64,
    social_baseline: f64,
}

impl Default for EndocrineState {
    fn default() -> Self {
        Self {
            hpa: ENDOCRINE_HOME_HPA,
            hpt: ENDOCRINE_HOME_HPT,
            social: ENDOCRINE_HOME_SOCIAL,
            hpa_baseline: ENDOCRINE_HOME_HPA,
            hpt_baseline: ENDOCRINE_HOME_HPT,
            social_baseline: ENDOCRINE_HOME_SOCIAL,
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

    pub const fn baseline_snapshot(&self) -> EndocrineBaselineSnapshot {
        EndocrineBaselineSnapshot {
            hpa: self.hpa_baseline,
            hpt: self.hpt_baseline,
            social: self.social_baseline,
        }
    }

    pub fn trigger(
        &mut self,
        channel: EndocrineChannel,
        intensity: f64,
    ) -> Result<EndocrineTriggerReport, EndocrineError> {
        if !intensity.is_finite() || intensity < 0.0 {
            return Err(EndocrineError { channel, intensity });
        }
        let before = self.level(channel);
        let baseline_before = self.baseline(channel);
        let value = self.level_mut(channel);
        *value = (*value + intensity).clamp(0.0, 1.0);

        let baseline_min = self.baseline_min(channel);
        let baseline_max = self.baseline_max(channel);
        let baseline = self.baseline_mut(channel);
        let shifted = *baseline + intensity * ENDOCRINE_CHRONIC_SHIFT_RATIO;
        *baseline = shifted.clamp(baseline_min, baseline_max);
        Ok(EndocrineTriggerReport {
            channel,
            intensity,
            before,
            after: self.level(channel),
            baseline_before,
            baseline_after: self.baseline(channel),
        })
    }

    pub fn adjust(
        &mut self,
        channel: EndocrineChannel,
        delta: f64,
    ) -> Result<EndocrineTriggerReport, EndocrineError> {
        if !delta.is_finite() {
            return Err(EndocrineError {
                channel,
                intensity: delta,
            });
        }
        let before = self.level(channel);
        let baseline_before = self.baseline(channel);
        let value = self.level_mut(channel);
        *value = (*value + delta).clamp(0.0, 1.0);
        Ok(EndocrineTriggerReport {
            channel,
            intensity: delta,
            before,
            after: self.level(channel),
            baseline_before,
            baseline_after: baseline_before,
        })
    }

    pub fn restore_toward_home(
        &mut self,
        channel: EndocrineChannel,
        step: f64,
    ) -> Result<EndocrineTriggerReport, EndocrineError> {
        if !step.is_finite() || step < 0.0 {
            return Err(EndocrineError {
                channel,
                intensity: step,
            });
        }
        let before = self.level(channel);
        let baseline = self.baseline(channel);
        let home = self.home(channel);
        let after = move_toward(before, home, step);
        *self.level_mut(channel) = after;
        Ok(EndocrineTriggerReport {
            channel,
            intensity: step,
            before,
            after,
            baseline_before: baseline,
            baseline_after: baseline,
        })
    }

    pub fn advance_ticks(&mut self, ticks: u64) -> EndocrineAdvanceReport {
        let before = self.snapshot();
        let baselines_before = self.baseline_snapshot();
        if ticks > 0 {
            self.hpa_baseline = decay_to(
                self.hpa_baseline,
                ENDOCRINE_HOME_HPA,
                ENDOCRINE_BASELINE_DECAY,
                ticks,
            )
            .clamp(ENDOCRINE_HOME_HPA, ENDOCRINE_HPA_BASELINE_MAX);
            self.hpt_baseline = decay_to(
                self.hpt_baseline,
                ENDOCRINE_HOME_HPT,
                ENDOCRINE_BASELINE_DECAY,
                ticks,
            )
            .clamp(ENDOCRINE_HPT_BASELINE_MIN, ENDOCRINE_HPT_BASELINE_MAX);
            self.social_baseline = decay_to(
                self.social_baseline,
                ENDOCRINE_HOME_SOCIAL,
                ENDOCRINE_BASELINE_DECAY,
                ticks,
            )
            .clamp(ENDOCRINE_SOCIAL_BASELINE_MIN, ENDOCRINE_SOCIAL_BASELINE_MAX);
            self.hpa = decay_to(self.hpa, self.hpa_baseline, 0.98, ticks);
            self.hpt = decay_to(self.hpt, self.hpt_baseline, 0.999, ticks);
            self.social = decay_to(self.social, self.social_baseline, 0.995, ticks);
        }
        EndocrineAdvanceReport {
            ticks,
            before,
            after: self.snapshot(),
            baselines_before,
            baselines_after: self.baseline_snapshot(),
        }
    }

    pub fn value_bp(value: f64) -> u16 {
        (value.clamp(0.0, 1.0) * 10_000.0)
            .round()
            .clamp(0.0, 10_000.0) as u16
    }

    fn level(&self, channel: EndocrineChannel) -> f64 {
        match channel {
            EndocrineChannel::Hpa => self.hpa,
            EndocrineChannel::Hpt => self.hpt,
            EndocrineChannel::Social => self.social,
        }
    }

    fn baseline(&self, channel: EndocrineChannel) -> f64 {
        match channel {
            EndocrineChannel::Hpa => self.hpa_baseline,
            EndocrineChannel::Hpt => self.hpt_baseline,
            EndocrineChannel::Social => self.social_baseline,
        }
    }

    fn level_mut(&mut self, channel: EndocrineChannel) -> &mut f64 {
        match channel {
            EndocrineChannel::Hpa => &mut self.hpa,
            EndocrineChannel::Hpt => &mut self.hpt,
            EndocrineChannel::Social => &mut self.social,
        }
    }

    fn baseline_mut(&mut self, channel: EndocrineChannel) -> &mut f64 {
        match channel {
            EndocrineChannel::Hpa => &mut self.hpa_baseline,
            EndocrineChannel::Hpt => &mut self.hpt_baseline,
            EndocrineChannel::Social => &mut self.social_baseline,
        }
    }

    const fn home(&self, channel: EndocrineChannel) -> f64 {
        match channel {
            EndocrineChannel::Hpa => ENDOCRINE_HOME_HPA,
            EndocrineChannel::Hpt => ENDOCRINE_HOME_HPT,
            EndocrineChannel::Social => ENDOCRINE_HOME_SOCIAL,
        }
    }

    const fn baseline_min(&self, channel: EndocrineChannel) -> f64 {
        match channel {
            EndocrineChannel::Hpa => ENDOCRINE_HOME_HPA,
            EndocrineChannel::Hpt => ENDOCRINE_HPT_BASELINE_MIN,
            EndocrineChannel::Social => ENDOCRINE_SOCIAL_BASELINE_MIN,
        }
    }

    const fn baseline_max(&self, channel: EndocrineChannel) -> f64 {
        match channel {
            EndocrineChannel::Hpa => ENDOCRINE_HPA_BASELINE_MAX,
            EndocrineChannel::Hpt => ENDOCRINE_HPT_BASELINE_MAX,
            EndocrineChannel::Social => ENDOCRINE_SOCIAL_BASELINE_MAX,
        }
    }
}

fn decay_to(value: f64, target: f64, factor: f64, ticks: u64) -> f64 {
    target + (value - target) * factor.powf(ticks as f64)
}

fn move_toward(value: f64, target: f64, step: f64) -> f64 {
    if value < target {
        (value + step).min(target)
    } else {
        (value - step).max(target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hpa_rises_and_decays() {
        let mut state = EndocrineState::default();
        let baseline = state.snapshot().hpa;
        let report = state.trigger(EndocrineChannel::Hpa, 0.5).unwrap();
        let peak = state.snapshot().hpa;
        assert!(report.after > report.before);
        assert!(report.baseline_after > report.baseline_before);
        state.advance_ticks(10);
        let recovered = state.snapshot().hpa;

        assert!(peak > baseline);
        assert!(recovered < peak);
        assert!(recovered >= baseline);
    }

    #[test]
    fn rejects_invalid_trigger_and_adjustment() {
        let mut state = EndocrineState::default();
        assert!(state.trigger(EndocrineChannel::Hpa, -0.1).is_err());
        assert!(state.trigger(EndocrineChannel::Hpa, f64::NAN).is_err());
        assert!(state.adjust(EndocrineChannel::Hpt, f64::INFINITY).is_err());
    }

    #[test]
    fn chronic_baseline_is_bounded_and_returns_home() {
        let mut state = EndocrineState::default();
        for _ in 0..100 {
            state.trigger(EndocrineChannel::Hpa, 1.0).unwrap();
        }
        assert_eq!(state.baseline_snapshot().hpa, ENDOCRINE_HPA_BASELINE_MAX);
        state.advance_ticks(200_000);
        assert!(
            (state.baseline_snapshot().hpa - ENDOCRINE_HOME_HPA).abs() < 0.000_001,
            "baseline={:?}",
            state.baseline_snapshot()
        );
        assert!(
            (state.snapshot().hpa - ENDOCRINE_HOME_HPA).abs() < 0.000_001,
            "snapshot={:?} baseline={:?}",
            state.snapshot(),
            state.baseline_snapshot()
        );
    }

    #[test]
    fn hpt_adjustment_restore_and_bp_mapping_are_deterministic() {
        let mut state = EndocrineState::default();
        let lowered = state.adjust(EndocrineChannel::Hpt, -0.2).unwrap();
        assert_eq!(lowered.after, 0.3);
        let restored = state
            .restore_toward_home(EndocrineChannel::Hpt, 0.1)
            .unwrap();
        assert_eq!(restored.after, 0.4);
        assert_eq!(EndocrineState::value_bp(0.4), 4_000);
    }
}
