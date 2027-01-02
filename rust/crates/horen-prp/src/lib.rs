#![forbid(unsafe_code)]

//! HOREN PRP research implementation.
//!
//! This crate verifies BBS+ per-verifier anonymous credential presentations,
//! strictly verifies a pinned drand beacon, and calculates deterministic
//! redistribution plans from an existing coin pool. It deliberately cannot
//! activate PRP or mutate consensus state. PRP remains disabled.

use affinidi_bbs::{proof_verify_with_nym, Ciphersuite, Proof, Pseudonym, PublicKey};
use drand::{Beacon, ChainHash, ChainInfo, Verifier};
use horen_primitives::Hash32;
use std::collections::HashSet;

pub const PRP_ENABLED: bool = false;
pub const MAX_PRP_PARTICIPANTS: usize = 1_000_000;
pub const CREDENTIAL_HEADER: &[u8] = b"HOREN_PRP_CREDENTIAL_V1";
const ELIGIBILITY_MESSAGE: &[u8] = b"HOREN_PRP_ELIGIBLE_V1";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrpError {
    Disabled,
    InvalidBeaconChain,
    InvalidBeacon,
    InvalidSnapshot,
    CredentialProofTooLarge,
    WrongBeaconRound,
    InvalidIssuerKey,
    InvalidCredential,
    DuplicateParticipant,
    DuplicatePayoutCommitment,
    EmptySnapshot,
    InvalidWinnerCount,
    InsufficientExistingBalance,
    PoolAmountZero,
    ParticipantLimitExceeded,
    PayoutConservationFailure,
}

pub struct PinnedDrandVerifier {
    chain_hash: [u8; 32],
    verifier: Verifier,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VerifiedRandomness {
    chain_hash: [u8; 32],
    round: u64,
    randomness: [u8; 32],
}

impl VerifiedRandomness {
    pub const fn chain_hash(&self) -> [u8; 32] { self.chain_hash }
    pub const fn round(&self) -> u64 { self.round }
    pub const fn randomness(&self) -> [u8; 32] { self.randomness }
}

impl PinnedDrandVerifier {
    /// Build trust only from a chain-info document matching an out-of-band
    /// expected chain hash. A relay-provided /info document is never trusted
    /// without this pin.
    pub fn from_info_json(
        info_json: &[u8],
        expected_chain_hash: [u8; 32],
    ) -> Result<Self, PrpError> {
        let expected = ChainHash::from_bytes(expected_chain_hash);
        let info = ChainInfo::from_json(info_json, &expected)
            .map_err(|_| PrpError::InvalidBeaconChain)?;
        let verifier = Verifier::new(&info).map_err(|_| PrpError::InvalidBeaconChain)?;
        if verifier.chain_hash() != expected {
            return Err(PrpError::InvalidBeaconChain);
        }
        Ok(Self { chain_hash: expected_chain_hash, verifier })
    }

    /// Verify the exact committed round. Callers must never substitute a
    /// later round if this one is unavailable; doing so permits selective
    /// beacon withholding to influence winner selection.
    pub fn verify_round(
        &self,
        expected_round: u64,
        beacon: &Beacon,
    ) -> Result<VerifiedRandomness, PrpError> {
        if beacon.round != expected_round {
            return Err(PrpError::WrongBeaconRound);
        }
        let verified = self.verifier.verify_round(expected_round, beacon)
            .map_err(|_| PrpError::InvalidBeacon)?;
        let mut randomness = [0u8; 32];
        randomness.copy_from_slice(verified.randomness());
        Ok(VerifiedRandomness {
            chain_hash: self.chain_hash,
            round: expected_round,
            randomness,
        })
    }

