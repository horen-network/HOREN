#![forbid(unsafe_code)]

//! Experimental deterministic owner spending-policy checks.
//!
//! This crate does not implement signatures, threshold cryptography, guardian
//! recovery, or consensus integration. A production node must provide a
//! reviewed authorization verifier and apply this logic atomically with the
//! transaction state transition.

use horen_primitives::{Amount, BlockHeight};

pub const MAX_AUTHORIZATION_PROOF_BYTES: usize = 4_096;

/// Owner-selected limits. Periods are fixed-height epochs aligned to genesis:
/// epoch = block_height / period_blocks. This is deterministic and bounded,
/// but it is not a trailing/rolling window.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OwnerPolicy {
    pub version: u64,
    pub per_transaction_limit: Amount,
    pub period_limit: Amount,
    pub period_blocks: u64,
    /// A step-up proof is required when amount is strictly greater than this.
    pub step_up_threshold: Amount,
}

impl OwnerPolicy {
    pub const fn validate(&self) -> Result<(), SpendError> {
        if self.period_blocks == 0 {
            return Err(SpendError::InvalidPeriod);
        }
        Ok(())
    }
}

/// Transaction facts relevant to deterministic policy evaluation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SpendRequest {
    pub policy_version: u64,
    pub amount: Amount,
    pub height: BlockHeight,
}

/// Opaque authorization material. The protocol crate does not parse it.
#[derive(Clone, Copy, Debug)]
pub struct SpendAuthorization<'a> {
    pub owner_proof: &'a [u8],
    pub step_up_proof: &'a [u8],
}

/// Cryptographic boundary. Production implementations must verify proofs
/// against the policy commitment, owner authority, amount, height and
/// transaction sighash. Test mocks must never be linked into a node.
pub trait AuthorizationVerifier {
    fn verify_owner(
        &self,
        policy: &OwnerPolicy,
        request: &SpendRequest,
        proof: &[u8],
    ) -> bool;

    fn verify_step_up(
        &self,
        policy: &OwnerPolicy,
        request: &SpendRequest,
        proof: &[u8],
    ) -> bool;
}

/// Consensus state for one owner's periodic spending allowance.
/// Reorg handling must restore the state snapshot for the selected branch.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct OwnerSpendState {
    period_index: Option<u64>,
    spent_in_period: Amount,
    last_height: Option<BlockHeight>,
}

impl OwnerSpendState {
    pub const fn spent_in_period(&self) -> Amount {
        self.spent_in_period
    }

    pub const fn period_index(&self) -> Option<u64> {
        self.period_index
    }

    pub const fn last_height(&self) -> Option<BlockHeight> {
        self.last_height
    }
}

