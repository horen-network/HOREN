#![forbid(unsafe_code)]

//! Experimental deterministic owner spending-policy checks.
//!
//! This crate implements Ed25519 owner/step-up signatures and owner-held
//! delayed recovery. It does not implement threshold cryptography or consensus
//! integration. A production node must bind these proofs to the canonical
//! transaction and apply policy state atomically with the block transition.

use horen_primitives::{Amount, BlockHeight, Hash32};
use ed25519_dalek::{Signature, VerifyingKey};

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
    pub owner_verifying_key: [u8; 32],
    pub step_up_verifying_key: [u8; 32],
    pub recovery_verifying_key: [u8; 32],
    pub recovery_delay_blocks: u64,
}

impl OwnerPolicy {
    pub fn validate(&self) -> Result<(), SpendError> {
        if self.period_blocks == 0 {
            return Err(SpendError::InvalidPeriod);
        }
        if self.recovery_delay_blocks == 0 {
            return Err(SpendError::InvalidRecoveryDelay);
        }
        if self.owner_verifying_key == [0; 32]
            || self.step_up_verifying_key == [0; 32]
            || self.recovery_verifying_key == [0; 32]
            || self.owner_verifying_key == self.step_up_verifying_key
            || self.owner_verifying_key == self.recovery_verifying_key
            || self.step_up_verifying_key == self.recovery_verifying_key
            || VerifyingKey::from_bytes(&self.owner_verifying_key).is_err()
            || VerifyingKey::from_bytes(&self.step_up_verifying_key).is_err()
            || VerifyingKey::from_bytes(&self.recovery_verifying_key).is_err()
        {
            return Err(SpendError::InvalidAuthorityKey);
        }
        Ok(())
    }

    /// Canonical fixed-width policy encoding (168 bytes).
    pub fn encode(&self) -> [u8; 168] {
        let mut out = [0u8; 168];
        let mut cursor = 0usize;
        out[cursor..cursor + 8].copy_from_slice(&self.version.to_le_bytes()); cursor += 8;
        out[cursor..cursor + 16].copy_from_slice(&self.per_transaction_limit.units().to_le_bytes()); cursor += 16;
        out[cursor..cursor + 16].copy_from_slice(&self.period_limit.units().to_le_bytes()); cursor += 16;
        out[cursor..cursor + 8].copy_from_slice(&self.period_blocks.to_le_bytes()); cursor += 8;
        out[cursor..cursor + 16].copy_from_slice(&self.step_up_threshold.units().to_le_bytes()); cursor += 16;
        out[cursor..cursor + 32].copy_from_slice(&self.owner_verifying_key); cursor += 32;
        out[cursor..cursor + 32].copy_from_slice(&self.step_up_verifying_key); cursor += 32;
        out[cursor..cursor + 32].copy_from_slice(&self.recovery_verifying_key); cursor += 32;
        out[cursor..cursor + 8].copy_from_slice(&self.recovery_delay_blocks.to_le_bytes());
        out
    }

    pub fn commitment(&self) -> Hash32 {
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"HOREN_OWNER_POLICY_V1");
        hasher.update(&self.encode());
        Hash32::new(*hasher.finalize().as_bytes())
    }
}

/// Transaction facts relevant to deterministic policy evaluation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SpendRequest {
    pub policy_version: u64,
    pub amount: Amount,
    pub height: BlockHeight,
    pub transaction_sighash: Hash32,
}

/// Real Ed25519 authorization verifier. Signatures bind the policy
/// commitment, version, amount, height and consensus transaction sighash.
pub struct Ed25519AuthorizationVerifier;

pub fn owner_authorization_message(policy: &OwnerPolicy, request: &SpendRequest) -> Vec<u8> {
    let mut message = Vec::with_capacity(128);
    message.extend_from_slice(b"HOREN_OWNER_SPEND_V1");
    message.extend_from_slice(policy.commitment().as_bytes());
    message.extend_from_slice(&request.policy_version.to_le_bytes());
    message.extend_from_slice(&request.amount.units().to_le_bytes());
    message.extend_from_slice(&request.height.get().to_le_bytes());
    message.extend_from_slice(request.transaction_sighash.as_bytes());
    message
}

pub fn step_up_authorization_message(policy: &OwnerPolicy, request: &SpendRequest) -> Vec<u8> {
    let mut message = Vec::with_capacity(160);
    message.extend_from_slice(b"HOREN_STEP_UP_V1");
    message.extend_from_slice(&owner_authorization_message(policy, request));
    message.extend_from_slice(&policy.step_up_verifying_key);
    message
}

