//! Argon2id timing benchmark, run from the app's settings to see what a parameter
//! set costs on the device it runs on.
//!
//! [`run`] makes one random password and one random salt, then times one hash for
//! each [`Case`] with them. Allocating the memory is part of the time. A case that
//! cannot run (the device refuses the allocation, say) is reported as
//! [`Outcome::Failed`] and does not stop the rest.
//!
//! Lanes run on rayon's thread pool, so a higher parallelism is faster on a device
//! with the cores for it. That is why the `argon2` crate is built with its
//! `parallel` feature: without it the lanes run one after another.

#[cfg(test)]
mod tests;

use std::hint::black_box;
use std::ops::ControlFlow;
use std::time::{Duration, Instant};

use argon2::{Algorithm, Argon2, Params, Version};

const PASSWORD_LEN: usize = 32;
const SALT_LEN: usize = 16;
const OUTPUT_LEN: usize = 32;

/// One parameter set to time, with the time it took on the Mac it was first
/// measured on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Case {
    pub mem_mib: u32,
    pub parallelism: u32,
    pub iterations: u32,
    pub reference_ms: f64,
}

/// What timing a [`Case`] gave.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Done(Duration),
    Failed(String),
}

const fn case(mem_mib: u32, parallelism: u32, iterations: u32, reference_ms: f64) -> Case {
    Case {
        mem_mib,
        parallelism,
        iterations,
        reference_ms,
    }
}

/// Every parameter set to time: five memory sizes, parallelism 2, 4 and 8, and three
/// iteration counts for each memory size.
pub const CASES: [Case; 45] = [
    case(128, 2, 10, 301.87),
    case(128, 2, 20, 616.37),
    case(128, 2, 35, 1075.50),
    case(128, 4, 10, 168.55),
    case(128, 4, 20, 334.70),
    case(128, 4, 35, 588.20),
    case(128, 8, 10, 126.60),
    case(128, 8, 20, 253.22),
    case(128, 8, 35, 433.14),
    case(256, 2, 6, 369.00),
    case(256, 2, 12, 734.27),
    case(256, 2, 20, 1223.66),
    case(256, 4, 6, 203.08),
    case(256, 4, 12, 409.28),
    case(256, 4, 20, 690.17),
    case(256, 8, 6, 162.20),
    case(256, 8, 12, 316.04),
    case(256, 8, 20, 587.63),
    case(512, 2, 4, 530.68),
    case(512, 2, 8, 1017.16),
    case(512, 2, 14, 1901.36),
    case(512, 4, 4, 279.53),
    case(512, 4, 8, 553.23),
    case(512, 4, 14, 969.13),
    case(512, 8, 4, 200.76),
    case(512, 8, 8, 402.29),
    case(512, 8, 14, 708.02),
    case(1024, 2, 2, 507.76),
    case(1024, 2, 4, 1046.03),
    case(1024, 2, 8, 1999.93),
    case(1024, 4, 2, 273.55),
    case(1024, 4, 4, 567.52),
    case(1024, 4, 8, 1115.42),
    case(1024, 8, 2, 196.87),
    case(1024, 8, 4, 390.63),
    case(1024, 8, 8, 782.46),
    case(2048, 2, 1, 485.23),
    case(2048, 2, 2, 987.91),
    case(2048, 2, 4, 1987.01),
    case(2048, 4, 1, 282.63),
    case(2048, 4, 2, 569.00),
    case(2048, 4, 4, 1147.22),
    case(2048, 8, 1, 194.25),
    case(2048, 8, 2, 386.03),
    case(2048, 8, 4, 792.46),
];

/// Times each of `cases` in order with one random password and salt, handing every
/// result to `on_row` as soon as it is known. `on_row` returns
/// [`ControlFlow::Break`] to stop after that row.
pub fn run(
    cases: &[Case],
    mut on_row: impl FnMut(&Case, Outcome) -> ControlFlow<()>,
) -> Result<(), getrandom::Error> {
    let mut password = [0u8; PASSWORD_LEN];
    let mut salt = [0u8; SALT_LEN];
    getrandom::fill(&mut password)?;
    getrandom::fill(&mut salt)?;

    for case in cases {
        if on_row(case, time(case, &password, &salt)).is_break() {
            break;
        }
    }
    Ok(())
}

fn time(case: &Case, password: &[u8], salt: &[u8]) -> Outcome {
    let Some(memory_kib) = case.mem_mib.checked_mul(1024) else {
        return Outcome::Failed("memory size overflows".to_owned());
    };
    let params = match Params::new(
        memory_kib,
        case.iterations,
        case.parallelism,
        Some(OUTPUT_LEN),
    ) {
        Ok(params) => params,
        Err(error) => return Outcome::Failed(error.to_string()),
    };
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut output = [0u8; OUTPUT_LEN];

    let start = Instant::now();
    let result = argon2.hash_password_into(password, salt, &mut output);
    let elapsed = start.elapsed();
    black_box(&output);

    match result {
        Ok(()) => Outcome::Done(elapsed),
        Err(error) => Outcome::Failed(error.to_string()),
    }
}
