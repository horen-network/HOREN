#![forbid(unsafe_code)]

//! Parameterized monetary arithmetic for HOREN.
//!
//! This module provides deterministic integer arithmetic for hard-cap
//! issuance and miner-only post-genesis subsidy. The v0.1 network constants
//! live in profile.rs. FounderVestingSchedule/founder_vested_amount and the
//! v1 GenesisDescriptor vesting fields are legacy-only compatibility code;
//! GenesisDescriptorV2 has no vesting state and is the only descriptor accepted
//! by the v0.1 node configuration.

use horen_primitives::{Amount, BlockHeight};
use primitive_types::U256;

/// Consensus parameters supplied by a future frozen network profile.
///
/// All amounts are atomic units. The founder allocation is created once at
/// genesis and is reserved from the same cap as subsequent mining issuance.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MonetaryParameters {
    pub maximum_supply: Amount,
    pub genesis_founder_allocation: Amount,
    pub initial_block_subsidy: Amount,
    pub halving_interval: u64,
}

impl MonetaryParameters {
    pub const fn validate(self) -> Result<(), MonetaryError> {
        if self.maximum_supply.units() == 0 {
            return Err(MonetaryError::ZeroMaximumSupply);
        }
        if self.genesis_founder_allocation.units() > self.maximum_supply.units() {
            return Err(MonetaryError::FounderAllocationExceedsSupply);
        }
        if self.initial_block_subsidy.units() == 0 {
            return Err(MonetaryError::ZeroInitialSubsidy);
        }
        if self.halving_interval == 0 {
            return Err(MonetaryError::ZeroHalvingInterval);
        }
        Ok(())
    }

    /// Scheduled subsidy before applying the remaining hard-cap budget.
    /// Height zero is genesis and never receives a mining subsidy.
    pub fn scheduled_subsidy(self, height: BlockHeight) -> Result<Amount, MonetaryError> {
        self.validate()?;
        if height.get() == 0 {
            return Err(MonetaryError::GenesisHasNoMiningSubsidy);
        }

        let epoch = (height.get() - 1) / self.halving_interval;
        if epoch >= u128::BITS as u64 {
            return Ok(Amount::from_units(0));
        }

        Ok(Amount::from_units(
            self.initial_block_subsidy.units() >> (epoch as u32),
        ))
    }

    /// Derive mining issuance from the candidate parent's total issued
    /// amount. The founder allocation must already exist in the parent's
    /// branch state; no global or active-tip counters are consulted.
    pub fn block_subsidy_from_total_issued(
        self,
        height: BlockHeight,
        total_issued: Amount,
    ) -> Result<Amount, MonetaryError> {
        let mining_issued = total_issued
            .checked_sub(self.genesis_founder_allocation)
            .ok_or(MonetaryError::FounderAllocationNotIssued)?;
        self.block_subsidy(height, mining_issued)
    }

    /// Return the subsidy permitted at this height, bounded by the mining
    /// budget left after the one-time founder allocation and prior issuance.
    ///
    /// mining_issued_before_block must be derived from the candidate parent's
    /// validated branch, never from a global count of observed blocks.
    pub fn block_subsidy(
        self,
        height: BlockHeight,
        mining_issued_before_block: Amount,
    ) -> Result<Amount, MonetaryError> {
        self.validate()?;
        let mining_budget = self
            .maximum_supply
            .checked_sub(self.genesis_founder_allocation)
            .ok_or(MonetaryError::FounderAllocationExceedsSupply)?;
        let remaining = mining_budget
            .checked_sub(mining_issued_before_block)
            .ok_or(MonetaryError::MiningIssuanceExceedsBudget)?;
        let scheduled = self.scheduled_subsidy(height)?;
        Ok(std::cmp::min(scheduled, remaining))
    }
}

/// Maximum valid coinbase value: new subsidy plus fees transferred from
/// existing transactions. Fees do not increase total monetary issuance.
pub const fn maximum_coinbase_claim(
    subsidy: Amount,
    transaction_fees: Amount,
) -> Result<Amount, MonetaryError> {
    match subsidy.checked_add(transaction_fees) {
        Some(value) => Ok(value),
        None => Err(MonetaryError::AmountOverflow),
    }
}