impl AuthorizationVerifier for Ed25519AuthorizationVerifier {
    fn verify_owner(&self, policy: &OwnerPolicy, request: &SpendRequest, proof: &[u8]) -> bool {
        if proof.len() != 64 { return false; }
        let Ok(key) = VerifyingKey::from_bytes(&policy.owner_verifying_key) else { return false; };
        let Ok(signature) = Signature::from_slice(proof) else { return false; };
        key.verify_strict(&owner_authorization_message(policy, request), &signature).is_ok()
    }

    fn verify_step_up(&self, policy: &OwnerPolicy, request: &SpendRequest, proof: &[u8]) -> bool {
        if proof.len() != 64 { return false; }
        let Ok(key) = VerifyingKey::from_bytes(&policy.step_up_verifying_key) else { return false; };
        let Ok(signature) = Signature::from_slice(proof) else { return false; };
        key.verify_strict(&step_up_authorization_message(policy, request), &signature).is_ok()
    }
}

/// Recovery is authorized by a separate offline key controlled by the owner.
/// It rotates owner, step-up and recovery authorities after a deterministic delay.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RecoveryRequest {
    pub policy_version: u64,
    pub new_owner_verifying_key: [u8; 32],
    pub new_step_up_verifying_key: [u8; 32],
    pub new_recovery_verifying_key: [u8; 32],
    pub requested_at_height: BlockHeight,
    pub activation_height: BlockHeight,
}

pub fn recovery_authorization_message(policy: &OwnerPolicy, request: &RecoveryRequest) -> Vec<u8> {
    let mut message = Vec::with_capacity(192);
    message.extend_from_slice(b"HOREN_OWNER_RECOVERY_V1");
    message.extend_from_slice(policy.commitment().as_bytes());
    message.extend_from_slice(&request.policy_version.to_le_bytes());
    message.extend_from_slice(&request.new_owner_verifying_key);
    message.extend_from_slice(&request.new_step_up_verifying_key);
    message.extend_from_slice(&request.new_recovery_verifying_key);
    message.extend_from_slice(&request.requested_at_height.get().to_le_bytes());
    message.extend_from_slice(&request.activation_height.get().to_le_bytes());
    message
}

