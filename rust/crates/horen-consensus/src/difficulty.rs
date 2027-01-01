#![forbid(unsafe_code)]

//! HOREN's experimental single-algorithm LWMA difficulty adjustment.
//!
//! The formula is adapted from Tari's documented LWMA design, but the
//! parameters below are HOREN test-network candidates, not Tari parameters.

use super::PowTarget;
use primitive_types::{U256, U512};

pub const TARGET_BLOCK_SECONDS: u64 = 120;
pub const DIFFICULTY_WINDOW: usize = 60;
pub const MAX_SOLVE_TIME_SECONDS: u64 = TARGET_BLOCK_SECONDS * 6;
pub const MEDIAN_TIME_WINDOW: usize = 11;
pub const FUTURE_TIME_LIMIT_SECONDS: u64 =
    TARGET_BLOCK_SECONDS * DIFFICULTY_WINDOW as u64 / 20;

/// One previously accepted block's timestamp and target, ordered oldest first.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WorkSample {
    pub timestamp: u64,
    pub target: PowTarget,
}

/// Calculate the next target from exactly N+1 accepted samples, producing N
/// solve-time intervals. The candidate block is not part of the sample.
pub fn next_pow_target(samples: &[WorkSample]) -> Result<PowTarget, DifficultyError> {
    if samples.len() != DIFFICULTY_WINDOW + 1 {
        return Err(DifficultyError::WrongWindowLength);
    }

    let max_256 = U512::from(U256::MAX);
    let mut difficulty_sum = U512::from(0u64);
    let mut weighted_solve_time = U512::from(0u64);

    for index in 1..samples.len() {
        let target = U256::from_big_endian(samples[index].target.as_bytes());
        if target.is_zero() {
            return Err(DifficultyError::ZeroHistoricalTarget);
        }

        // Difficulty is the inverse of the target, as in Tari's LWMA profile.
        let block_difficulty = max_256 / U512::from(target);
        if block_difficulty.is_zero() {
            return Err(DifficultyError::InvalidHistoricalDifficulty);
        }
        difficulty_sum += block_difficulty;

        // Past timestamps are consensus-validated, but may be non-monotonic.
        // Clamp each interval to [1, 6*T] before weighting.
        let raw_solve_time = samples[index]
            .timestamp
            .saturating_sub(samples[index - 1].timestamp);
        let solve_time = raw_solve_time.clamp(1, MAX_SOLVE_TIME_SECONDS);
        weighted_solve_time += U512::from(solve_time) * U512::from(index as u64);
    }

    if weighted_solve_time.is_zero() {
        return Err(DifficultyError::InvalidWeightedSolveTime);
    }

    let average_difficulty = difficulty_sum / U512::from(DIFFICULTY_WINDOW as u64);
    let triangular_window =
        (DIFFICULTY_WINDOW as u64) * (DIFFICULTY_WINDOW as u64 + 1) / 2;
    let weighted_target_time = U512::from(triangular_window * TARGET_BLOCK_SECONDS);

    let mut next_difficulty =
        (average_difficulty * weighted_target_time) / weighted_solve_time;
    let one = U512::from(1u64);
    if next_difficulty < one {
        next_difficulty = one;
    }
    if next_difficulty > max_256 {
        next_difficulty = max_256;
    }

    let difficulty_256 =
        U256::try_from(next_difficulty).map_err(|_| DifficultyError::ArithmeticOverflow)?;
    let mut next_target = U256::MAX / difficulty_256;
    if next_target.is_zero() {
        next_target = U256::from(1u64);
    }

    Ok(PowTarget::new(next_target.to_big_endian()))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DifficultyError {
    WrongWindowLength,
    ZeroHistoricalTarget,
    InvalidHistoricalDifficulty,
    InvalidWeightedSolveTime,
    ArithmeticOverflow,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn samples(interval: u64, target: [u8; 32]) -> Vec<WorkSample> {
        (0..=DIFFICULTY_WINDOW)
            .map(|height| WorkSample {
                timestamp: height as u64 * interval,
                target: PowTarget::new(target),
            })
            .collect()
    }

    #[test]
    fn minimum_difficulty_and_target_interval_are_stable() {
        let history = samples(TARGET_BLOCK_SECONDS, [0xff; 32]);
        assert_eq!(
            next_pow_target(&history),
            Ok(PowTarget::new([0xff; 32]))
        );
    }

    #[test]
    fn faster_blocks_raise_difficulty() {
        let history = samples(60, [0x7f; 32]);
        let next = next_pow_target(&history).unwrap();
        assert!(
            U256::from_big_endian(next.as_bytes()) < U256::from_big_endian(&[0x7f; 32])
        );
    }

    #[test]
    fn slower_blocks_lower_difficulty() {
        let history = samples(240, [0x7f; 32]);
        let next = next_pow_target(&history).unwrap();
        assert!(
            U256::from_big_endian(next.as_bytes()) > U256::from_big_endian(&[0x7f; 32])
        );
    }

    #[test]
    fn timestamp_deltas_are_clamped() {
        let history = samples(0, [0xff; 32]);
        assert!(next_pow_target(&history).is_ok());

        let history = samples(u64::MAX / (DIFFICULTY_WINDOW as u64 + 1), [0xff; 32]);
        assert!(next_pow_target(&history).is_ok());
    }

    #[test]
    fn incomplete_history_and_zero_target_fail() {
        let mut history = samples(120, [0xff; 32]);
        assert_eq!(
            next_pow_target(&history[..DIFFICULTY_WINDOW]),
            Err(DifficultyError::WrongWindowLength)
        );

        history[1].target = PowTarget::new([0; 32]);
        assert_eq!(
            next_pow_target(&history),
            Err(DifficultyError::ZeroHistoricalTarget)
        );
    }
}
