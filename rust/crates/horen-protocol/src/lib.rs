#![forbid(unsafe_code)]

//! Experimental transaction/state boundary.
//!
//! This crate defines the canonical shielded transaction envelope and
//! branch-local nullifier, Orchard note-tree, and issuance state. The reviewed
//! Ironwood proof verifier is supplied by the horen-shielded adapter.

use std::collections::{BTreeMap, HashSet};


use horen_primitives::{Amount, BlockHeight, Hash32, NetworkId};

pub const TRANSACTION_VERSION: u16 = 1;
pub const MAX_NULLIFIERS: usize = 64;
pub const MAX_OUTPUT_COMMITMENTS: usize = 64;
pub const MAX_PROOF_BYTES: usize = 1_000_000;
pub const MAX_ENCODED_TRANSACTION_BYTES: usize = 1_004_146;

/// Canonical shielded transaction envelope. Amounts and recipients are not
/// exposed in this public envelope; the proof is opaque to this crate.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShieldedTransaction {
    version: u16,
    network_id: NetworkId,
    expiry_height: BlockHeight,
    fee: Amount,
    nullifiers: Vec<Hash32>,
    output_commitments: Vec<Hash32>,
    proof: Vec<u8>,
}

impl ShieldedTransaction {
    pub fn new(
        network_id: NetworkId,
        expiry_height: BlockHeight,
        fee: Amount,
        nullifiers: Vec<Hash32>,
        output_commitments: Vec<Hash32>,
        proof: Vec<u8>,
    ) -> Result<Self, TransactionError> {
        let tx = Self {
            version: TRANSACTION_VERSION,
            network_id,
            expiry_height,
            fee,
            nullifiers,
            output_commitments,
            proof,
        };
        tx.validate_structure()?;
        Ok(tx)
    }

    pub const fn version(&self) -> u16 {
        self.version
    }

    pub const fn network_id(&self) -> NetworkId {
        self.network_id
    }

    pub const fn expiry_height(&self) -> BlockHeight {
        self.expiry_height
    }

    pub const fn fee(&self) -> Amount {
        self.fee
    }

    pub fn nullifiers(&self) -> &[Hash32] {
        &self.nullifiers
    }

    pub fn output_commitments(&self) -> &[Hash32] {
        &self.output_commitments
    }

    pub fn proof(&self) -> &[u8] {
        &self.proof
    }

    /// Validate bounded structure before expensive proof verification.
    pub fn validate_structure(&self) -> Result<(), TransactionError> {
        if self.version != TRANSACTION_VERSION {
            return Err(TransactionError::UnsupportedVersion);
        }
        if self.nullifiers.is_empty() {
            return Err(TransactionError::NoInputs);
        }
        if self.output_commitments.is_empty() {
            return Err(TransactionError::NoOutputs);
        }
        if self.nullifiers.len() > MAX_NULLIFIERS {
            return Err(TransactionError::TooManyNullifiers);
        }
        if self.output_commitments.len() > MAX_OUTPUT_COMMITMENTS {
            return Err(TransactionError::TooManyOutputs);
        }
        if self.proof.is_empty() {
            return Err(TransactionError::EmptyProof);
        }
        if self.proof.len() > MAX_PROOF_BYTES {
            return Err(TransactionError::ProofTooLarge);
        }

        let mut seen_nullifiers = HashSet::with_capacity(self.nullifiers.len());
        if self
            .nullifiers
            .iter()
            .any(|item| !seen_nullifiers.insert(*item))
        {
            return Err(TransactionError::DuplicateNullifier);
        }

        let mut seen_outputs = HashSet::with_capacity(self.output_commitments.len());
        if self
            .output_commitments
            .iter()
            .any(|item| !seen_outputs.insert(*item))
        {
            return Err(TransactionError::DuplicateOutputCommitment);
        }

        Ok(())
    }

    /// Canonical v1 envelope encoding: all integers are little-endian. The
    /// proof field contains one canonical Ironwood V3 bundle encoded using
    /// the v6 bundle component grammar; it is not an opaque application blob.
    pub fn encode(&self) -> Result<Vec<u8>, TransactionError> {
        self.validate_structure()?;

        let mut out = Vec::with_capacity(
            50 + (self.nullifiers.len() + self.output_commitments.len()) * 32
                + self.proof.len(),
        );
        out.extend_from_slice(&self.version.to_le_bytes());
        out.extend_from_slice(self.network_id.as_bytes());
        out.extend_from_slice(&self.expiry_height.get().to_le_bytes());
        out.extend_from_slice(&self.fee.units().to_le_bytes());
        out.extend_from_slice(&(self.nullifiers.len() as u16).to_le_bytes());
        out.extend_from_slice(&(self.output_commitments.len() as u16).to_le_bytes());
        out.extend_from_slice(&(self.proof.len() as u32).to_le_bytes());

        for nullifier in &self.nullifiers {
            out.extend_from_slice(nullifier.as_bytes());
        }
        for commitment in &self.output_commitments {
            out.extend_from_slice(commitment.as_bytes());
        }
        out.extend_from_slice(&self.proof);

        Ok(out)
    }

    /// Decode one canonical envelope. Trailing and oversized data fail closed.
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        if bytes.len() > MAX_ENCODED_TRANSACTION_BYTES {
            return Err(DecodeError::TooLarge);
        }

        let mut cursor = Cursor { bytes, pos: 0 };

