#![forbid(unsafe_code)]

//! Frozen HOREN v0.1 monetary profile.
//!
//! These are protocol constants, not node-operator configuration. All values
//! are atomic units and all calculations are integer-only. The profile does
//! not contain a founder recipient key or any network-specific Genesis ID.

use horen_primitives::{Amount, BlockHeight};
use crate::PowTarget;
use crate::{MonetaryError, MonetaryParameters};

pub const HOREN_PROFILE_VERSION: u16 = 1;
pub const ATOMIC_UNITS_PER_HOREN: u128 = 100_000_000;
pub const MAXIMUM_SUPPLY_HOREN: u128 = 21_000_000;
pub const FOUNDER_ALLOCATION_BASIS_POINTS: u16 = 1_000;
pub const INITIAL_MINER_SUBSIDY_HOREN: u128 = 9;
pub const HALVING_INTERVAL_BLOCKS: u64 = 1_051_200;
pub const RANDOMX_KEY_EPOCH_BLOCKS: u64 = 2_048;
pub const RANDOMX_KEY_DELAY_BLOCKS: u64 = 64;
pub const MINING_ISSUANCE_TERMINAL_HEIGHT: u64 = 10_334_401;
/// Initial target 2^240; expected work is floor(2^256 / (2^240 + 1)) = 65,535 hashes.
pub const INITIAL_POW_TARGET: PowTarget = PowTarget::new([
    0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
]);

pub const MAXIMUM_SUPPLY: Amount =
    Amount::from_units(MAXIMUM_SUPPLY_HOREN * ATOMIC_UNITS_PER_HOREN);
pub const FOUNDER_ALLOCATION: Amount =
    Amount::from_units(MAXIMUM_SUPPLY.units() * FOUNDER_ALLOCATION_BASIS_POINTS as u128 / 10_000);
pub const MINING_BUDGET: Amount =
    Amount::from_units(MAXIMUM_SUPPLY.units() - FOUNDER_ALLOCATION.units());
pub const INITIAL_MINER_SUBSIDY: Amount =
    Amount::from_units(INITIAL_MINER_SUBSIDY_HOREN * ATOMIC_UNITS_PER_HOREN);

/// Consensus parameters selected for HOREN v0.1. The founder allocation is
/// created once in Genesis and is spendable immediately; no vesting state
/// exists in this profile.
pub const HOREN_MONETARY_PARAMETERS: MonetaryParameters = MonetaryParameters {
    maximum_supply: MAXIMUM_SUPPLY,
    genesis_founder_allocation: FOUNDER_ALLOCATION,
    initial_block_subsidy: INITIAL_MINER_SUBSIDY,
    halving_interval: HALVING_INTERVAL_BLOCKS,
};

pub const fn founder_allocation_is_immediately_spendable() -> bool { true }

/// Consensus subsidy for a height, using branch-local cumulative issuance.
pub fn miner_subsidy(
    height: BlockHeight,
    total_issued_on_parent_branch: Amount,
) -> Result<Amount, MonetaryError> {
    HOREN_MONETARY_PARAMETERS
        .block_subsidy_from_total_issued(height, total_issued_on_parent_branch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frozen_profile_has_exact_cap_and_public_ten_percent_founder_share() {
        assert_eq!(MAXIMUM_SUPPLY.units(), 2_100_000_000_000_000);
        assert_eq!(FOUNDER_ALLOCATION.units(), 210_000_000_000_000);
        assert_eq!(MINING_BUDGET.units(), 1_890_000_000_000_000);
        assert_eq!(FOUNDER_ALLOCATION.units() * 10, MAXIMUM_SUPPLY.units());
        assert_eq!(crate::ChainWork::from_block_target(INITIAL_POW_TARGET).unwrap().as_u256(), primitive_types::U256::from(65_535u64));
        assert!(founder_allocation_is_immediately_spendable());
        assert_eq!(HOREN_MONETARY_PARAMETERS.validate(), Ok(()));
    }

    #[test]
    fn subsidy_schedule_is_deterministic_at_halving_boundaries() {
        let p = HOREN_MONETARY_PARAMETERS;
        assert_eq!(p.scheduled_subsidy(BlockHeight::new(0)), Err(MonetaryError::GenesisHasNoMiningSubsidy));
        assert_eq!(p.scheduled_subsidy(BlockHeight::new(1)).unwrap().units(), 900_000_000);
        assert_eq!(p.scheduled_subsidy(BlockHeight::new(HALVING_INTERVAL_BLOCKS)).unwrap().units(), 900_000_000);
        assert_eq!(p.scheduled_subsidy(BlockHeight::new(HALVING_INTERVAL_BLOCKS + 1)).unwrap().units(), 450_000_000);
        assert_eq!(p.scheduled_subsidy(BlockHeight::new(9 * HALVING_INTERVAL_BLOCKS + 1)).unwrap().units(), 1_757_812);
        assert_eq!(p.scheduled_subsidy(BlockHeight::new(10 * HALVING_INTERVAL_BLOCKS + 1)).unwrap().units(), 878_906);
    }

    #[test]
    fn founder_is_issued_once_and_mining_can_never_exceed_remaining_ninety_percent() {
        let p = HOREN_MONETARY_PARAMETERS;
        assert_eq!(
            miner_subsidy(BlockHeight::new(1), FOUNDER_ALLOCATION).unwrap(),
            INITIAL_MINER_SUBSIDY
        );
        assert_eq!(
            miner_subsidy(BlockHeight::new(1), Amount::from_units(FOUNDER_ALLOCATION.units() - 1)),
            Err(MonetaryError::FounderAllocationNotIssued)
        );
        assert_eq!(
            miner_subsidy(BlockHeight::new(1), MAXIMUM_SUPPLY),
            Ok(Amount::from_units(0))
        );
        assert_eq!(
            miner_subsidy(BlockHeight::new(1), Amount::from_units(MAXIMUM_SUPPLY.units() + 1)),
            Err(MonetaryError::MiningIssuanceExceedsBudget)
        );
    }

    #[test]
    fn final_reward_is_clamped_to_exact_cap_and_then_zero() {
        let p = HOREN_MONETARY_PARAMETERS;
        let before_final_block = Amount::from_units(MAXIMUM_SUPPLY.units() - 436_800);
        assert_eq!(
            p.block_subsidy_from_total_issued(BlockHeight::new(MINING_ISSUANCE_TERMINAL_HEIGHT), before_final_block),
            Ok(Amount::from_units(436_800))
        );
        assert_eq!(
            p.block_subsidy_from_total_issued(BlockHeight::new(MINING_ISSUANCE_TERMINAL_HEIGHT + 1), MAXIMUM_SUPPLY),
            Ok(Amount::from_units(0))
        );
    }
}