    pub const fn chain_hash(&self) -> [u8; 32] { self.chain_hash }
}

/// An anonymous BBS+ presentation for one PRP epoch. The BBS proof must reveal
/// exactly the eligibility marker and epoch, plus one committed payout
/// commitment. The holder's nym_secret remains undisclosed.
#[derive(Clone, Debug)]
pub struct CredentialPresentation {
    pub proof_bytes: Vec<u8>,
    pub pseudonym_bytes: Vec<u8>,
    pub epoch_id: [u8; 32],
    pub payout_commitment: Hash32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PrpSnapshot {
    pub network_id: [u8; 16],
    pub epoch_id: [u8; 32],
    pub snapshot_root: Hash32,
    pub beacon_round: u64,
    /// Coins already held by the PRP pool before this epoch.
    pub pool_amount: u128,
    /// Independently proven spendable balance of the existing pool.
    pub available_balance: u128,
    pub winner_count: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Payout {
    pub participant_nullifier: Hash32,
    /// Commitment to a shielded payout receiver; the receiver is not exposed.
    pub payout_commitment: Hash32,
    pub amount: u128,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Distribution {
    pub epoch_id: [u8; 32],
    pub beacon_round: u64,
    pub payout_root: Hash32,
    pub payouts: Vec<Payout>,
    pub total_distributed: u128,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VerifiedParticipant {
    nullifier: Hash32,
    payout_commitment: Hash32,
}

impl VerifiedParticipant {
    pub const fn nullifier(&self) -> Hash32 { self.nullifier }
    pub const fn payout_commitment(&self) -> Hash32 { self.payout_commitment }
}

pub struct PrpVerifier {
    network_id: [u8; 16],
    issuer_key: PublicKey,
    beacon_verifier: PinnedDrandVerifier,
}

impl PrpVerifier {
    pub fn new(
        network_id: [u8; 16],
        issuer_public_key: &[u8],
        info_json: &[u8],
        expected_chain_hash: [u8; 32],
    ) -> Result<Self, PrpError> {
        let issuer_key_bytes: &[u8; 96] = issuer_public_key.try_into()
            .map_err(|_| PrpError::InvalidIssuerKey)?;
        let issuer_key = PublicKey::from_bytes(issuer_key_bytes)
            .map_err(|_| PrpError::InvalidIssuerKey)?;
        let beacon_verifier = PinnedDrandVerifier::from_info_json(info_json, expected_chain_hash)?;
        Ok(Self { network_id, issuer_key, beacon_verifier })
    }

    /// Verify a BBS+ per-verifier pseudonym proof for this exact network,
    /// epoch and snapshot. The same holder secret yields one pseudonym within
    /// the epoch and different pseudonyms in other epochs.
    pub fn verify_participant(
        &self,
        snapshot: &PrpSnapshot,
        presentation: &CredentialPresentation,
    ) -> Result<VerifiedParticipant, PrpError> {
        if snapshot.network_id != self.network_id || presentation.epoch_id != snapshot.epoch_id {
            return Err(PrpError::InvalidSnapshot);
        }
        if presentation.proof_bytes.is_empty() || presentation.proof_bytes.len() > 16 * 1024
            || presentation.pseudonym_bytes.len() != 48
        {
            return Err(PrpError::CredentialProofTooLarge);
        }
        if presentation.payout_commitment == Hash32::new([0; 32]) {
            return Err(PrpError::InvalidCredential);
        }
        let proof = Proof::from_bytes(&presentation.proof_bytes);
        let pseudonym_bytes: &[u8; 48] = presentation.pseudonym_bytes.as_slice().try_into()
            .map_err(|_| PrpError::InvalidCredential)?;
        let pseudonym = Pseudonym::from_bytes(pseudonym_bytes)
            .map_err(|_| PrpError::InvalidCredential)?;

        let eligibility = ELIGIBILITY_MESSAGE;
        let epoch = snapshot.epoch_id;
        let disclosed_messages: [&[u8]; 2] = [eligibility, &epoch];
        let disclosed_indexes = [0usize, 1usize];
        let disclosed_committed_messages: [&[u8]; 1] = [presentation.payout_commitment.as_bytes()];
        let disclosed_committed_indexes = [0usize];

        let context_id = pseudonym_context(self.network_id, snapshot.epoch_id);
        let presentation_header = presentation_header(snapshot, presentation.payout_commitment);
        let valid = proof_verify_with_nym(
            &self.issuer_key,
            &proof,
            CREDENTIAL_HEADER,
            &presentation_header,
            &pseudonym,
            &context_id,
            2,
            &disclosed_messages,
            &disclosed_indexes,
            &disclosed_committed_messages,
            &disclosed_committed_indexes,
            Ciphersuite::Bls12381Sha256,
        ).map_err(|_| PrpError::InvalidCredential)?;

        if !valid {
            return Err(PrpError::InvalidCredential);
        }
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"HOREN_PRP_EPOCH_NULLIFIER_V1");
        hasher.update(&self.network_id);
        hasher.update(&snapshot.epoch_id);
        hasher.update(&pseudonym.to_bytes());
        Ok(VerifiedParticipant {
            nullifier: Hash32::new(*hasher.finalize().as_bytes()),
            payout_commitment: presentation.payout_commitment,
        })
    }

    pub fn verify_beacon(
        &self,
        snapshot: &PrpSnapshot,
        beacon: &Beacon,
    ) -> Result<VerifiedRandomness, PrpError> {
        if snapshot.network_id != self.network_id {
            return Err(PrpError::InvalidSnapshot);
        }
        self.beacon_verifier.verify_round(snapshot.beacon_round, beacon)
    }

    /// Calculate a deterministic payout plan. This does not mutate consensus
    /// state or transfer coins. Activation remains impossible in this crate.
    pub fn calculate_distribution(
        &self,
        snapshot: &PrpSnapshot,
        randomness: &VerifiedRandomness,
        participants: &[VerifiedParticipant],
    ) -> Result<Distribution, PrpError> {
        if snapshot.network_id != self.network_id {
            return Err(PrpError::InvalidSnapshot);
        }
        if randomness.chain_hash != self.beacon_verifier.chain_hash()
            || randomness.round != snapshot.beacon_round
        {
            return Err(PrpError::InvalidBeacon);
        }
        compute_distribution(snapshot, randomness, participants)
    }
}

fn pseudonym_context(network_id: [u8; 16], epoch_id: [u8; 32]) -> Vec<u8> {
    let mut context = Vec::with_capacity(64);
    context.extend_from_slice(b"HOREN_PRP_VERIFIER_CONTEXT_V1");
    context.extend_from_slice(&network_id);
    context.extend_from_slice(&epoch_id);
    context
}

fn presentation_header(snapshot: &PrpSnapshot, payout_commitment: Hash32) -> Vec<u8> {
    let mut header = Vec::with_capacity(128);
    header.extend_from_slice(b"HOREN_PRP_PRESENTATION_V1");
    header.extend_from_slice(&snapshot.network_id);
    header.extend_from_slice(&snapshot.epoch_id);
    header.extend_from_slice(snapshot.snapshot_root.as_bytes());
    header.extend_from_slice(&snapshot.beacon_round.to_le_bytes());
    header.extend_from_slice(payout_commitment.as_bytes());
    header
}

fn compute_distribution(
    snapshot: &PrpSnapshot,
    randomness: &VerifiedRandomness,
    participants: &[VerifiedParticipant],
) -> Result<Distribution, PrpError> {
    if participants.is_empty() { return Err(PrpError::EmptySnapshot); }
    if participants.len() > MAX_PRP_PARTICIPANTS {
        return Err(PrpError::ParticipantLimitExceeded);
    }
    if snapshot.pool_amount == 0 { return Err(PrpError::PoolAmountZero); }
    if snapshot.pool_amount > snapshot.available_balance {
        return Err(PrpError::InsufficientExistingBalance);
    }
    let winners = snapshot.winner_count as usize;
    if winners == 0 || winners > participants.len() {
        return Err(PrpError::InvalidWinnerCount);
    }

    let mut nullifiers = HashSet::with_capacity(participants.len());
    let mut payout_commitments = HashSet::with_capacity(participants.len());
    let mut ranked = Vec::with_capacity(participants.len());
    for participant in participants {
        if !nullifiers.insert(participant.nullifier) {
            return Err(PrpError::DuplicateParticipant);
        }
        if !payout_commitments.insert(participant.payout_commitment) {
            return Err(PrpError::DuplicatePayoutCommitment);
        }
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"HOREN_PRP_WINNER_RANK_V1");
        hasher.update(&snapshot.network_id);
        hasher.update(&snapshot.epoch_id);
        hasher.update(snapshot.snapshot_root.as_bytes());
        hasher.update(&randomness.randomness);
        hasher.update(participant.nullifier.as_bytes());
        ranked.push((*hasher.finalize().as_bytes(), *participant));
    }
    ranked.sort_by(|left, right| left.0.cmp(&right.0));

    let selected = &ranked[..winners];
    let base = snapshot.pool_amount / winners as u128;
    let remainder = snapshot.pool_amount % winners as u128;
    let mut payouts = Vec::with_capacity(winners);
    for (index, (_, participant)) in selected.iter().enumerate() {
        let amount = base + if (index as u128) < remainder { 1 } else { 0 };
        payouts.push(Payout {
            participant_nullifier: participant.nullifier,
            payout_commitment: participant.payout_commitment,
            amount,
        });
    }
    let total_distributed = payouts.iter().try_fold(0u128, |sum, payout| sum.checked_add(payout.amount))
        .ok_or(PrpError::PayoutConservationFailure)?;
    if total_distributed != snapshot.pool_amount {
        return Err(PrpError::PayoutConservationFailure);
    }
    let payout_root = payout_merkle_root(snapshot.epoch_id, &payouts);
    Ok(Distribution {
        epoch_id: snapshot.epoch_id,
        beacon_round: randomness.round,
        payout_root,
        payouts,
        total_distributed,
    })
}

fn payout_merkle_root(epoch_id: [u8; 32], payouts: &[Payout]) -> Hash32 {
    let mut level: Vec<[u8; 32]> = payouts.iter().map(|payout| {
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"HOREN_PRP_PAYOUT_LEAF_V1");
        hasher.update(&epoch_id);
        hasher.update(payout.participant_nullifier.as_bytes());
        hasher.update(payout.payout_commitment.as_bytes());
        hasher.update(&payout.amount.to_le_bytes());
        *hasher.finalize().as_bytes()
    }).collect();
    while level.len() > 1 {
        let mut next = Vec::with_capacity(level.len().div_ceil(2));
        for pair in level.chunks(2) {
            let right = pair.get(1).unwrap_or(&pair[0]);
            let mut hasher = blake3::Hasher::new();
            hasher.update(b"HOREN_PRP_PAYOUT_NODE_V1");
            hasher.update(&pair[0]);
            hasher.update(right);
            next.push(*hasher.finalize().as_bytes());
        }
        level = next;
    }
    Hash32::new(level[0])
}

/// Explicitly fail closed. No caller can activate PRP through this crate.
pub fn apply_to_consensus(_distribution: &Distribution) -> Result<(), PrpError> {
    if PRP_ENABLED { Ok(()) } else { Err(PrpError::Disabled) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot() -> PrpSnapshot {
        PrpSnapshot {
            network_id: [1; 16],
            epoch_id: [2; 32],
            snapshot_root: Hash32::new([3; 32]),
            beacon_round: 500,
            pool_amount: 101,
            available_balance: 101,
            winner_count: 3,
        }
    }

    fn participants() -> Vec<VerifiedParticipant> {
        (0..5).map(|i| VerifiedParticipant {
            nullifier: Hash32::new([i + 1; 32]),
            payout_commitment: Hash32::new([i + 11; 32]),
        }).collect()
    }

    fn randomness() -> VerifiedRandomness {
        VerifiedRandomness { chain_hash: [4; 32], round: 500, randomness: [5; 32] }
    }

    #[test]
    fn distribution_is_deterministic_and_conserves_existing_pool() {
        let snapshot = snapshot();
        let random = randomness();
        let participants = participants();
        let first = compute_distribution(&snapshot, &random, &participants).unwrap();
        let mut reversed = participants.clone();
        reversed.reverse();
        let second = compute_distribution(&snapshot, &random, &reversed).unwrap();
        assert_eq!(first, second);
        assert_eq!(first.total_distributed, 101);
        assert_eq!(first.payouts.iter().map(|p| p.amount).sum::<u128>(), 101);
        assert_eq!(first.payouts.len(), 3);
        assert_eq!(first.payouts.iter().map(|p| p.amount).collect::<Vec<_>>(), vec![34, 34, 33]);
    }

    #[test]
    fn duplicate_credentials_and_duplicate_payout_commitments_are_rejected() {
        let snapshot = snapshot();
        let random = randomness();
        let mut duplicate = participants();
        duplicate[1].nullifier = duplicate[0].nullifier;
        assert_eq!(compute_distribution(&snapshot, &random, &duplicate), Err(PrpError::DuplicateParticipant));
        let mut duplicate_receiver = participants();
        duplicate_receiver[1].payout_commitment = duplicate_receiver[0].payout_commitment;
        assert_eq!(compute_distribution(&snapshot, &random, &duplicate_receiver), Err(PrpError::DuplicatePayoutCommitment));
    }

    #[test]
    fn no_new_issuance_and_activation_is_hard_disabled() {
        let result = compute_distribution(&snapshot(), &randomness(), &participants()).unwrap();
        assert_eq!(result.total_distributed, snapshot().pool_amount);
        assert_eq!(apply_to_consensus(&result), Err(PrpError::Disabled));
        assert!(!PRP_ENABLED);
    }

    #[test]
    fn insufficient_existing_balance_is_rejected() {
        let mut snapshot = snapshot();
        snapshot.available_balance = 100;
        assert_eq!(
            compute_distribution(&snapshot, &randomness(), &participants()),
            Err(PrpError::InsufficientExistingBalance)
        );
    }
}