        let version = cursor.u16()?;
        if version != TRANSACTION_VERSION {
            return Err(DecodeError::UnsupportedVersion);
        }

        let network_id = NetworkId::new(cursor.array::<16>()?);
        let expiry_height = BlockHeight::new(cursor.u64()?);
        let fee = Amount::from_units(cursor.u128()?);
        let nullifier_count = cursor.u16()? as usize;
        let output_count = cursor.u16()? as usize;
        let proof_len = cursor.u32()? as usize;

        if nullifier_count == 0 || nullifier_count > MAX_NULLIFIERS {
            return Err(DecodeError::InvalidNullifierCount);
        }
        if output_count == 0 || output_count > MAX_OUTPUT_COMMITMENTS {
            return Err(DecodeError::InvalidOutputCount);
        }
        if proof_len == 0 || proof_len > MAX_PROOF_BYTES {
            return Err(DecodeError::InvalidProofLength);
        }

        let mut nullifiers = Vec::with_capacity(nullifier_count);
        for _ in 0..nullifier_count {
            nullifiers.push(Hash32::new(cursor.array::<32>()?));
        }

        let mut output_commitments = Vec::with_capacity(output_count);
        for _ in 0..output_count {
            output_commitments.push(Hash32::new(cursor.array::<32>()?));
        }

        let proof = cursor.take(proof_len)?.to_vec();
        if cursor.pos != bytes.len() {
            return Err(DecodeError::TrailingBytes);
        }

        let transaction = Self {
            version,
            network_id,
            expiry_height,
            fee,
            nullifiers,
            output_commitments,
            proof,
        };
        transaction
            .validate_structure()
            .map_err(DecodeError::InvalidTransaction)?;

        Ok(transaction)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TransactionError {
    UnsupportedVersion,
    NoInputs,
    NoOutputs,
    TooManyNullifiers,
    TooManyOutputs,
    EmptyProof,
    ProofTooLarge,
    DuplicateNullifier,
    DuplicateOutputCommitment,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DecodeError {
    TooLarge,
    Truncated,
    UnsupportedVersion,
    InvalidNullifierCount,
    InvalidOutputCount,
    InvalidProofLength,
    TrailingBytes,
    InvalidTransaction(TransactionError),
}

struct Cursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, length: usize) -> Result<&'a [u8], DecodeError> {
        let end = self
            .pos
            .checked_add(length)
            .ok_or(DecodeError::Truncated)?;
        let part = self
            .bytes
            .get(self.pos..end)
            .ok_or(DecodeError::Truncated)?;
        self.pos = end;
        Ok(part)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], DecodeError> {
        self.take(N)?.try_into().map_err(|_| DecodeError::Truncated)
    }

    fn u16(&mut self) -> Result<u16, DecodeError> {
        Ok(u16::from_le_bytes(self.array()?))
    }

    fn u32(&mut self) -> Result<u32, DecodeError> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    fn u64(&mut self) -> Result<u64, DecodeError> {
        Ok(u64::from_le_bytes(self.array()?))
    }

    fn u128(&mut self) -> Result<u128, DecodeError> {
        Ok(u128::from_le_bytes(self.array()?))
    }
}

/// Maximum number of shielded reward outputs in one coinbase transaction.
pub const MAX_COINBASE_OUTPUTS: usize = 64;

/// Maximum encoded size of a coinbase proof.
pub const MAX_COINBASE_PROOF_BYTES: usize = MAX_PROOF_BYTES;

/// Canonical reward transaction. It intentionally exposes no amount or
/// recipient address: the proof must establish that its shielded outputs
/// represent exactly the public expected claim (subsidy plus block fees).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CoinbaseTransaction {
    version: u16,
    network_id: NetworkId,
    height: BlockHeight,
    output_commitments: Vec<Hash32>,
    proof: Vec<u8>,
}

impl CoinbaseTransaction {
    pub fn new(
        network_id: NetworkId,
        height: BlockHeight,
        output_commitments: Vec<Hash32>,
        proof: Vec<u8>,
    ) -> Result<Self, CoinbaseError> {
        let transaction = Self {
            version: 1,
            network_id,
            height,
            output_commitments,
            proof,
        };
        transaction.validate_structure()?;
        Ok(transaction)
    }

    pub const fn network_id(&self) -> NetworkId { self.network_id }
    pub const fn height(&self) -> BlockHeight { self.height }
    pub fn output_commitments(&self) -> &[Hash32] { &self.output_commitments }
    pub fn proof(&self) -> &[u8] { &self.proof }

    pub fn validate_structure(&self) -> Result<(), CoinbaseError> {
        if self.version != 1 { return Err(CoinbaseError::UnsupportedVersion); }
        if self.output_commitments.is_empty() { return Err(CoinbaseError::NoOutputs); }
        if self.output_commitments.len() > MAX_COINBASE_OUTPUTS {
            return Err(CoinbaseError::TooManyOutputs);
        }
        if self.proof.is_empty() { return Err(CoinbaseError::EmptyProof); }
        if self.proof.len() > MAX_COINBASE_PROOF_BYTES {
            return Err(CoinbaseError::ProofTooLarge);
        }
        let mut seen = HashSet::with_capacity(self.output_commitments.len());
        if self.output_commitments.iter().any(|item| !seen.insert(*item)) {
            return Err(CoinbaseError::DuplicateOutputCommitment);
        }
        Ok(())
    }

