use std::collections::HashSet;
use std::ops::ControlFlow;

use argon2::Params;

use super::{CASES, Case, Outcome, run};

/// Small enough to run in a test: 1 MiB.
const fn small(parallelism: u32) -> Case {
    Case {
        mem_mib: 1,
        parallelism,
        iterations: 1,
        reference_ms: 0.0,
    }
}

fn collect(cases: &[Case]) -> Vec<(Case, Outcome)> {
    let mut rows = Vec::new();
    run(cases, |case, outcome| {
        rows.push((*case, outcome));
        ControlFlow::Continue(())
    })
    .expect("the system has randomness");
    rows
}

#[test]
fn every_case_in_the_table_has_valid_distinct_parameters() {
    let mut seen = HashSet::new();
    for case in CASES {
        assert!(
            Params::new(
                case.mem_mib * 1024,
                case.iterations,
                case.parallelism,
                Some(32)
            )
            .is_ok(),
            "{case:?} is not a valid Argon2 parameter set",
        );
        assert!(
            seen.insert((case.mem_mib, case.parallelism, case.iterations)),
            "{case:?} is listed twice",
        );
    }
}

#[test]
fn every_memory_size_is_timed_at_each_parallelism_and_three_iteration_counts() {
    for mem_mib in [128, 256, 512, 1024, 2048] {
        for parallelism in [2, 4, 8] {
            let iterations: Vec<u32> = CASES
                .iter()
                .filter(|case| case.mem_mib == mem_mib && case.parallelism == parallelism)
                .map(|case| case.iterations)
                .collect();
            assert_eq!(iterations.len(), 3, "{mem_mib} MiB, p={parallelism}");
        }
    }
    assert_eq!(CASES.len(), 45);
}

#[test]
fn each_case_is_reported_once_in_order() {
    let cases = [small(1), small(2), small(4)];
    let rows = collect(&cases);
    assert_eq!(
        rows.iter().map(|(case, _)| *case).collect::<Vec<_>>(),
        cases
    );
    assert!(
        rows.iter()
            .all(|(_, outcome)| matches!(outcome, Outcome::Done(_)))
    );
}

#[test]
fn a_case_that_cannot_run_is_reported_and_the_rest_still_run() {
    let cases = [small(1), small(0), small(2)];
    let rows = collect(&cases);
    assert_eq!(rows.len(), 3);
    assert!(matches!(rows[0].1, Outcome::Done(_)));
    assert!(matches!(rows[1].1, Outcome::Failed(_)));
    assert!(matches!(rows[2].1, Outcome::Done(_)));
}

#[test]
fn breaking_stops_after_that_row() {
    let cases = [small(1), small(2), small(4)];
    let mut delivered = 0;
    run(&cases, |_, _| {
        delivered += 1;
        if delivered == 2 {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    })
    .expect("the system has randomness");
    assert_eq!(delivered, 2);
}
