//! Route selection on an immutable snapshot of eligible operations.
use aip_domain::records::{Action, Experience, Spec};
use std::collections::{HashSet, VecDeque};
pub fn route(
    spec: &Spec,
    target: usize,
    start: &str,
    mut edges: Vec<Action>,
    outcomes: &[Experience],
) -> Option<Vec<Action>> {
    let goal = spec.targets.get(target)?;
    edges.retain(|a| {
        a.target == target && (spec.providers.is_empty() || spec.providers.contains(&a.provider))
    });
    edges.sort_by_key(|a| {
        let penalty = outcomes
            .iter()
            .find(|e| {
                e.provider == a.provider && e.operation == a.operation && e.manifest == a.manifest
            })
            .map_or(5000, risk);
        (
            spec.providers
                .iter()
                .position(|p| p == &a.provider)
                .unwrap_or(usize::MAX),
            penalty,
            a.provider.clone(),
            a.operation.clone(),
        )
    });
    let mut visited = HashSet::new();
    let mut queue = VecDeque::from([(start.to_owned(), Vec::<Action>::new())]);
    while let Some((kind, steps)) = queue.pop_front() {
        if !visited.insert(kind.clone()) {
            continue;
        }
        for edge in edges.iter().filter(|e| e.input == kind) {
            let mut path = steps.clone();
            let mut next = edge.clone();
            next.final_step = next.output == goal.kind
                && goal
                    .operation
                    .as_ref()
                    .is_none_or(|op| op == &edge.operation);
            path.push(next.clone());
            if next.final_step {
                return Some(path);
            }
            queue.push_back((next.output, path));
        }
    }

    None
}
pub fn retry_allowed(actions: usize, retries: usize, spec: &Spec) -> bool {
    actions < spec.max_actions && retries < spec.max_retries
}
#[test]
fn retries_are_bounded() {
    let s = Spec {
        objective: "fixture".into(),
        targets: vec![],
        max_actions: 2,
        max_retries: 1,
        deadline: None,
        providers: vec![],
    };
    assert!(retry_allowed(1, 0, &s));
    assert!(!retry_allowed(2, 0, &s));
    assert!(!retry_allowed(1, 1, &s));
}

/// Smoothed rejection rate in basis points. New providers start at 50%.
pub fn risk(e: &Experience) -> i64 {
    let failed = i128::from(e.rejected.max(0));
    let passed = i128::from(e.verified.max(0));
    (10000 * (failed + 1) / (passed + failed + 2)) as i64
}
#[test]
fn risk_accounts_for_sample_volume() {
    let sample = |verified, rejected| Experience {
        verified,
        rejected,
        provider: String::new(),
        operation: String::new(),
        manifest: String::new(),
    };
    assert_eq!(risk(&sample(0, 0)), 5000);
    assert!(risk(&sample(10, 0)) < risk(&sample(100, 75)));
}
