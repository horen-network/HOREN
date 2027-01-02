#![forbid(unsafe_code)]

//! Bounded, policy-separated transaction admission.
//!
//! Consensus block validity remains in horen-validation. This crate handles
//! local transaction-pool admission: network/expiry/fee policy, proof checks
//! against the current branch anchor, nullifier reservations, peer quotas,
//! bounded memory and revalidation after a reorganization.

use std::collections::{HashMap, HashSet};
use horen_primitives::{Hash32, NetworkId};
use horen_protocol::{ChainState, ProofVerifier, ShieldedTransaction};

pub const DEFAULT_MAX_TRANSACTIONS: usize = 10_000;
pub const DEFAULT_MAX_BYTES: usize = 64 * 1024 * 1024;
pub const DEFAULT_MAX_TRANSACTIONS_PER_PEER: usize = 100;
pub const DEFAULT_MAX_BYTES_PER_PEER: usize = 4 * 1024 * 1024;
pub const DEFAULT_MAX_EXPIRY_DISTANCE: u64 = 40;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MempoolConfig {
    pub max_transactions: usize,
    pub max_bytes: usize,
    pub max_transactions_per_peer: usize,
    pub max_bytes_per_peer: usize,
    pub minimum_fee_per_byte: u128,
    pub max_expiry_distance: u64,
}

impl Default for MempoolConfig {
    fn default() -> Self {
        Self {
            max_transactions: DEFAULT_MAX_TRANSACTIONS,
            max_bytes: DEFAULT_MAX_BYTES,
            max_transactions_per_peer: DEFAULT_MAX_TRANSACTIONS_PER_PEER,
            max_bytes_per_peer: DEFAULT_MAX_BYTES_PER_PEER,
            minimum_fee_per_byte: 1,
            max_expiry_distance: DEFAULT_MAX_EXPIRY_DISTANCE,
        }
    }
}

