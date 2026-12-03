#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DriveKind {
    Energy = 0,
    Threat = 1,
    Uncertainty = 2,
    Commitment = 3,
    Maintenance = 4,
}

impl DriveKind {
    pub const COUNT: usize = 5;

    pub const ALL: [DriveKind; Self::COUNT] = [
        DriveKind::Energy,
        DriveKind::Threat,
        DriveKind::Uncertainty,
        DriveKind::Commitment,
        DriveKind::Maintenance,
    ];

    pub const fn code(self) -> u16 {
        self as u16
    }

    pub const fn from_code(code: u16) -> Option<Self> {
        match code {
            0 => Some(Self::Energy),
            1 => Some(Self::Threat),
            2 => Some(Self::Uncertainty),
            3 => Some(Self::Commitment),
            4 => Some(Self::Maintenance),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Energy => "energy",
            Self::Threat => "threat",
            Self::Uncertainty => "uncertainty",
            Self::Commitment => "commitment",
            Self::Maintenance => "maintenance",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DriveState {
    values: [u16; DriveKind::COUNT],
}

impl DriveState {
    pub const fn new() -> Self {
        Self {
            values: [0; DriveKind::COUNT],
        }
    }

    pub const fn get(&self, kind: DriveKind) -> u16 {
        self.values[kind as usize]
    }

    pub fn set(&mut self, kind: DriveKind, value_bp: u16) -> Result<u16, DriveError> {
        if value_bp > 10_000 {
            return Err(DriveError { kind, value_bp });
        }
        self.values[kind as usize] = value_bp;
        Ok(value_bp)
    }

    pub fn add(&mut self, kind: DriveKind, amount_bp: u16) -> u16 {
        let value = self.values[kind as usize]
            .saturating_add(amount_bp)
            .min(10_000);
        self.values[kind as usize] = value;
        value
    }

    pub fn subtract(&mut self, kind: DriveKind, amount_bp: u16) -> u16 {
        let value = self.values[kind as usize].saturating_sub(amount_bp);
        self.values[kind as usize] = value;
        value
    }

    pub fn decay_all(&mut self, decay_bp: u16) {
        for value in &mut self.values {
            *value = value.saturating_sub(decay_bp);
        }
    }

    pub fn dominant(&self) -> Option<(DriveKind, u16)> {
        DriveKind::ALL
            .into_iter()
            .map(|kind| (kind, self.get(kind)))
            .max_by(|left, right| left.1.cmp(&right.1).then_with(|| right.0.cmp(&left.0)))
            .filter(|(_, value)| *value > 0)
    }

    pub fn total_pressure(&self) -> u32 {
        self.values.iter().map(|value| *value as u32).sum()
    }

    pub const fn values(&self) -> &[u16; DriveKind::COUNT] {
        &self.values
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DriveError {
    pub kind: DriveKind,
    pub value_bp: u16,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drives_are_bounded_and_decay() {
        let mut drives = DriveState::new();
        assert_eq!(drives.add(DriveKind::Threat, 8_000), 8_000);
        assert_eq!(drives.add(DriveKind::Threat, 8_000), 10_000);
        drives.decay_all(2_500);
        assert_eq!(drives.get(DriveKind::Threat), 7_500);
        assert_eq!(drives.subtract(DriveKind::Threat, 20_000), 0);
    }

    #[test]
    fn invalid_drive_value_is_rejected() {
        let mut drives = DriveState::new();
        assert_eq!(
            drives.set(DriveKind::Energy, 10_001),
            Err(DriveError {
                kind: DriveKind::Energy,
                value_bp: 10_001,
            })
        );
    }

    #[test]
    fn dominant_drive_uses_stable_tie_break() {
        let mut drives = DriveState::new();
        drives.add(DriveKind::Energy, 5_000);
        drives.add(DriveKind::Threat, 5_000);
        assert_eq!(drives.dominant(), Some((DriveKind::Energy, 5_000)));
    }
}
