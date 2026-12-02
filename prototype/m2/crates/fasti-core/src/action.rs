#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActionCandidate {
    pub id: u32,
    pub name: &'static str,
    pub risk: f32,
    pub reversible: bool,
}

impl ActionCandidate {
    pub const fn new(id: u32, name: &'static str, risk: f32, reversible: bool) -> Self {
        Self {
            id,
            name,
            risk,
            reversible,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActionGate;

impl ActionGate {
    pub const fn authorize(&self, candidate: ActionCandidate) -> bool {
        candidate.risk <= 0.8 || candidate.reversible
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn denies_irreversible_high_risk_action() {
        let gate = ActionGate;
        let candidate = ActionCandidate::new(1, "dangerous", 0.9, false);
        assert!(!gate.authorize(candidate));
    }

    #[test]
    fn allows_reversible_high_risk_action() {
        let gate = ActionGate;
        let candidate = ActionCandidate::new(1, "experiment", 0.9, true);
        assert!(gate.authorize(candidate));
    }
}