impl MempoolConfig {
    pub fn validate(self) -> Result<Self, AdmissionError> {
        if self.max_transactions == 0
            || self.max_bytes == 0
            || self.max_transactions_per_peer == 0
            || self.max_bytes_per_peer == 0
            || self.max_transactions_per_peer > self.max_transactions
            || self.max_bytes_per_peer > self.max_bytes
            || self.max_expiry_distance == 0
        {
            return Err(AdmissionError::InvalidConfiguration);
        }
        Ok(self)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdmissionContext {
    pub network_id: NetworkId,
    /// Height of the block that would include a newly admitted transaction.
    pub next_block_height: u64,
    /// Orchard anchor from the currently selected canonical parent state.
    pub orchard_anchor: Hash32,
    /// Nullifiers already spent on the selected canonical branch.
    pub spent_nullifiers: HashSet<Hash32>,
}

impl AdmissionContext {
    pub fn from_chain_state(network_id: NetworkId, next_block_height: u64, state: &ChainState) -> Self {
        Self {
            network_id,
            next_block_height,
            orchard_anchor: state.orchard_anchor(),
            spent_nullifiers: state.spent_nullifiers().clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AdmissionError {
    InvalidConfiguration,
    MalformedTransaction,
    WrongNetwork,
    Expired,
    ExpiryTooFar,
    FeeTooLow,
    DuplicateTransaction,
    NullifierConflict,
    PoolFull,
    PeerQuotaExceeded,
    ProofRejected,
    SizeOverflow,
}

#[derive(Clone, Debug)]
struct Entry {
    transaction: ShieldedTransaction,
    peer: Hash32,
    encoded_size: usize,
    txid: Hash32,
}

#[derive(Clone, Copy, Debug, Default)]
struct PeerUsage {
    transactions: usize,
    bytes: usize,
}

#[derive(Clone, Debug)]
pub struct Mempool {
    config: MempoolConfig,
    entries: HashMap<Hash32, Entry>,
    nullifier_owner: HashMap<Hash32, Hash32>,
    peer_usage: HashMap<Hash32, PeerUsage>,
    total_bytes: usize,
}

impl Mempool {
    pub fn new(config: MempoolConfig) -> Result<Self, AdmissionError> {
        let config = config.validate()?;
        Ok(Self {
            config,
            entries: HashMap::new(),
            nullifier_owner: HashMap::new(),
            peer_usage: HashMap::new(),
            total_bytes: 0,
        })
    }

    /// Canonical transaction identifier: domain-separated BLAKE3 of the
    /// exact consensus envelope bytes, never of a decoded/re-encoded subset.
    pub fn transaction_id(transaction: &ShieldedTransaction) -> Result<Hash32, AdmissionError> {
        let encoded = transaction.encode().map_err(|_| AdmissionError::MalformedTransaction)?;
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"HOREN_MEMPOOL_TXID_V1");
        hasher.update(&(encoded.len() as u64).to_le_bytes());
        hasher.update(&encoded);
        Ok(Hash32::new(*hasher.finalize().as_bytes()))
    }

    /// Validate structure and cheap policy first, enforce quotas, then invoke
    /// the real consensus-compatible shielded proof verifier. Mutation happens
    /// only after every check succeeds.
    pub fn admit<V: ProofVerifier>(
        &mut self,
        transaction: ShieldedTransaction,
        peer: Hash32,
        context: AdmissionContext,
        verifier: &V,
    ) -> Result<Hash32, AdmissionError> {
        transaction.validate_structure().map_err(|_| AdmissionError::MalformedTransaction)?;
        if transaction.network_id() != context.network_id {
            return Err(AdmissionError::WrongNetwork);
        }
        if transaction.expiry_height().get() < context.next_block_height {
            return Err(AdmissionError::Expired);
        }
        let expiry_distance = transaction.expiry_height().get()
            .checked_sub(context.next_block_height).ok_or(AdmissionError::Expired)?;
        if expiry_distance > self.config.max_expiry_distance {
            return Err(AdmissionError::ExpiryTooFar);
        }

        let encoded = transaction.encode().map_err(|_| AdmissionError::MalformedTransaction)?;
        let encoded_size = encoded.len();
        let txid = Self::transaction_id(&transaction)?;
        if self.entries.contains_key(&txid) {
            return Err(AdmissionError::DuplicateTransaction);
        }

        let required_fee = self.config.minimum_fee_per_byte
            .checked_mul(encoded_size as u128)
            .ok_or(AdmissionError::SizeOverflow)?;
        if transaction.fee().units() < required_fee {
            return Err(AdmissionError::FeeTooLow);
        }

        for nullifier in transaction.nullifiers() {
            if context.spent_nullifiers.contains(nullifier)
                || self.nullifier_owner.contains_key(nullifier)
            {
                return Err(AdmissionError::NullifierConflict);
            }
        }

        let peer_usage = self.peer_usage.get(&peer).copied().unwrap_or_default();
        let peer_next_count = peer_usage.transactions.checked_add(1).ok_or(AdmissionError::SizeOverflow)?;
        let peer_next_bytes = peer_usage.bytes.checked_add(encoded_size).ok_or(AdmissionError::SizeOverflow)?;
        let total_next_bytes = self.total_bytes.checked_add(encoded_size).ok_or(AdmissionError::SizeOverflow)?;
        if peer_next_count > self.config.max_transactions_per_peer
            || peer_next_bytes > self.config.max_bytes_per_peer
        {
            return Err(AdmissionError::PeerQuotaExceeded);
        }
        if self.entries.len() >= self.config.max_transactions || total_next_bytes > self.config.max_bytes {
            return Err(AdmissionError::PoolFull);
        }

        if !verifier.verify(&transaction, context.orchard_anchor) {
            return Err(AdmissionError::ProofRejected);
        }

        for nullifier in transaction.nullifiers() {
            self.nullifier_owner.insert(*nullifier, txid);
        }
        self.peer_usage.insert(peer, PeerUsage {
            transactions: peer_next_count,
            bytes: peer_next_bytes,
        });
        self.total_bytes = total_next_bytes;
        self.entries.insert(txid, Entry { transaction, peer, encoded_size, txid });
        Ok(txid)
    }

    /// Remove transactions confirmed by a consensus-accepted block.
    pub fn remove_confirmed(&mut self, confirmed: &[Hash32]) -> usize {
        let mut removed = 0;
        for txid in confirmed {
            if self.remove(*txid).is_some() { removed += 1; }
        }
        removed
    }

    /// Remove transactions that have expired at the next candidate height.
    pub fn expire(&mut self, next_block_height: u64) -> usize {
        let expired: Vec<Hash32> = self.entries.iter()
            .filter_map(|(id, entry)| {
                (entry.transaction.expiry_height().get() < next_block_height).then_some(*id)
            })
            .collect();
        self.remove_confirmed(&expired)
    }

    /// Revalidate the whole pool against a new canonical anchor after reorg.
    /// Invalid entries are dropped; valid entries are re-admitted under the
    /// same bounded local policy. No old nullifier reservation survives unless
    /// the corresponding transaction passes the new branch verifier.
    pub fn revalidate_after_reorg<V: ProofVerifier>(
        &mut self,
        context: AdmissionContext,
        verifier: &V,
    ) -> RevalidationSummary {
        let previous: Vec<Entry> = self.entries.drain().map(|(_, entry)| entry).collect();
        self.nullifier_owner.clear();
        self.peer_usage.clear();
        self.total_bytes = 0;
        let mut summary = RevalidationSummary { examined: previous.len(), retained: 0, dropped: 0 };
        for entry in previous {
            if self.admit(entry.transaction, entry.peer, context.clone(), verifier).is_ok() {
                summary.retained += 1;
            } else {
                summary.dropped += 1;
            }
        }
        summary
    }

    fn remove(&mut self, txid: Hash32) -> Option<Entry> {
        let entry = self.entries.remove(&txid)?;
        for nullifier in entry.transaction.nullifiers() {
            self.nullifier_owner.remove(nullifier);
        }
        self.total_bytes = self.total_bytes.saturating_sub(entry.encoded_size);
        if let Some(usage) = self.peer_usage.get_mut(&entry.peer) {
            usage.transactions = usage.transactions.saturating_sub(1);
            usage.bytes = usage.bytes.saturating_sub(entry.encoded_size);
            if usage.transactions == 0 {
                self.peer_usage.remove(&entry.peer);
            }
        }
        Some(entry)
    }

    pub fn get(&self, txid: &Hash32) -> Option<&ShieldedTransaction> {
        self.entries.get(txid).map(|entry| &entry.transaction)
    }

    pub fn contains_nullifier(&self, nullifier: &Hash32) -> bool {
        self.nullifier_owner.contains_key(nullifier)
    }

    pub fn len(&self) -> usize { self.entries.len() }

    pub fn is_empty(&self) -> bool { self.entries.is_empty() }

    pub fn total_bytes(&self) -> usize { self.total_bytes }

    pub fn transaction_ids(&self) -> HashSet<Hash32> {
        self.entries.keys().copied().collect()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RevalidationSummary {
    pub examined: usize,
    pub retained: usize,
    pub dropped: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use horen_primitives::{Amount, BlockHeight};
    use horen_protocol::ProofVerifier;

    struct TestVerifier;
    impl ProofVerifier for TestVerifier {
        fn verify(&self, transaction: &ShieldedTransaction, _: Hash32) -> bool {
            transaction.proof() == [0xAA]
        }
    }

    fn context() -> AdmissionContext {
        AdmissionContext {
            network_id: NetworkId::new([1; 16]),
            next_block_height: 10,
            orchard_anchor: Hash32::new([2; 32]),
            spent_nullifiers: HashSet::new(),
        }
    }

    fn tx(n: u8, fee: u128) -> ShieldedTransaction {
        ShieldedTransaction::new(
            NetworkId::new([1; 16]),
            BlockHeight::new(20),
            Amount::from_units(fee),
            vec![Hash32::new([n; 32])],
            vec![Hash32::new([n.wrapping_add(1); 32])],
            vec![0xAA],
        ).unwrap()
    }

    #[test]
    fn admits_only_verified_transactions_and_reserves_nullifiers() {
        let mut pool = Mempool::new(MempoolConfig { minimum_fee_per_byte: 0, ..Default::default() }).unwrap();
        let peer = Hash32::new([8; 32]);
        let transaction = tx(3, 10);
        let id = pool.admit(transaction.clone(), peer, context(), &TestVerifier).unwrap();
        assert_eq!(pool.get(&id), Some(&transaction));
        assert!(pool.contains_nullifier(&Hash32::new([3; 32])));
        assert_eq!(pool.admit(transaction, peer, context(), &TestVerifier), Err(AdmissionError::DuplicateTransaction));
    }

    #[test]
    fn canonical_chain_spent_nullifiers_are_rejected_before_pool_mutation() {
        let mut pool = Mempool::new(MempoolConfig { minimum_fee_per_byte: 0, ..Default::default() }).unwrap();
        let peer = Hash32::new([8; 32]);
        let mut ctx = context();
        ctx.spent_nullifiers.insert(Hash32::new([3; 32]));
        assert_eq!(
            pool.admit(tx(3, 10), peer, ctx, &TestVerifier),
            Err(AdmissionError::NullifierConflict)
        );
        assert!(pool.is_empty());
    }

    #[test]
    fn conflicting_nullifier_and_wrong_network_are_rejected_without_mutation() {
        let mut pool = Mempool::new(MempoolConfig { minimum_fee_per_byte: 0, ..Default::default() }).unwrap();
        let peer = Hash32::new([8; 32]);
        pool.admit(tx(3, 10), peer, context(), &TestVerifier).unwrap();
        let conflict = ShieldedTransaction::new(
            NetworkId::new([1; 16]), BlockHeight::new(20), Amount::from_units(10),
            vec![Hash32::new([3; 32])], vec![Hash32::new([99; 32])], vec![0xAA],
        ).unwrap();
        assert_eq!(pool.admit(conflict, peer, context(), &TestVerifier), Err(AdmissionError::NullifierConflict));
        let wrong = ShieldedTransaction::new(
            NetworkId::new([9; 16]), BlockHeight::new(20), Amount::from_units(10),
            vec![Hash32::new([5; 32])], vec![Hash32::new([6; 32])], vec![0xAA],
        ).unwrap();
        assert_eq!(pool.admit(wrong, peer, context(), &TestVerifier), Err(AdmissionError::WrongNetwork));
        assert_eq!(pool.len(), 1);
    }

    #[test]
    fn expiry_fee_and_peer_quotas_are_enforced() {
        let config = MempoolConfig {
            max_transactions: 5, max_bytes: 100_000,
            max_transactions_per_peer: 1, max_bytes_per_peer: 100_000,
            minimum_fee_per_byte: 1, max_expiry_distance: 30,
        };
        let mut pool = Mempool::new(config).unwrap();
        let peer = Hash32::new([8; 32]);
        assert_eq!(pool.admit(tx(3, 0), peer, context(), &TestVerifier), Err(AdmissionError::FeeTooLow));
        pool.admit(tx(3, 10_000), peer, context(), &TestVerifier).unwrap();
        assert_eq!(pool.admit(tx(4, 10_000), peer, context(), &TestVerifier), Err(AdmissionError::PeerQuotaExceeded));
        assert_eq!(pool.expire(21), 1);
        assert!(pool.is_empty());
    }

    #[test]
    fn reorg_revalidation_drops_transactions_expired_or_rejected_on_new_branch() {
        let mut pool = Mempool::new(MempoolConfig { minimum_fee_per_byte: 0, ..Default::default() }).unwrap();
        let peer = Hash32::new([8; 32]);
        pool.admit(tx(3, 10), peer, context(), &TestVerifier).unwrap();
        let mut next = context();
        next.next_block_height = 21;
        let summary = pool.revalidate_after_reorg(next, &TestVerifier);
        assert_eq!(summary, RevalidationSummary { examined: 1, retained: 0, dropped: 1 });
        assert!(pool.is_empty());
    }
}
