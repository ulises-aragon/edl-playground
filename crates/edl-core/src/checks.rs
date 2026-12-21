//! Pass/fail checks shared by both models, and the workshop's decision rule.
// i'm gonna over comment this because these things arent my strongest punch and i will forget
// tomorrow about this

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bound {
    AtMost(f64),
    AtLeast(f64),
}

impl Bound {
    pub fn value(self) -> f64 {
        match self {
            Bound::AtMost(v) | Bound::AtLeast(v) => v,
        }
    }

    pub fn admits(self, x: f64) -> bool {
        match self {
            Bound::AtMost(v) => x <= v,
            Bound::AtLeast(v) => x >= v,
        }
    }
}

/// One line of the decision sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub label: &'static str,
    pub unit: &'static str,
    /// `None` when the phase that produces it never happened (e.g. no parachute).
    pub value: Option<f64>,
    /// `None` for values shown for information only.
    pub bound: Option<Bound>,
}

impl Check {
    pub fn limit(label: &'static str, unit: &'static str, value: Option<f64>, bound: Bound) -> Self {
        Self { label, unit, value, bound: Some(bound) }
    }

    pub fn info(label: &'static str, unit: &'static str, value: Option<f64>) -> Self {
        Self { label, unit, value, bound: None }
    }

    /// `None` for information-only lines. A missing value fails its limit.
    pub fn passed(&self) -> Option<bool> {
        let bound = self.bound?;
        Some(self.value.is_some_and(|v| bound.admits(v)))
    }
}

/// How many of the limits a set of checks meets, out of how many.
pub fn score(checks: &[Check]) -> (usize, usize) {
    let limits = checks.iter().filter_map(Check::passed);
    let total = limits.clone().count();
    (limits.filter(|&ok| ok).count(), total)
}

/// The workshop's rule: among the vehicles that meet every limit, the lightest wins.
/// Takes `(total_mass, checks)` per vehicle and returns the winner's index.
pub fn pick_winner<'a>(candidates: impl IntoIterator<Item = (f64, &'a [Check])>) -> Option<usize> {
    candidates
        .into_iter()
        .enumerate()
        .filter(|(_, (_, checks))| {
            let (passed, total) = score(checks);
            passed == total
        })
        .min_by(|(_, (a, _)), (_, (b, _))| a.total_cmp(b))
        .map(|(i, _)| i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_value_fails_its_limit() {
        let c = Check::limit("x", "", None, Bound::AtMost(1.0));
        assert_eq!(c.passed(), Some(false));
        assert_eq!(Check::info("y", "", None).passed(), None);
    }

    #[test]
    fn lightest_passing_vehicle_wins() {
        let pass = [Check::limit("a", "", Some(1.0), Bound::AtMost(2.0))];
        let fail = [Check::limit("a", "", Some(3.0), Bound::AtMost(2.0))];
        let field: [(f64, &[Check]); 3] = [(500.0, &pass), (100.0, &fail), (300.0, &pass)];
        assert_eq!(pick_winner(field), Some(2));
        assert_eq!(pick_winner([(1.0, &fail[..])]), None);
    }
}
