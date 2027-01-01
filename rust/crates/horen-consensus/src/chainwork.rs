#![forbid(unsafe_code)]

//! Exact 256-bit cumulative proof-of-work accounting and fork-work comparison.

use super::PowTarget;
use primitive_types::U256;
use std::cmp::Ordering;

/// Cumulative chain work. A chain with strictly greater work outranks another
/// valid chain; equal-work ties do not force a reorganization.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ChainWork(U256);

impl ChainWork {
    pub fn zero() -> Self {
        Self(U256::from(0u64))
    }

    /// Decode a cumulative-work integer from its canonical big-endian form.
    pub fn from_be_bytes(bytes: [u8; 32]) -> Self {
        Self(U256::from_big_endian(&bytes))
    }

    pub fn from_block_target(target: PowTarget) -> Result<Self, WorkError> {
        Ok(Self(block_work(target)?))
    }

    pub fn checked_add(self, other: Self) -> Result<Self, WorkError> {
        let (sum, overflow) = self.0.overflowing_add(other.0);
        if overflow {
            return Err(WorkError::CumulativeWorkOverflow);
        }
        Ok(Self(sum))
    }

    pub fn as_u256(self) -> U256 {
        self.0
    }

    pub fn to_big_endian(self) -> [u8; 32] {
        self.0.to_big_endian()
    }
}

/// Expected work for a uniformly distributed 256-bit digest:
/// floor(2^256 / (target + 1)). Arithmetic is exact and bounded.
pub fn block_work(target: PowTarget) -> Result<U256, WorkError> {
    let target = U256::from_big_endian(target.as_bytes());
    if target.is_zero() {
        return Err(WorkError::ZeroTarget);
    }
    if target == U256::MAX {
        return Ok(U256::from(1u64));
    }

    let denominator = target + U256::from(1u64);
    let numerator = U256::MAX - target;
    Ok((numerator / denominator) + U256::from(1u64))
}

/// Compare candidate and active-chain cumulative work. Equal work is
/// deliberately not resolved by peer arrival order or a grindable hash tie-break.
pub fn compare_fork_work(candidate: ChainWork, active: ChainWork) -> ForkChoice {
    match candidate.0.cmp(&active.0) {
        Ordering::Greater => ForkChoice::CandidateWins,
        Ordering::Less => ForkChoice::ActiveWins,
        Ordering::Equal => ForkChoice::EqualWork,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ForkChoice {
    CandidateWins,
    ActiveWins,
    EqualWork,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkError {
    ZeroTarget,
    CumulativeWorkOverflow,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easiest_target_has_one_unit_of_work() {
        assert_eq!(
            block_work(PowTarget::new([0xff; 32])),
            Ok(U256::from(1u64))
        );
    }

    #[test]
    fn zero_target_is_rejected() {
        assert_eq!(
            block_work(PowTarget::new([0; 32])),
            Err(WorkError::ZeroTarget)
        );
    }

    #[test]
    fn lower_target_has_more_work() {
        let easy = ChainWork::from_block_target(PowTarget::new([0xff; 32])).unwrap();
        let hard = ChainWork::from_block_target(PowTarget::new([0x7f; 32])).unwrap();
        assert!(hard.as_u256() > easy.as_u256());
    }

    #[test]
    fn fork_choice_requires_strictly_greater_work() {
        let one = ChainWork::from_block_target(PowTarget::new([0xff; 32])).unwrap();
        let two = one.checked_add(one).unwrap();
        assert_eq!(
            compare_fork_work(two, one),
            ForkChoice::CandidateWins
        );
        assert_eq!(compare_fork_work(one, two), ForkChoice::ActiveWins);
        assert_eq!(compare_fork_work(one, one), ForkChoice::EqualWork);
    }

    #[test]
    fn cumulative_work_overflow_fails_closed() {
        assert_eq!(
            ChainWork(U256::MAX).checked_add(ChainWork(U256::from(1u64))),
            Err(WorkError::CumulativeWorkOverflow)
        );
    }
}
