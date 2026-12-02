//! The Argon2id benchmark as Kotlin sees it: the list of cases to show up front, and
//! a run that reports each row to a listener as soon as it is timed.

use std::fmt;
use std::ops::ControlFlow;
use std::sync::Arc;

use crate::benchmark as domain;

/// One parameter set. `reference_ms` is the time it took on the Mac it was first
/// measured on.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct BenchmarkCase {
    pub mem_mib: u32,
    pub parallelism: u32,
    pub iterations: u32,
    pub reference_ms: f64,
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum BenchmarkOutcome {
    Done {
        millis: f64,
    },
    /// The case could not run, for example because the memory was refused.
    Failed {
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct BenchmarkRow {
    pub case: BenchmarkCase,
    pub outcome: BenchmarkOutcome,
}

/// Receives each row as it is timed, on the thread that runs the benchmark.
#[uniffi::export(with_foreign)]
pub trait BenchmarkListener: Send + Sync {
    /// Returns `false` to stop the run after this row.
    fn on_row(&self, row: BenchmarkRow) -> bool;
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Error)]
pub enum BenchmarkError {
    /// The system gave no random bytes for the password and salt.
    NoRandomness { reason: String },
}

impl fmt::Display for BenchmarkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoRandomness { reason } => write!(f, "no randomness: {reason}"),
        }
    }
}

impl std::error::Error for BenchmarkError {}

impl From<&domain::Case> for BenchmarkCase {
    fn from(case: &domain::Case) -> Self {
        Self {
            mem_mib: case.mem_mib,
            parallelism: case.parallelism,
            iterations: case.iterations,
            reference_ms: case.reference_ms,
        }
    }
}

impl From<domain::Outcome> for BenchmarkOutcome {
    fn from(outcome: domain::Outcome) -> Self {
        match outcome {
            domain::Outcome::Done(elapsed) => Self::Done {
                millis: elapsed.as_secs_f64() * 1000.0,
            },
            domain::Outcome::Failed(reason) => Self::Failed { reason },
        }
    }
}

/// The parameter sets a run will time, in the order it times them.
#[uniffi::export]
pub fn argon2id_benchmark_cases() -> Vec<BenchmarkCase> {
    domain::CASES.iter().map(BenchmarkCase::from).collect()
}

/// Times every case in [`argon2id_benchmark_cases`] with one random password and
/// salt. Blocks for as long as the cases take, so Kotlin calls it off the UI thread.
#[uniffi::export]
pub fn run_argon2id_benchmark(listener: Arc<dyn BenchmarkListener>) -> Result<(), BenchmarkError> {
    domain::run(&domain::CASES, |case, outcome| {
        let row = BenchmarkRow {
            case: case.into(),
            outcome: outcome.into(),
        };
        if listener.on_row(row) {
            ControlFlow::Continue(())
        } else {
            ControlFlow::Break(())
        }
    })
    .map_err(|error| BenchmarkError::NoRandomness {
        reason: error.to_string(),
    })
}