pub fn apply_recovery(
    policy: &OwnerPolicy,
    current_height: BlockHeight,
    request: RecoveryRequest,
    proof: &[u8],
) -> Result<OwnerPolicy, SpendError> {
    policy.validate()?;
    if request.policy_version != policy.version {
        return Err(SpendError::StalePolicyVersion);
    }
    if request.requested_at_height > current_height {
        return Err(SpendError::InvalidRecoveryRequestHeight);
    }
    let earliest = request.requested_at_height.get().checked_add(policy.recovery_delay_blocks)
        .ok_or(SpendError::AmountOverflow)?;
    if request.activation_height.get() < earliest {
        return Err(SpendError::RecoveryDelayNotSatisfied);
    }
    if request.new_owner_verifying_key == request.new_step_up_verifying_key
        || request.new_owner_verifying_key == request.new_recovery_verifying_key
        || request.new_step_up_verifying_key == request.new_recovery_verifying_key
        || VerifyingKey::from_bytes(&request.new_owner_verifying_key).is_err()
        || VerifyingKey::from_bytes(&request.new_step_up_verifying_key).is_err()
        || VerifyingKey::from_bytes(&request.new_recovery_verifying_key).is_err()
    {
        return Err(SpendError::InvalidAuthorityKey);
    }
    if proof.len() != 64 {
        return Err(SpendError::InvalidRecoveryAuthorization);
    }
    let key = VerifyingKey::from_bytes(&policy.recovery_verifying_key)
        .map_err(|_| SpendError::InvalidAuthorityKey)?;
    let signature = Signature::from_slice(proof)
        .map_err(|_| SpendError::InvalidRecoveryAuthorization)?;
    key.verify_strict(&recovery_authorization_message(policy, &request), &signature)
        .map_err(|_| SpendError::InvalidRecoveryAuthorization)?;
    if current_height < request.activation_height {
        return Err(SpendError::RecoveryPending);
    }
    let mut updated = *policy;
    updated.version = updated.version.checked_add(1).ok_or(SpendError::AmountOverflow)?;
    updated.owner_verifying_key = request.new_owner_verifying_key;
    updated.step_up_verifying_key = request.new_step_up_verifying_key;
    updated.recovery_verifying_key = request.new_recovery_verifying_key;
    Ok(updated)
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
    InvalidAuthorityKey,
    InvalidRecoveryDelay,
    RecoveryDelayNotSatisfied,
    InvalidRecoveryAuthorization,
    RecoveryPending,
    InvalidRecoveryRequestHeight,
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
        use ed25519_dalek::SigningKey;
        OwnerPolicy {
            version: 3,
            per_transaction_limit: Amount::from_units(80),
            period_limit: Amount::from_units(100),
            period_blocks: 10,
            step_up_threshold: Amount::from_units(50),
            owner_verifying_key: SigningKey::from_bytes(&[1; 32]).verifying_key().to_bytes(),
            step_up_verifying_key: SigningKey::from_bytes(&[2; 32]).verifying_key().to_bytes(),
            recovery_verifying_key: SigningKey::from_bytes(&[3; 32]).verifying_key().to_bytes(),
            recovery_delay_blocks: 100,
        }
    }

    fn request(amount: u128, height: u64) -> SpendRequest {
        SpendRequest {
            policy_version: 3,
            amount: Amount::from_units(amount),
            height: BlockHeight::new(height),
            transaction_sighash: Hash32::new([8; 32]),
        }
    }

    fn auth<'a>(owner: &'a [u8], step_up: &'a [u8]) -> SpendAuthorization<'a> {
        SpendAuthorization {
            owner_proof: owner,
            step_up_proof: step_up,
        }
    }

    #[test]
    fn policy_encoding_is_fixed_width_and_commits_all_authority_keys() {
        let first = policy();
        let mut second = first;
        second.recovery_verifying_key = ed25519_dalek::SigningKey::from_bytes(&[31; 32])
            .verifying_key().to_bytes();
        assert_eq!(first.encode().len(), 168);
        assert_ne!(first.commitment(), second.commitment());
        assert_eq!(first.validate(), Ok(()));
    }

    #[test]
    fn ed25519_owner_and_step_up_signatures_bind_transaction_and_policy() {
        use ed25519_dalek::{Signer, SigningKey};
        let owner = SigningKey::from_bytes(&[11; 32]);
        let step_up = SigningKey::from_bytes(&[12; 32]);
        let mut configured = policy();
        configured.owner_verifying_key = owner.verifying_key().to_bytes();
        configured.step_up_verifying_key = step_up.verifying_key().to_bytes();
        let request = request(60, 12);
        let owner_signature = owner.sign(&owner_authorization_message(&configured, &request));
        let step_signature = step_up.sign(&step_up_authorization_message(&configured, &request));
        let owner_bytes = owner_signature.to_bytes();
        let step_bytes = step_signature.to_bytes();
        let mut state = OwnerSpendState::default();
        assert_eq!(
            apply_spend(
                &mut state, &configured, request,
                auth(&owner_bytes, &step_bytes),
                &Ed25519AuthorizationVerifier,
            ),
            Ok(())
        );
        let mut changed_request = request;
        changed_request.transaction_sighash = Hash32::new([9; 32]);
        assert!(!Ed25519AuthorizationVerifier.verify_owner(
            &configured, &changed_request, &owner_bytes
        ));
    }

    #[test]
    fn offline_recovery_requires_recovery_key_and_delay_then_rotates_authorities() {
        use ed25519_dalek::{Signer, SigningKey};
        let recovery = SigningKey::from_bytes(&[13; 32]);
        let mut configured = policy();
        configured.recovery_verifying_key = recovery.verifying_key().to_bytes();
        let new_owner = SigningKey::from_bytes(&[21; 32]);
        let new_step_up = SigningKey::from_bytes(&[22; 32]);
        let new_recovery = SigningKey::from_bytes(&[23; 32]);
        let request = RecoveryRequest {
            policy_version: configured.version,
            new_owner_verifying_key: new_owner.verifying_key().to_bytes(),
            new_step_up_verifying_key: new_step_up.verifying_key().to_bytes(),
            new_recovery_verifying_key: new_recovery.verifying_key().to_bytes(),
            requested_at_height: BlockHeight::new(19),
            activation_height: BlockHeight::new(120),
        };
        let signature = recovery.sign(&recovery_authorization_message(&configured, &request));
        assert_eq!(
            apply_recovery(&configured, BlockHeight::new(19), request, &signature.to_bytes()),
            Err(SpendError::RecoveryPending)
        );
        assert_eq!(
            apply_recovery(&configured, BlockHeight::new(120), request, &signature.to_bytes())
                 .map(|updated| (updated.version, updated.owner_verifying_key, updated.recovery_verifying_key)),
            Ok((4, new_owner.verifying_key().to_bytes(), new_recovery.verifying_key().to_bytes()))
        );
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