/// Legacy v1 height-based founder vesting parameters. Not used by HOREN v0.1.
/// The vesting curve is linear in block height after vesting_start; no local wall clock is consulted.
/// cliff_height prevents any amount from becoming spendable before the cliff.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FounderVestingSchedule {
    pub vesting_start: BlockHeight,
    pub cliff_height: BlockHeight,
    pub duration_blocks: u64,
}

impl FounderVestingSchedule {
    pub const fn validate(self) -> Result<(), MonetaryError> {
        if self.duration_blocks == 0 {
            return Err(MonetaryError::ZeroVestingDuration);
        }
        if self.cliff_height.get() < self.vesting_start.get() {
            return Err(MonetaryError::CliffBeforeVestingStart);
        }
        Ok(())
    }
}

/// Legacy v1 helper: calculate the amount of a founder allocation vested at height.
/// HOREN v0.1 founder allocation is immediately spendable and does not call this.
///
/// The multiplication uses U256 intermediates, so a valid u128 amount times
/// a u64 height interval cannot overflow. This is only the arithmetic
/// primitive: production spending still requires a shielded proof that binds
/// the original lock commitment to the branch-specific height.
pub fn founder_vested_amount(
    allocation: Amount,
    schedule: FounderVestingSchedule,
    height: BlockHeight,
) -> Result<Amount, MonetaryError> {
    schedule.validate()?;
    if height.get() < schedule.cliff_height.get()
        || height.get() <= schedule.vesting_start.get()
    {
        return Ok(Amount::from_units(0));
    }

    let elapsed = height
        .get()
        .saturating_sub(schedule.vesting_start.get())
        .min(schedule.duration_blocks);
    let numerator = U256::from(allocation.units()) * U256::from(elapsed);
    let vested = (numerator / U256::from(schedule.duration_blocks)).low_u128();
    Ok(Amount::from_units(vested))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MonetaryError {
    ZeroMaximumSupply,
    FounderAllocationExceedsSupply,
    FounderAllocationNotIssued,
    ZeroInitialSubsidy,
    ZeroHalvingInterval,
    GenesisHasNoMiningSubsidy,
    MiningIssuanceExceedsBudget,
    ZeroVestingDuration,
    CliffBeforeVestingStart,
    AmountOverflow,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parameters() -> MonetaryParameters {
        MonetaryParameters {
            maximum_supply: Amount::from_units(1_000),
            genesis_founder_allocation: Amount::from_units(100),
            initial_block_subsidy: Amount::from_units(100),
            halving_interval: 2,
        }
    }

    #[test]
    fn halving_schedule_is_height_based_and_integer_only() {
        let policy = parameters();
        assert_eq!(
            policy.scheduled_subsidy(BlockHeight::new(1)),
            Ok(Amount::from_units(100))
        );
        assert_eq!(
            policy.scheduled_subsidy(BlockHeight::new(2)),
            Ok(Amount::from_units(100))
        );
        assert_eq!(
            policy.scheduled_subsidy(BlockHeight::new(3)),
            Ok(Amount::from_units(50))
        );
        assert_eq!(
            policy.scheduled_subsidy(BlockHeight::new(5)),
            Ok(Amount::from_units(25))
        );
        assert_eq!(
            policy.scheduled_subsidy(BlockHeight::new(257)),
            Ok(Amount::from_units(0))
        );
    }

    #[test]
    fn genesis_never_receives_mining_subsidy() {
        assert_eq!(
            parameters().scheduled_subsidy(BlockHeight::new(0)),
            Err(MonetaryError::GenesisHasNoMiningSubsidy)
        );
    }

    #[test]
    fn hard_cap_clamps_the_final_subsidy_and_then_stops() {
        let policy = parameters();
        assert_eq!(
            policy.block_subsidy(BlockHeight::new(1), Amount::from_units(850)),
            Ok(Amount::from_units(50))
        );
        assert_eq!(
            policy.block_subsidy(BlockHeight::new(2), Amount::from_units(900)),
            Ok(Amount::from_units(0))
        );
    }

    #[test]
    fn branch_total_issuance_includes_founder_reservation() {
        let policy = parameters();
        assert_eq!(
            policy.block_subsidy_from_total_issued(
                BlockHeight::new(1),
                Amount::from_units(100)
            ),
            Ok(Amount::from_units(100))
        );
        assert_eq!(
            policy.block_subsidy_from_total_issued(
                BlockHeight::new(1),
                Amount::from_units(99)
            ),
            Err(MonetaryError::FounderAllocationNotIssued)
        );
        assert_eq!(
            policy.block_subsidy_from_total_issued(
                BlockHeight::new(1),
                Amount::from_units(950)
            ),
            Ok(Amount::from_units(50))
        );
        assert_eq!(
            policy.block_subsidy_from_total_issued(
                BlockHeight::new(1),
                Amount::from_units(1_000)
            ),
            Ok(Amount::from_units(0))
        );
    }

    #[test]
    fn issuance_cannot_exceed_the_mining_budget() {
        assert_eq!(
            parameters().block_subsidy(BlockHeight::new(4), Amount::from_units(901)),
            Err(MonetaryError::MiningIssuanceExceedsBudget)
        );
    }

    #[test]
    fn invalid_monetary_parameters_fail_closed() {
        let mut policy = parameters();
        policy.halving_interval = 0;
        assert_eq!(policy.validate(), Err(MonetaryError::ZeroHalvingInterval));

        policy = parameters();
        policy.genesis_founder_allocation = Amount::from_units(1_001);
        assert_eq!(
            policy.validate(),
            Err(MonetaryError::FounderAllocationExceedsSupply)
        );
    }

    #[test]
    fn coinbase_claim_includes_fees_without_minting_them() {
        assert_eq!(
            maximum_coinbase_claim(Amount::from_units(7), Amount::from_units(3)),
            Ok(Amount::from_units(10))
        );
        assert_eq!(
            maximum_coinbase_claim(Amount::from_units(u128::MAX), Amount::from_units(1)),
            Err(MonetaryError::AmountOverflow)
        );
    }

    #[test]
    fn founder_vesting_obeys_cliff_and_linear_schedule() {
        let schedule = FounderVestingSchedule {
            vesting_start: BlockHeight::new(10),
            cliff_height: BlockHeight::new(15),
            duration_blocks: 20,
        };
        let allocation = Amount::from_units(1_000);
        assert_eq!(
            founder_vested_amount(allocation, schedule, BlockHeight::new(14)),
            Ok(Amount::from_units(0))
        );
        assert_eq!(
            founder_vested_amount(allocation, schedule, BlockHeight::new(15)),
            Ok(Amount::from_units(250))
        );
        assert_eq!(
            founder_vested_amount(allocation, schedule, BlockHeight::new(20)),
            Ok(Amount::from_units(500))
        );
        assert_eq!(
            founder_vested_amount(allocation, schedule, BlockHeight::new(30)),
            Ok(Amount::from_units(1_000))
        );
        assert_eq!(
            founder_vested_amount(allocation, schedule, BlockHeight::new(99)),
            Ok(Amount::from_units(1_000))
        );
    }

    #[test]
    fn invalid_vesting_schedules_fail_closed() {
        let zero_duration = FounderVestingSchedule {
            vesting_start: BlockHeight::new(1),
            cliff_height: BlockHeight::new(1),
            duration_blocks: 0,
        };
        assert_eq!(
            founder_vested_amount(Amount::from_units(1), zero_duration, BlockHeight::new(1)),
            Err(MonetaryError::ZeroVestingDuration)
        );

        let invalid_cliff = FounderVestingSchedule {
            vesting_start: BlockHeight::new(10),
            cliff_height: BlockHeight::new(9),
            duration_blocks: 10,
        };
        assert_eq!(
            invalid_cliff.validate(),
            Err(MonetaryError::CliffBeforeVestingStart)
        );
    }
}