/// Apply a spend only after every policy and authorization check succeeds.
/// Failure leaves state unchanged. Transaction replay/nullifier checks remain
/// the responsibility of the transaction state-transition module.
pub fn apply_spend<V: AuthorizationVerifier>(
    state: &mut OwnerSpendState,
    policy: &OwnerPolicy,
    request: SpendRequest,
    authorization: SpendAuthorization<'_>,
    verifier: &V,
) -> Result<(), SpendError> {
    policy.validate()?;

    if request.amount.units() == 0 {
        return Err(SpendError::ZeroAmount);
    }
    if request.policy_version != policy.version {
        return Err(SpendError::StalePolicyVersion);
    }
    if let Some(last_height) = state.last_height {
        if request.height < last_height {
            return Err(SpendError::HeightRegression);
        }
    }

    if authorization.owner_proof.is_empty() {
        return Err(SpendError::MissingOwnerProof);
    }
    if authorization.owner_proof.len() > MAX_AUTHORIZATION_PROOF_BYTES {
        return Err(SpendError::OwnerProofTooLarge);
    }
    if authorization.step_up_proof.len() > MAX_AUTHORIZATION_PROOF_BYTES {
        return Err(SpendError::StepUpProofTooLarge);
    }

    if request.amount > policy.per_transaction_limit {
        return Err(SpendError::PerTransactionLimitExceeded);
    }

    let period_index = request.height.get() / policy.period_blocks;
    let current_period_spend = match state.period_index {
        Some(previous_period) if previous_period == period_index => state.spent_in_period,
        Some(previous_period) if previous_period > period_index => {
            return Err(SpendError::HeightRegression);
        }
        _ => Amount::from_units(0),
    };

    let next_period_spend = current_period_spend
        .checked_add(request.amount)
        .ok_or(SpendError::AmountOverflow)?;
    if next_period_spend > policy.period_limit {
        return Err(SpendError::PeriodLimitExceeded);
    }

    if !verifier.verify_owner(policy, &request, authorization.owner_proof) {
        return Err(SpendError::InvalidOwnerAuthorization);
    }

    if request.amount > policy.step_up_threshold {
        if authorization.step_up_proof.is_empty() {
            return Err(SpendError::MissingStepUpAuthorization);
        }
        if !verifier.verify_step_up(policy, &request, authorization.step_up_proof) {
            return Err(SpendError::InvalidStepUpAuthorization);
        }
    } else if !authorization.step_up_proof.is_empty() {
        return Err(SpendError::UnexpectedStepUpAuthorization);
    }

    state.period_index = Some(period_index);
    state.spent_in_period = next_period_spend;
    state.last_height = Some(request.height);
    Ok(())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SpendError {
    InvalidPeriod,
    ZeroAmount,
    StalePolicyVersion,
    HeightRegression,
    MissingOwnerProof,
    OwnerProofTooLarge,
    StepUpProofTooLarge,
    PerTransactionLimitExceeded,
    PeriodLimitExceeded,
    AmountOverflow,
    InvalidOwnerAuthorization,
    MissingStepUpAuthorization,
    InvalidStepUpAuthorization,
    UnexpectedStepUpAuthorization,
}

#[cfg(test)]
mod tests {
    use super::*;

    struct AcceptAll;

    impl AuthorizationVerifier for AcceptAll {
        fn verify_owner(&self, _: &OwnerPolicy, _: &SpendRequest, proof: &[u8]) -> bool {
            proof == &[1]
        }

        fn verify_step_up(&self, _: &OwnerPolicy, _: &SpendRequest, proof: &[u8]) -> bool {
            proof == &[2]
        }
    }

    struct RejectOwner;

    impl AuthorizationVerifier for RejectOwner {
        fn verify_owner(&self, _: &OwnerPolicy, _: &SpendRequest, _: &[u8]) -> bool {
            false
        }

        fn verify_step_up(&self, _: &OwnerPolicy, _: &SpendRequest, _: &[u8]) -> bool {
            true
        }
    }

    fn policy() -> OwnerPolicy {
        OwnerPolicy {
            version: 3,
            per_transaction_limit: Amount::from_units(80),
            period_limit: Amount::from_units(100),
            period_blocks: 10,
            step_up_threshold: Amount::from_units(50),
        }
    }

    fn request(amount: u128, height: u64) -> SpendRequest {
        SpendRequest {
            policy_version: 3,
            amount: Amount::from_units(amount),
            height: BlockHeight::new(height),
        }
    }

    fn auth(owner: &'static [u8], step_up: &'static [u8]) -> SpendAuthorization<'static> {
        SpendAuthorization {
            owner_proof: owner,
            step_up_proof: step_up,
        }
    }

    #[test]
    fn normal_spend_updates_period_state() {
        let mut state = OwnerSpendState::default();
        assert_eq!(
            apply_spend(&mut state, &policy(), request(40, 12), auth(&[1], &[]), &AcceptAll),
            Ok(())
        );
        assert_eq!(state.period_index(), Some(1));
        assert_eq!(state.spent_in_period(), Amount::from_units(40));
        assert_eq!(state.last_height(), Some(BlockHeight::new(12)));
    }

    #[test]
    fn step_up_is_required_only_above_threshold() {
        let mut at_threshold = OwnerSpendState::default();
        assert_eq!(
            apply_spend(&mut at_threshold, &policy(), request(50, 12), auth(&[1], &[]), &AcceptAll),
            Ok(())
        );

        let mut above_threshold = OwnerSpendState::default();
        assert_eq!(
            apply_spend(&mut above_threshold, &policy(), request(51, 12), auth(&[1], &[]), &AcceptAll),
            Err(SpendError::MissingStepUpAuthorization)
        );
        assert_eq!(
            apply_spend(&mut above_threshold, &policy(), request(51, 12), auth(&[1], &[2]), &AcceptAll),
            Ok(())
        );
        assert_eq!(above_threshold.spent_in_period(), Amount::from_units(51));
    }

    #[test]
    fn per_transaction_and_period_limits_are_enforced() {
        let mut state = OwnerSpendState::default();
        assert_eq!(
            apply_spend(&mut state, &policy(), request(81, 12), auth(&[1], &[2]), &AcceptAll),
            Err(SpendError::PerTransactionLimitExceeded)
        );
        assert_eq!(
            apply_spend(&mut state, &policy(), request(80, 12), auth(&[1], &[2]), &AcceptAll),
            Ok(())
        );
        assert_eq!(
            apply_spend(&mut state, &policy(), request(21, 13), auth(&[1], &[]), &AcceptAll),
            Err(SpendError::PeriodLimitExceeded)
        );
        assert_eq!(state.spent_in_period(), Amount::from_units(80));
    }

    #[test]
    fn period_resets_at_genesis_aligned_epoch_boundary() {
        let mut state = OwnerSpendState::default();
        apply_spend(&mut state, &policy(), request(80, 19), auth(&[1], &[2]), &AcceptAll).unwrap();
        apply_spend(&mut state, &policy(), request(80, 20), auth(&[1], &[2]), &AcceptAll).unwrap();
        assert_eq!(state.period_index(), Some(2));
        assert_eq!(state.spent_in_period(), Amount::from_units(80));
    }

    #[test]
    fn stale_policy_and_height_regression_fail_without_mutation() {
        let mut state = OwnerSpendState::default();
        apply_spend(&mut state, &policy(), request(20, 15), auth(&[1], &[]), &AcceptAll).unwrap();

        let mut stale = request(10, 16);
        stale.policy_version = 2;
        assert_eq!(
            apply_spend(&mut state, &policy(), stale, auth(&[1], &[]), &AcceptAll),
            Err(SpendError::StalePolicyVersion)
        );
        assert_eq!(
            apply_spend(&mut state, &policy(), request(10, 14), auth(&[1], &[]), &AcceptAll),
            Err(SpendError::HeightRegression)
        );
        assert_eq!(state.spent_in_period(), Amount::from_units(20));
        assert_eq!(state.last_height(), Some(BlockHeight::new(15)));
    }

    #[test]
    fn invalid_authorization_and_bad_policy_do_not_mutate_state() {
        let mut state = OwnerSpendState::default();
        assert_eq!(
            apply_spend(&mut state, &policy(), request(20, 15), auth(&[1], &[]), &RejectOwner),
            Err(SpendError::InvalidOwnerAuthorization)
        );
        let mut invalid_policy = policy();
        invalid_policy.period_blocks = 0;
        assert_eq!(
            apply_spend(
                &mut state,
                &invalid_policy,
                request(20, 15),
                auth(&[1], &[]),
                &AcceptAll
            ),
            Err(SpendError::InvalidPeriod)
        );
        assert_eq!(state, OwnerSpendState::default());
    }

    #[test]
    fn proof_lengths_and_step_up_canonicality_are_enforced() {
        let mut state = OwnerSpendState::default();
        let too_large = vec![0; MAX_AUTHORIZATION_PROOF_BYTES + 1];
        assert_eq!(
            apply_spend(
                &mut state,
                &policy(),
                request(10, 1),
                SpendAuthorization { owner_proof: &too_large, step_up_proof: &[] },
                &AcceptAll
            ),
            Err(SpendError::OwnerProofTooLarge)
        );
        assert_eq!(
            apply_spend(&mut state, &policy(), request(10, 1), auth(&[1], &[2]), &AcceptAll),
            Err(SpendError::UnexpectedStepUpAuthorization)
        );
        assert_eq!(state, OwnerSpendState::default());
    }
}