    /// Canonical v1 encoding. The claimed amount is deliberately not serialized.
    pub fn encode(&self) -> Result<Vec<u8>, CoinbaseError> {
        self.validate_structure()?;
        let mut out = Vec::with_capacity(32 + self.output_commitments.len() * 32 + self.proof.len());
        out.extend_from_slice(&self.version.to_le_bytes());
        out.extend_from_slice(self.network_id.as_bytes());
        out.extend_from_slice(&self.height.get().to_le_bytes());
        out.extend_from_slice(&(self.output_commitments.len() as u16).to_le_bytes());
        out.extend_from_slice(&(self.proof.len() as u32).to_le_bytes());
        for commitment in &self.output_commitments {
            out.extend_from_slice(commitment.as_bytes());
        }
        out.extend_from_slice(&self.proof);
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, CoinbaseDecodeError> {
        let maximum = 32 + MAX_COINBASE_OUTPUTS * 32 + MAX_COINBASE_PROOF_BYTES;
        if bytes.len() > maximum { return Err(CoinbaseDecodeError::TooLarge); }
        let mut cursor = Cursor { bytes, pos: 0 };
        let version = cursor.u16().map_err(|_| CoinbaseDecodeError::Truncated)?;
        if version != 1 { return Err(CoinbaseDecodeError::UnsupportedVersion); }
        let network_id = NetworkId::new(cursor.array::<16>().map_err(|_| CoinbaseDecodeError::Truncated)?);
        let height = BlockHeight::new(cursor.u64().map_err(|_| CoinbaseDecodeError::Truncated)?);
        let count = cursor.u16().map_err(|_| CoinbaseDecodeError::Truncated)? as usize;
        let proof_len = cursor.u32().map_err(|_| CoinbaseDecodeError::Truncated)? as usize;
        if count == 0 || count > MAX_COINBASE_OUTPUTS {
            return Err(CoinbaseDecodeError::InvalidOutputCount);
        }
        if proof_len == 0 || proof_len > MAX_COINBASE_PROOF_BYTES {
            return Err(CoinbaseDecodeError::InvalidProofLength);
        }
        let mut outputs = Vec::with_capacity(count);
        for _ in 0..count {
            outputs.push(Hash32::new(
                cursor.array::<32>().map_err(|_| CoinbaseDecodeError::Truncated)?
            ));
        }
        let proof = cursor.take(proof_len)
            .map_err(|_| CoinbaseDecodeError::Truncated)?.to_vec();
        if cursor.pos != bytes.len() { return Err(CoinbaseDecodeError::TrailingBytes); }
        let transaction = Self {
            version, network_id, height, output_commitments: outputs, proof,
        };
        transaction.validate_structure().map_err(CoinbaseDecodeError::InvalidTransaction)?;
        Ok(transaction)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CoinbaseError {
    UnsupportedVersion,
    NoOutputs,
    TooManyOutputs,
    EmptyProof,
    ProofTooLarge,
    DuplicateOutputCommitment,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CoinbaseDecodeError {
    TooLarge,
    Truncated,
    UnsupportedVersion,
    InvalidOutputCount,
    InvalidProofLength,
    TrailingBytes,
    InvalidTransaction(CoinbaseError),
}

/// Consensus integration boundary for a reviewed shielded reward proof.
/// Implementations must prove that the hidden output value equals the supplied
/// expected claim; a permissive implementation is test-only.
pub trait CoinbaseProofVerifier {
    fn verify_coinbase(&self, transaction: &CoinbaseTransaction, expected_claim: Amount) -> bool;
}

/// Integration boundary for a reviewed HOREN proof verifier. A permissive
/// verifier is suitable only for unit tests, never for a node.
pub trait ProofVerifier {
    fn verify(&self, transaction: &ShieldedTransaction, expected_anchor: Hash32) -> bool;
}

/// Minimal in-memory state for replay and double-spend checks.
/// Persistent storage and authenticated state roots are not implemented.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChainState {
    spent_nullifiers: HashSet<Hash32>,
    output_commitments: HashSet<Hash32>,
    note_commitments: Vec<Hash32>,
    orchard_frontier: Vec<u8>,
    orchard_root: Hash32,
    orchard_tree_size: u64,
    /// Cumulative newly issued units on this exact candidate branch.
    /// Fees are excluded because they are transfers, not new issuance.
    total_issued: Amount,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StateDecodeError {
    InvalidKey,
    InvalidValue,
    DuplicateEntry,
    InvalidOrchardFrontier,
}

impl Default for ChainState {
    fn default() -> Self {
        let orchard_frontier = horen_shielded::empty_orchard_frontier();
        let orchard_root = horen_shielded::orchard_tree_root(&orchard_frontier)
            .expect("the canonical empty Orchard frontier is valid");
        Self {
            spent_nullifiers: HashSet::new(),
            output_commitments: HashSet::new(),
            note_commitments: Vec::new(),
            orchard_frontier,
            orchard_root,
            orchard_tree_size: 0,
            total_issued: Amount::from_units(0),
        }
    }
}

impl ChainState {
    pub const fn orchard_anchor(&self) -> Hash32 { self.orchard_root }

    pub const fn orchard_tree_size(&self) -> u64 { self.orchard_tree_size }

    pub fn note_commitments(&self) -> &[Hash32] {
        &self.note_commitments
    }

    /// Read-only access to the branch-local spent-nullifier set for mempool admission.
    pub fn spent_nullifiers(&self) -> &HashSet<Hash32> {
        &self.spent_nullifiers
    }

    pub fn note_position(&self, commitment: &Hash32) -> Option<u64> {
        self.note_commitments.iter().position(|item| item == commitment).map(|index| index as u64)
    }

    /// Rebuild the modeled consensus state from the canonical storage schema.
    /// Unknown keys and malformed values fail closed; absent issuance metadata
    /// is interpreted as zero for an empty genesis state.
    pub fn from_storage_entries<I>(entries: I) -> Result<Self, StateDecodeError>
    where
        I: IntoIterator<Item = (Vec<u8>, Vec<u8>)>,
    {
        let mut state = Self::default();
        let mut seen_nullifiers = HashSet::new();
        let mut seen_outputs = HashSet::new();
        let mut issuance_seen = false;
        let mut orchard_frontier_seen = false;
        let mut note_commitments = BTreeMap::<u64, Hash32>::new();

        for (key, value) in entries {
            match key.as_slice() {
                [0x01, rest @ ..] if rest.len() == 32 => {
                    if value.as_slice() != &[1] {
                        return Err(StateDecodeError::InvalidValue);
                    }
                    let bytes: [u8; 32] = rest.try_into().map_err(|_| StateDecodeError::InvalidKey)?;
                    if !seen_nullifiers.insert(Hash32::new(bytes)) {
                        return Err(StateDecodeError::DuplicateEntry);
                    }
                }
                [0x02, rest @ ..] if rest.len() == 32 => {
                    if value.as_slice() != &[1] {
                        return Err(StateDecodeError::InvalidValue);
                    }
                    let bytes: [u8; 32] = rest.try_into().map_err(|_| StateDecodeError::InvalidKey)?;
                    if !seen_outputs.insert(Hash32::new(bytes)) {
                        return Err(StateDecodeError::DuplicateEntry);
                    }
                }
                [0x04] => {
                    if issuance_seen || value.len() != 16 {
                        return Err(StateDecodeError::InvalidValue);
                    }
                    let bytes: [u8; 16] = value.as_slice().try_into()
                        .map_err(|_| StateDecodeError::InvalidValue)?;
                    state.total_issued = Amount::from_units(u128::from_le_bytes(bytes));
                    issuance_seen = true;
                }
                [0x03, rest @ ..] if rest.len() == 8 => {
                    if value.len() != 32 {
                        return Err(StateDecodeError::InvalidValue);
                    }
                    let index = u64::from_le_bytes(rest.try_into()
                        .map_err(|_| StateDecodeError::InvalidKey)?);
                    let bytes: [u8; 32] = value.as_slice().try_into()
                        .map_err(|_| StateDecodeError::InvalidValue)?;
                    if note_commitments.insert(index, Hash32::new(bytes)).is_some() {
                        return Err(StateDecodeError::DuplicateEntry);
                    }
                }
                [0x05] => {
                    if orchard_frontier_seen {
                        return Err(StateDecodeError::DuplicateEntry);
                    }
                    state.orchard_root = horen_shielded::orchard_tree_root(&value)
                        .map_err(|_| StateDecodeError::InvalidOrchardFrontier)?;
                    state.orchard_tree_size = horen_shielded::orchard_tree_size(&value)
                        .map_err(|_| StateDecodeError::InvalidOrchardFrontier)?;
                    state.orchard_frontier = value;
                    orchard_frontier_seen = true;
                }
                _ => return Err(StateDecodeError::InvalidKey),
            }
        }

        let mut ordered_notes = Vec::with_capacity(note_commitments.len());
        for (expected_index, (index, commitment)) in note_commitments.into_iter().enumerate() {
            if index != expected_index as u64 || !seen_outputs.contains(&commitment) {
                return Err(StateDecodeError::InvalidOrchardFrontier);
            }
            ordered_notes.push(commitment);
        }
        if ordered_notes.len() != seen_outputs.len() {
            return Err(StateDecodeError::InvalidOrchardFrontier);
        }
        if !orchard_frontier_seen && !ordered_notes.is_empty() {
            return Err(StateDecodeError::InvalidOrchardFrontier);
        }
        let rebuilt_frontier = horen_shielded::append_orchard_commitments(
            &horen_shielded::empty_orchard_frontier(),
            &ordered_notes,
        ).map_err(|_| StateDecodeError::InvalidOrchardFrontier)?;
        if orchard_frontier_seen && rebuilt_frontier != state.orchard_frontier {
            return Err(StateDecodeError::InvalidOrchardFrontier);
        }
        state.orchard_frontier = rebuilt_frontier;
        state.orchard_root = horen_shielded::orchard_tree_root(&state.orchard_frontier)
            .map_err(|_| StateDecodeError::InvalidOrchardFrontier)?;
        state.orchard_tree_size = ordered_notes.len() as u64;
        state.note_commitments = ordered_notes;
        state.spent_nullifiers = seen_nullifiers;
        state.output_commitments = seen_outputs;
        Ok(state)
    }

    /// Total coins created on this branch, including the one-time genesis
    /// founder allocation. Transaction fees are deliberately excluded.
    pub const fn total_issued(&self) -> Amount {
        self.total_issued
    }

    /// Record newly created coins only after the corresponding coinbase or
    /// genesis commitment has been cryptographically validated by the caller.
    /// The cap check and state update are atomic and branch-local.
    pub fn apply_issuance(
        &mut self,
        amount: Amount,
        maximum_supply: Amount,
    ) -> Result<(), IssuanceError> {
        let updated = self.total_issued
            .checked_add(amount)
            .ok_or(IssuanceError::AmountOverflow)?;
        if updated > maximum_supply {
            return Err(IssuanceError::SupplyCapExceeded);
        }
        self.total_issued = updated;
        Ok(())
    }

    /// Deterministic Merkle commitment to the modeled consensus state.
    ///
    /// The nullifier and output sets are independently sorted and committed
    /// with domain-separated Merkle trees. Every tree root commits its item
    /// count, including the empty tree, so duplicate-last padding cannot make
    /// different set cardinalities share a root.
    pub fn state_commitment(&self) -> Hash32 {
        let mut nullifiers: Vec<[u8; 32]> = self
            .spent_nullifiers
            .iter()
            .map(|item| *item.as_bytes())
            .collect();
        let mut outputs: Vec<[u8; 32]> = self
            .output_commitments
            .iter()
            .map(|item| *item.as_bytes())
            .collect();
        nullifiers.sort_unstable();
        outputs.sort_unstable();

        let nullifier_root = merkle_set_root(
            &nullifiers,
            b"HOREN_NULLIFIER_LEAF_V1",
            b"HOREN_NULLIFIER_NODE_V1",
            b"HOREN_NULLIFIER_EMPTY_V1",
            b"HOREN_NULLIFIER_ROOT_V1",
        );
        let output_root = merkle_set_root(
            &outputs,
            b"HOREN_OUTPUT_LEAF_V1",
            b"HOREN_OUTPUT_NODE_V1",
            b"HOREN_OUTPUT_EMPTY_V1",
            b"HOREN_OUTPUT_ROOT_V1",
        );

        let mut hasher = blake3::Hasher::new();
        hasher.update(b"HOREN_STATE_ROOT_V5");
        hasher.update(&nullifier_root);
        hasher.update(&output_root);
        hasher.update(self.orchard_root.as_bytes());
        hasher.update(&self.orchard_tree_size.to_le_bytes());
        hasher.update(&self.total_issued.units().to_le_bytes());
        Hash32::new(*hasher.finalize().as_bytes())
    }

    /// Export the modeled state using reserved, deterministic storage keys.
    /// Prefixes: 0x01 = spent nullifier, 0x02 = output commitment,
    /// 0x03 = ordered Orchard leaf, 0x04 = branch cumulative issuance,
    /// 0x05 = canonical Orchard frontier. Transaction fees are block-local
    /// accounting and are never accumulated in consensus state.
    /// This is an internal prototype schema.
    pub fn storage_entries(&self) -> Vec<(Vec<u8>, Vec<u8>)> {
        let mut entries = Vec::with_capacity(
            self.spent_nullifiers.len() + self.output_commitments.len() + self.note_commitments.len() + 3,
        );
        for item in &self.spent_nullifiers {
            let mut key = Vec::with_capacity(33);
            key.push(0x01);
            key.extend_from_slice(item.as_bytes());
            entries.push((key, vec![1]));
        }
        for item in &self.output_commitments {
            let mut key = Vec::with_capacity(33);
            key.push(0x02);
            key.extend_from_slice(item.as_bytes());
            entries.push((key, vec![1]));
        }
        for (index, commitment) in self.note_commitments.iter().enumerate() {
            let mut key = Vec::with_capacity(9);
            key.push(0x03);
            key.extend_from_slice(&(index as u64).to_le_bytes());
            entries.push((key, commitment.as_bytes().to_vec()));
        }
        entries.push((vec![0x04], self.total_issued.units().to_le_bytes().to_vec()));
        entries.push((vec![0x05], self.orchard_frontier.clone()));
        entries.sort_unstable_by(|left, right| left.0.cmp(&right.0));
        entries
    }

    pub fn contains_nullifier(&self, nullifier: &Hash32) -> bool {
        self.spent_nullifiers.contains(nullifier)
    }

    pub fn contains_output_commitment(&self, commitment: &Hash32) -> bool {
        self.output_commitments.contains(commitment)
    }

    /// Add validated shielded coinbase outputs after their reward proof has
    /// been checked. This method only records commitments; it does not prove
    /// value conservation or authorize issuance by itself.
    pub fn apply_coinbase_outputs(
        &mut self,
        output_commitments: &[Hash32],
    ) -> Result<(), ApplyError> {
        if output_commitments.is_empty() {
            return Err(ApplyError::NoCoinbaseOutputs);
        }
        let mut seen = HashSet::with_capacity(output_commitments.len());
        if output_commitments.iter().any(|item| {
            self.output_commitments.contains(item) || !seen.insert(*item)
        }) {
            return Err(ApplyError::DuplicateOutput);
        }
        let frontier = horen_shielded::append_orchard_commitments(
            &self.orchard_frontier, output_commitments,
        ).map_err(|_| ApplyError::InvalidProof)?;
        let root = horen_shielded::orchard_tree_root(&frontier)
            .map_err(|_| ApplyError::InvalidProof)?;
        let size = horen_shielded::orchard_tree_size(&frontier)
            .map_err(|_| ApplyError::InvalidProof)?;
        self.output_commitments.extend(output_commitments.iter().copied());
        self.note_commitments.extend(output_commitments.iter().copied());
        self.orchard_frontier = frontier;
        self.orchard_root = root;
        self.orchard_tree_size = size;
        Ok(())
    }

    /// Apply after all structural, contextual, proof and accounting checks.
    /// Failure never partially mutates this state.
    pub fn apply_transaction<V: ProofVerifier>(
        &mut self,
        transaction: &ShieldedTransaction,
        expected_network: NetworkId,
        current_height: BlockHeight,
        expected_anchor: Hash32,
        verifier: &V,
    ) -> Result<(), ApplyError> {
        transaction
            .validate_structure()
            .map_err(ApplyError::Malformed)?;

        if transaction.network_id != expected_network {
            return Err(ApplyError::WrongNetwork);
        }
        if transaction.expiry_height < current_height {
            return Err(ApplyError::Expired);
        }
        if transaction
            .nullifiers
            .iter()
            .any(|item| self.spent_nullifiers.contains(item))
        {
            return Err(ApplyError::AlreadySpent);
        }
        if transaction
            .output_commitments
            .iter()
            .any(|item| self.output_commitments.contains(item))
        {
            return Err(ApplyError::DuplicateOutput);
        }

        if !verifier.verify(transaction, expected_anchor) {
            return Err(ApplyError::InvalidProof);
        }

        let frontier = horen_shielded::append_orchard_commitments(
            &self.orchard_frontier, &transaction.output_commitments,
        ).map_err(|_| ApplyError::InvalidProof)?;
        let root = horen_shielded::orchard_tree_root(&frontier)
            .map_err(|_| ApplyError::InvalidProof)?;
        let size = horen_shielded::orchard_tree_size(&frontier)
            .map_err(|_| ApplyError::InvalidProof)?;

        self.spent_nullifiers
            .extend(transaction.nullifiers.iter().copied());
        self.output_commitments
            .extend(transaction.output_commitments.iter().copied());
        self.note_commitments.extend(transaction.output_commitments.iter().copied());
        self.orchard_frontier = frontier;
        self.orchard_root = root;
        self.orchard_tree_size = size;

        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IssuanceError {
    AmountOverflow,
    SupplyCapExceeded,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ApplyError {
    Malformed(TransactionError),
    WrongNetwork,
    Expired,
    AlreadySpent,
    DuplicateOutput,
    FeeOverflow,
    InvalidProof,
    NoCoinbaseOutputs,
}


/// Build a deterministic, count-committing Merkle root for a sorted set of
/// fixed-width values. Sorting is the caller's responsibility.
fn merkle_set_root(
    items: &[[u8; 32]],
    leaf_domain: &[u8],
    node_domain: &[u8],
    empty_domain: &[u8],
    root_domain: &[u8],
) -> [u8; 32] {
    let mut level = Vec::with_capacity(items.len());
    for item in items {
        let mut leaf = blake3::Hasher::new();
        leaf.update(leaf_domain);
        leaf.update(item);
        level.push(*leaf.finalize().as_bytes());
    }

    let tree_root = if level.is_empty() {
        let mut empty = blake3::Hasher::new();
        empty.update(empty_domain);
        *empty.finalize().as_bytes()
    } else {
        while level.len() > 1 {
            let mut next = Vec::with_capacity(level.len().div_ceil(2));
            for pair in level.chunks(2) {
                let right = pair.get(1).unwrap_or(&pair[0]);
                let mut node = blake3::Hasher::new();
                node.update(node_domain);
                node.update(&pair[0]);
                node.update(right);
                next.push(*node.finalize().as_bytes());
            }
            level = next;
        }
        level[0]
    };

    let mut root = blake3::Hasher::new();
    root.update(root_domain);
    root.update(&(items.len() as u64).to_le_bytes());
    root.update(&tree_root);
    *root.finalize().as_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orchard_note_tree_anchor_is_persisted_and_branch_local() {
        let mut state = ChainState::default();
        let empty_anchor = state.orchard_anchor();
        assert_eq!(state.orchard_tree_size(), 0);
        state.apply_coinbase_outputs(&[Hash32::new([0x21; 32])]).unwrap();
        assert_ne!(state.orchard_anchor(), empty_anchor);
        assert_eq!(state.orchard_tree_size(), 1);

        let recovered = ChainState::from_storage_entries(state.storage_entries()).unwrap();
        assert_eq!(recovered.orchard_anchor(), state.orchard_anchor());
        assert_eq!(recovered.orchard_tree_size(), 1);
        assert_eq!(recovered.state_commitment(), state.state_commitment());
    }

    #[test]
    fn malformed_persisted_orchard_frontier_is_rejected() {
        let mut state = ChainState::default();
        state.apply_coinbase_outputs(&[Hash32::new([0x22; 32])]).unwrap();
        let mut entries = state.storage_entries();
        let frontier = entries.iter_mut().find(|(key, _)| key == &vec![0x05]).unwrap();
        frontier.1.push(0);
        assert_eq!(
            ChainState::from_storage_entries(entries),
            Err(StateDecodeError::InvalidOrchardFrontier),
        );
    }

    struct AcceptProofs;

    impl ProofVerifier for AcceptProofs {
        fn verify(&self, _: &ShieldedTransaction, _: Hash32) -> bool {
            true
        }
    }

    struct RejectProofs;

    impl ProofVerifier for RejectProofs {
        fn verify(&self, _: &ShieldedTransaction, _: Hash32) -> bool {
            false
        }
    }

    fn test_transaction(network: NetworkId, nullifier: u8, output: u8) -> ShieldedTransaction {
        ShieldedTransaction::new(
            network,
            BlockHeight::new(100),
            Amount::from_units(3),
            vec![Hash32::new([nullifier; 32])],
            vec![Hash32::new([output; 32])],
            vec![1, 2, 3],
        )
        .expect("test transaction is structurally valid")
    }

    #[test]
    fn canonical_encoding_round_trips() {
        let network = NetworkId::new([8; 16]);
        let original = test_transaction(network, 1, 2);
        let encoded = original.encode().expect("encoding succeeds");

        assert_eq!(ShieldedTransaction::decode(&encoded), Ok(original));
    }

    #[test]
    fn decoder_rejects_trailing_and_truncated_data() {
        let encoded = test_transaction(NetworkId::new([8; 16]), 1, 2)
            .encode()
            .unwrap();

        let mut trailing = encoded.clone();
        trailing.push(0);

        assert_eq!(
            ShieldedTransaction::decode(&trailing),
            Err(DecodeError::TrailingBytes)
        );
        assert_eq!(
            ShieldedTransaction::decode(&encoded[..encoded.len() - 1]),
            Err(DecodeError::Truncated)
        );
    }


    #[test]
    fn decoder_enforces_count_proof_and_total_size_bounds() {
        let mut invalid_count = test_transaction(NetworkId::new([8; 16]), 1, 2)
            .encode()
            .unwrap();
        invalid_count[42..44].copy_from_slice(&u16::MAX.to_le_bytes());
        assert_eq!(
            ShieldedTransaction::decode(&invalid_count),
            Err(DecodeError::InvalidNullifierCount)
        );

        let mut invalid_proof_length = test_transaction(NetworkId::new([8; 16]), 1, 2)
            .encode()
            .unwrap();
        invalid_proof_length[46..50]
            .copy_from_slice(&((MAX_PROOF_BYTES as u32) + 1).to_le_bytes());
        assert_eq!(
            ShieldedTransaction::decode(&invalid_proof_length),
            Err(DecodeError::InvalidProofLength)
        );

        let oversized = vec![0; MAX_ENCODED_TRANSACTION_BYTES + 1];
        assert_eq!(
            ShieldedTransaction::decode(&oversized),
            Err(DecodeError::TooLarge)
        );
    }

    #[test]
    fn maximum_bounded_transaction_round_trips() {
        let network = NetworkId::new([8; 16]);
        let nullifiers = (0..MAX_NULLIFIERS)
            .map(|value| Hash32::new([value as u8; 32]))
            .collect();
        let output_commitments = (0..MAX_OUTPUT_COMMITMENTS)
            .map(|value| Hash32::new([(value as u8) + 128; 32]))
            .collect();
        let transaction = ShieldedTransaction::new(
            network,
            BlockHeight::new(100),
            Amount::from_units(0),
            nullifiers,
            output_commitments,
            vec![0; MAX_PROOF_BYTES],
        )
        .unwrap();

        let encoded = transaction.encode().unwrap();
        assert_eq!(encoded.len(), MAX_ENCODED_TRANSACTION_BYTES);
        assert_eq!(ShieldedTransaction::decode(&encoded), Ok(transaction));
    }

    #[test]
    fn storage_state_round_trips_and_rejects_unknown_schema() {
        let network = NetworkId::new([8; 16]);
        let mut state = ChainState::default();
        state.apply_transaction(
            &test_transaction(network, 4, 5),
            network,
            BlockHeight::new(10),
            ChainState::default().orchard_anchor(),
            &AcceptProofs,
        ).unwrap();
        let rebuilt = ChainState::from_storage_entries(state.storage_entries()).unwrap();
        assert_eq!(rebuilt, state);
        assert_eq!(
            ChainState::from_storage_entries(vec![(vec![0xff], vec![1])]),
            Err(StateDecodeError::InvalidKey)
        );
        assert_eq!(
            ChainState::from_storage_entries(vec![(
                vec![0x01].into_iter().chain([7; 32]).collect(),
                vec![2],
            )]),
            Err(StateDecodeError::InvalidValue)
        );
        assert_eq!(
            ChainState::from_storage_entries(vec![(vec![0x01], vec![1])]),
            Err(StateDecodeError::InvalidKey)
        );
    }

    #[test]
    fn coinbase_transaction_hides_claim_and_round_trips_canonically() {
        let network = NetworkId::new([6; 16]);
        let coinbase = CoinbaseTransaction::new(
            network,
            BlockHeight::new(42),
            vec![Hash32::new([3; 32]), Hash32::new([4; 32])],
            vec![9, 8, 7],
        ).unwrap();
        let encoded = coinbase.encode().unwrap();
        assert_eq!(CoinbaseTransaction::decode(&encoded), Ok(coinbase.clone()));
        assert_eq!(encoded.len(), 32 + 2 * 32 + 3);
        let mut trailing = encoded;
        trailing.push(0);
        assert_eq!(CoinbaseTransaction::decode(&trailing), Err(CoinbaseDecodeError::TrailingBytes));
    }

    #[test]
    fn coinbase_outputs_are_unique_against_prior_state() {
        let mut state = ChainState::default();
        let output = Hash32::new([5; 32]);
        assert_eq!(state.apply_coinbase_outputs(&[]), Err(ApplyError::NoCoinbaseOutputs));
        state.apply_coinbase_outputs(&[output]).unwrap();
        assert_eq!(
            state.apply_coinbase_outputs(&[output]),
            Err(ApplyError::DuplicateOutput)
        );
        assert!(state.contains_output_commitment(&output));
    }

    #[test]
    fn merkle_state_root_commits_output_set_and_is_order_independent() {
        let empty = ChainState::default();
        let mut one = ChainState::default();
        one.apply_coinbase_outputs(&[Hash32::new([1; 32])]).unwrap();
        let mut two = ChainState::default();
        two.apply_coinbase_outputs(&[Hash32::new([1; 32]), Hash32::new([2; 32])]).unwrap();
        let mut reversed = ChainState::default();
        reversed.apply_coinbase_outputs(&[Hash32::new([2; 32]), Hash32::new([1; 32])]).unwrap();

        assert_ne!(empty.state_commitment(), one.state_commitment());
        assert_ne!(one.state_commitment(), two.state_commitment());
        assert_eq!(two.state_commitment(), reversed.state_commitment());
    }

    #[test]
    fn branch_issuance_is_persisted_committed_and_hard_capped() {
        let cap = Amount::from_units(1_000);
        let mut state = ChainState::default();

        state.apply_issuance(Amount::from_units(250), cap).unwrap();
        assert_eq!(state.total_issued(), Amount::from_units(250));

        let encoded = state.storage_entries();
        let restored = ChainState::from_storage_entries(encoded).unwrap();
        assert_eq!(restored.total_issued(), Amount::from_units(250));
        assert_eq!(restored.state_commitment(), state.state_commitment());

        assert_eq!(
            state.apply_issuance(Amount::from_units(751), cap),
            Err(IssuanceError::SupplyCapExceeded)
        );
        assert_eq!(state.total_issued(), Amount::from_units(250));

        assert_eq!(
            state.apply_issuance(Amount::from_units(u128::MAX), cap),
            Err(IssuanceError::AmountOverflow)
        );
        assert_eq!(state.total_issued(), Amount::from_units(250));
    }

    #[test]
    fn empty_state_without_issuance_metadata_defaults_to_zero() {
        let restored = ChainState::from_storage_entries(Vec::<(Vec<u8>, Vec<u8>)>::new()).unwrap();
        assert_eq!(restored.total_issued(), Amount::from_units(0));
    }

    #[test]
    fn state_prevents_replay_without_partial_mutation() {
        let network = NetworkId::new([8; 16]);
        let mut state = ChainState::default();
        let first = test_transaction(network, 1, 2);

        state
            .apply_transaction(&first, network, BlockHeight::new(10), ChainState::default().orchard_anchor(), &AcceptProofs)
            .unwrap();

        assert!(state.contains_nullifier(&Hash32::new([1; 32])));

        let replay = test_transaction(network, 1, 3);
        assert_eq!(
            state.apply_transaction(&replay, network, BlockHeight::new(10), ChainState::default().orchard_anchor(), &AcceptProofs),
            Err(ApplyError::AlreadySpent)
        );
        assert!(!state.contains_output_commitment(&Hash32::new([3; 32])));
    }

    #[test]
    fn wrong_network_expiry_and_invalid_proof_fail_closed() {
        let network = NetworkId::new([8; 16]);
        let other_network = NetworkId::new([9; 16]);
        let mut state = ChainState::default();

        assert_eq!(
            state.apply_transaction(
                &test_transaction(network, 1, 2),
                other_network,
                BlockHeight::new(10),
                ChainState::default().orchard_anchor(),
                &AcceptProofs
            ),
            Err(ApplyError::WrongNetwork)
        );
        assert_eq!(
            state.apply_transaction(
                &test_transaction(network, 1, 2),
                network,
                BlockHeight::new(101),
                ChainState::default().orchard_anchor(),
                &AcceptProofs
            ),
            Err(ApplyError::Expired)
        );
        assert_eq!(
            state.apply_transaction(
                &test_transaction(network, 1, 2),
                network,
                BlockHeight::new(10),
                ChainState::default().orchard_anchor(),
                &RejectProofs
            ),
            Err(ApplyError::InvalidProof)
        );

        assert!(state.spent_nullifiers.is_empty());
        assert!(state.output_commitments.is_empty());
    }

    #[test]
    fn transaction_application_does_not_accumulate_lifetime_fees() {
        let network = NetworkId::new([8; 16]);
        let mut state = ChainState::default();
        let first = ShieldedTransaction::new(
            network, BlockHeight::new(100), Amount::from_units(u128::MAX),
            vec![Hash32::new([1; 32])], vec![Hash32::new([2; 32])], vec![1],
        ).unwrap();
        let second = ShieldedTransaction::new(
            network, BlockHeight::new(100), Amount::from_units(u128::MAX),
            vec![Hash32::new([3; 32])], vec![Hash32::new([4; 32])], vec![1],
        ).unwrap();

        state.apply_transaction(&first, network, BlockHeight::new(10), ChainState::default().orchard_anchor(), &AcceptProofs).unwrap();
        state.apply_transaction(&second, network, BlockHeight::new(10), ChainState::default().orchard_anchor(), &AcceptProofs).unwrap();

        assert!(state.contains_nullifier(&Hash32::new([1; 32])));
        assert!(state.contains_nullifier(&Hash32::new([3; 32])));
        assert_eq!(state.total_issued(), Amount::from_units(0));
    }
}
