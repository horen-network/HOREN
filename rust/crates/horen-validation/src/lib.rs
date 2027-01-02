#![forbid(unsafe_code)]

//! Consensus validation pipeline for HOREN's experimental shielded-envelope
//! prototype. The pre-issuance path validates transaction-only fixture blocks;
//! the monetary path additionally requires a shielded coinbase proof, derives
//! subsidy from branch-local issuance, and commits reward outputs and supply
//! state. All proof-verifier traits remain integration boundaries, not
//! production cryptographic implementations.

use blake3::Hasher;
use horen_consensus::{
    next_pow_target, validate_header_hash, BlockHeader, ChainWork, DifficultyError,
    GenesisDescriptor, GenesisDescriptorError, GenesisDescriptorV2, GenesisDescriptorV2Error,
    HeaderContext, HeaderDecodeError, HeaderError,
    ProofOfWork, WorkSample, DIFFICULTY_WINDOW, FUTURE_TIME_LIMIT_SECONDS,
    MEDIAN_TIME_WINDOW, WorkError, HOREN_MONETARY_PARAMETERS,
};
use horen_consensus::{maximum_coinbase_claim, MonetaryError, MonetaryParameters};
use horen_primitives::{Amount, BlockHeight, Hash32};
use horen_shielded::{
    bundle_public_effects, canonical_bundle_effects, coinbase_sighash,
    decode_ironwood_bundle, empty_orchard_anchor, IronwoodVerifier,
};
use horen_protocol::{
    ApplyError, ChainState, CoinbaseDecodeError, CoinbaseError, CoinbaseProofVerifier,
    CoinbaseTransaction, DecodeError, IssuanceError, ProofVerifier, ShieldedTransaction,
    MAX_ENCODED_TRANSACTION_BYTES,
};
use horen_storage::{BlockRecord, ChainStore, StateChange, StorageError};
use horen_protocol::StateDecodeError;
use std::collections::BTreeMap;

pub const MAX_BLOCK_TRANSACTIONS: usize = 10_000;
pub const MAX_BLOCK_BODY_BYTES: usize = 4 * 1024 * 1024;

/// Production Orchard/Ironwood consensus verifier bound to one immutable
/// GenesisDescriptorV2. A verifier cannot be reused across HOREN networks.
pub struct IronwoodConsensusVerifier {
    verifier: IronwoodVerifier,
    genesis_descriptor_commitment: Hash32,
}

impl IronwoodConsensusVerifier {
    pub fn new(genesis: &GenesisDescriptorV2) -> Result<Self, GenesisDescriptorV2Error> {
        Ok(Self {
            verifier: IronwoodVerifier::new(),
            genesis_descriptor_commitment: genesis.descriptor_commitment()?,
        })
    }

    pub const fn genesis_descriptor_commitment(&self) -> Hash32 {
        self.genesis_descriptor_commitment
    }
}

impl ProofVerifier for IronwoodConsensusVerifier {
    fn verify(&self, transaction: &ShieldedTransaction, expected_anchor: Hash32) -> bool {
        let Ok(bundle) = decode_ironwood_bundle(transaction.proof()) else {
            return false;
        };
        if bundle.anchor().to_bytes() != *expected_anchor.as_bytes() {
            return false;
        }
        let (nullifiers, outputs) = bundle_public_effects(&bundle);
        if nullifiers.as_slice() != transaction.nullifiers() || outputs.as_slice() != transaction.output_commitments() {
            return false;
        }
        let Ok(fee) = i64::try_from(transaction.fee().units()) else {
            return false;
        };
        if *bundle.value_balance() != fee {
            return false;
        }
        let Ok(effects) = canonical_bundle_effects(&bundle) else {
            return false;
        };
        self.verifier.verify_bundle_for_context(
            &bundle,
            transaction.network_id(),
            self.genesis_descriptor_commitment,
            transaction.expiry_height(),
            &effects,
            rand::rng(),
        ).is_ok()
    }
}

impl CoinbaseProofVerifier for IronwoodConsensusVerifier {
    fn verify_coinbase(&self, transaction: &CoinbaseTransaction, expected_claim: Amount) -> bool {
        let Ok(bundle) = decode_ironwood_bundle(transaction.proof()) else {
            return false;
        };
        if bundle.anchor().to_bytes() != *empty_orchard_anchor().as_bytes() {
            return false;
        }
        let (_, outputs) = bundle_public_effects(&bundle);
        if outputs.as_slice() != transaction.output_commitments() {
            return false;
        }
        let Ok(effects) = canonical_bundle_effects(&bundle) else {
            return false;
        };
        let sighash = coinbase_sighash(
            transaction.network_id(),
            self.genesis_descriptor_commitment,
            transaction.height(),
            expected_claim,
            &effects,
        );
        self.verifier.verify_coinbase_bundle(
            &bundle,
            expected_claim,
            sighash,
            rand::rng(),
        ).is_ok()
    }
}

const BODY_VERSION: u16 = 2;
const MAX_COINBASE_OUTPUTS_BYTES: usize = horen_protocol::MAX_COINBASE_OUTPUTS * 32;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BlockBody {
    coinbase: Option<CoinbaseTransaction>,
    transactions: Vec<ShieldedTransaction>,
}

impl BlockBody {
    pub fn new(transactions: Vec<ShieldedTransaction>) -> Result<Self, BodyError> {
        if transactions.len() > MAX_BLOCK_TRANSACTIONS {
            return Err(BodyError::TooManyTransactions);
        }
        let body = Self { coinbase: None, transactions };
        body.encode()?;
        Ok(body)
    }

    pub fn transactions(&self) -> &[ShieldedTransaction] {
        &self.transactions
    }

    /// Construct a block body with its mandatory shielded reward transaction.
    /// The legacy constructor remains available for pre-issuance validation
    /// fixtures; consensus block validation must use the monetary path.
    pub fn new_with_coinbase(
        coinbase: CoinbaseTransaction,
        transactions: Vec<ShieldedTransaction>,
    ) -> Result<Self, BodyError> {
        if transactions.len() > MAX_BLOCK_TRANSACTIONS {
            return Err(BodyError::TooManyTransactions);
        }
        let body = Self { coinbase: Some(coinbase), transactions };
        body.encode()?;
        Ok(body)
    }

    pub fn coinbase(&self) -> Option<&CoinbaseTransaction> {
        self.coinbase.as_ref()
    }


    /// Canonical v2 body encoding: version, coinbase length and optional
    /// coinbase bytes, transaction count, then length-prefixed transactions.
    /// All integers are little-endian. A zero coinbase length means absent.
    pub fn encode(&self) -> Result<Vec<u8>, BodyError> {
        if self.transactions.len() > MAX_BLOCK_TRANSACTIONS {
            return Err(BodyError::TooManyTransactions);
        }
        let mut out = Vec::new();
        out.extend_from_slice(&BODY_VERSION.to_le_bytes());
        let coinbase_bytes = self.coinbase.as_ref()
            .map(CoinbaseTransaction::encode)
            .transpose()
            .map_err(BodyError::InvalidCoinbase)?;
        let coinbase_len = coinbase_bytes.as_ref().map_or(0usize, Vec::len);
        let coinbase_len = u32::try_from(coinbase_len).map_err(|_| BodyError::TooLarge)?;
        out.extend_from_slice(&coinbase_len.to_le_bytes());
        if let Some(bytes) = coinbase_bytes {
            out.extend_from_slice(&bytes);
        }
        out.extend_from_slice(&(self.transactions.len() as u32).to_le_bytes());
        for transaction in &self.transactions {
            let encoded = transaction.encode().map_err(BodyError::InvalidTransaction)?;
            let len = u32::try_from(encoded.len()).map_err(|_| BodyError::TooLarge)?;
            out.extend_from_slice(&len.to_le_bytes());
            out.extend_from_slice(&encoded);
            if out.len() > MAX_BLOCK_BODY_BYTES {
                return Err(BodyError::TooLarge);
            }
        }
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, BodyError> {
        if bytes.len() > MAX_BLOCK_BODY_BYTES {
            return Err(BodyError::TooLarge);
        }
        let mut cursor = BodyCursor { bytes, pos: 0 };
        let version = cursor.u16()?;
        if version != BODY_VERSION {
            return Err(BodyError::UnsupportedVersion);
        }
        let coinbase_len = cursor.u32()? as usize;
        if coinbase_len > 32 + MAX_COINBASE_OUTPUTS_BYTES + horen_protocol::MAX_COINBASE_PROOF_BYTES {
            return Err(BodyError::InvalidCoinbaseLength);
        }
        let coinbase = if coinbase_len == 0 {
            None
        } else {
            Some(CoinbaseTransaction::decode(cursor.take(coinbase_len)?)
                .map_err(BodyError::DecodeCoinbase)?)
        };
        let count = cursor.u32()? as usize;
        if count > MAX_BLOCK_TRANSACTIONS {
            return Err(BodyError::TooManyTransactions);
        }
        let mut transactions = Vec::with_capacity(count);
        for _ in 0..count {
            let len = cursor.u32()? as usize;
            if len == 0 || len > MAX_ENCODED_TRANSACTION_BYTES {
                return Err(BodyError::InvalidTransactionLength);
            }
            let encoded = cursor.take(len)?;
            transactions.push(
                ShieldedTransaction::decode(encoded).map_err(BodyError::DecodeTransaction)?,
            );
        }
        if cursor.pos != bytes.len() {
            return Err(BodyError::TrailingBytes);
        }
        Ok(Self { coinbase, transactions })
    }

    pub fn transaction_root(&self) -> Result<Hash32, BodyError> {
        let leaf_count = self.transactions.len()
            .checked_add(if self.coinbase.is_some() { 1 } else { 0 })
            .ok_or(BodyError::TooManyTransactions)?;
        let mut level: Vec<[u8; 32]> = Vec::with_capacity(leaf_count);

        if let Some(coinbase) = &self.coinbase {
            let bytes = coinbase.encode().map_err(BodyError::InvalidCoinbase)?;
            let mut hasher = Hasher::new();
            hasher.update(b"HOREN_COINBASE_LEAF_V1");
            hasher.update(&bytes);
            level.push(*hasher.finalize().as_bytes());
        }
        for tx in &self.transactions {
            let bytes = tx.encode().map_err(BodyError::InvalidTransaction)?;
            let mut hasher = Hasher::new();
            hasher.update(b"HOREN_TX_LEAF_V1");
            hasher.update(&bytes);
            level.push(*hasher.finalize().as_bytes());
        }

        let tree_root = if level.is_empty() {
            let mut hasher = Hasher::new();
            hasher.update(b"HOREN_TX_EMPTY_V2");
            *hasher.finalize().as_bytes()
        } else {
            while level.len() > 1 {
                let mut next = Vec::with_capacity(level.len().div_ceil(2));
                for pair in level.chunks(2) {
                    let right = pair.get(1).unwrap_or(&pair[0]);
                    let mut hasher = Hasher::new();
                    hasher.update(b"HOREN_TX_NODE_V2");
                    hasher.update(&pair[0]);
                    hasher.update(right);
                    next.push(*hasher.finalize().as_bytes());
                }
                level = next;
            }
            level[0]
        };

        // Bind the number of leaves to the root. Without this wrapper,
        // duplicate-last trees can give the same root for [A,B,C] and
        // [A,B,C,C], creating a structural ambiguity.
        let mut root = Hasher::new();
        root.update(b"HOREN_TX_ROOT_V2");
        root.update(&(leaf_count as u64).to_le_bytes());
        root.update(&tree_root);
        Ok(Hash32::new(*root.finalize().as_bytes()))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BodyError {
    TooLarge,
    TooManyTransactions,
    UnsupportedVersion,
    InvalidTransactionLength,
    Truncated,
    TrailingBytes,
    InvalidTransaction(horen_protocol::TransactionError),
    DecodeTransaction(DecodeError),
    InvalidCoinbase(CoinbaseError),
    DecodeCoinbase(CoinbaseDecodeError),
    InvalidCoinbaseLength,
}

struct BodyCursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> BodyCursor<'a> {
    fn take(&mut self, len: usize) -> Result<&'a [u8], BodyError> {
        let end = self.pos.checked_add(len).ok_or(BodyError::Truncated)?;
        let part = self.bytes.get(self.pos..end).ok_or(BodyError::Truncated)?;
        self.pos = end;
        Ok(part)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], BodyError> {
        self.take(N)?.try_into().map_err(|_| BodyError::Truncated)
    }

    fn u16(&mut self) -> Result<u16, BodyError> {
        Ok(u16::from_le_bytes(self.array()?))
    }

    fn u32(&mut self) -> Result<u32, BodyError> {
        Ok(u32::from_le_bytes(self.array()?))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StorageBuildError {
    Body(BodyError),
    ParentMismatch,
    InvalidGenesisParent,
    ValidatedHeaderMismatch,
    ValidatedBodyMismatch,
    Work(WorkError),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BlockValidationError {
    Header(HeaderError),
    Body(BodyError),
    Transaction(ApplyError),
    TransactionRootMismatch,
    StateRootMismatch,
    CoinbaseRequiresMonetaryValidation,
    MissingCoinbase,
    CoinbaseWrongNetwork,
    CoinbaseWrongHeight,
    InvalidCoinbaseProof,
    CoinbaseState(ApplyError),
    Monetary(MonetaryError),
    GenesisDescriptor(GenesisDescriptorError),
    GenesisDescriptorV2(GenesisDescriptorV2Error),
    GenesisNetworkMismatch,
    Issuance(IssuanceError),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidatedBlock {
    pub hash: Hash32,
    pub transaction_root: Hash32,
    pub state_root: Hash32,
    pub total_fees: u128,
    pub resulting_state: ChainState,
    /// Deterministic delta from the parent state, ready for ChainStore.
    pub state_changes: Vec<StateChange>,
    validated_header: [u8; horen_consensus::HEADER_ENCODED_LEN],
}

impl ValidatedBlock {
    /// Build the persistent record and state delta expected by ChainStore.
    /// The caller supplies cumulative work derived from the validated target.
    pub fn into_storage_parts(
        self,
        header: &BlockHeader,
        body: &BlockBody,
        parent: Option<Hash32>,
        parent_cumulative_work: [u8; 32],
    ) -> Result<(BlockRecord, Vec<StateChange>), StorageBuildError> {
        if header.encode() != self.validated_header {
            return Err(StorageBuildError::ValidatedHeaderMismatch);
        }
        let body_root = body.transaction_root().map_err(StorageBuildError::Body)?;
        if body_root != self.transaction_root || header.transaction_root() != self.transaction_root {
            return Err(StorageBuildError::ValidatedBodyMismatch);
        }
        if header.state_root() != self.state_root {
            return Err(StorageBuildError::ValidatedHeaderMismatch);
        }

        let height = header.height().get();
        if height == 0 {
            if parent.is_some() || header.previous_block().as_bytes() != &[0; 32]
                || parent_cumulative_work != [0; 32]
            {
                return Err(StorageBuildError::InvalidGenesisParent);
            }
        } else if parent != Some(header.previous_block()) {
            return Err(StorageBuildError::ParentMismatch);
        }

        let block_work = ChainWork::from_block_target(header.target())
            .map_err(StorageBuildError::Work)?;
        let parent_work = ChainWork::from_be_bytes(parent_cumulative_work);
        let cumulative_work = parent_work
            .checked_add(block_work)
            .map_err(StorageBuildError::Work)?
            .to_big_endian();

        let encoded_body = body.encode().map_err(StorageBuildError::Body)?;
        let record = BlockRecord {
            hash: self.hash,
            parent,
            height,
            cumulative_work,
            header: header.encode().to_vec(),
            body: encoded_body,
        };
        Ok((record, self.state_changes))
    }
}

/// Pre-issuance fixture validator. It deliberately rejects bodies containing
/// a coinbase; use validate_block_with_monetary for blocks with issuance.
/// The input state is never mutated: transactions are applied to a clone and
/// returned only after all checks pass. The caller persists the returned state delta atomically.
pub fn validate_block<P: ProofOfWork, V: ProofVerifier>(
    header: &BlockHeader,
    body: &BlockBody,
    context: HeaderContext,
    future_drift_seconds: u64,
    parent_state: &ChainState,
    pow: &P,
    proof_verifier: &V,
) -> Result<ValidatedBlock, BlockValidationError> {
    if body.coinbase().is_some() {
        return Err(BlockValidationError::CoinbaseRequiresMonetaryValidation);
    }
    let encoded_body = body.encode().map_err(BlockValidationError::Body)?;
    if encoded_body.len() > MAX_BLOCK_BODY_BYTES {
        return Err(BlockValidationError::Body(BodyError::TooLarge));
    }

    let transaction_root = body.transaction_root().map_err(BlockValidationError::Body)?;
    if transaction_root != header.transaction_root() {
        return Err(BlockValidationError::TransactionRootMismatch);
    }

    let block_anchor = parent_state.orchard_anchor();
    let mut next_state = parent_state.clone();
    let mut block_fees = horen_primitives::Amount::from_units(0);
    for transaction in body.transactions() {
        block_fees = block_fees
            .checked_add(transaction.fee())
            .ok_or(BlockValidationError::Transaction(ApplyError::FeeOverflow))?;
    }
    for transaction in body.transactions() {
        next_state
            .apply_transaction(
                transaction,
                context.expected_network,
                header.height(),
                block_anchor,
                proof_verifier,
            )
            .map_err(BlockValidationError::Transaction)?;
    }

    let state_root = next_state.state_commitment();
    if state_root != header.state_root() {
        return Err(BlockValidationError::StateRootMismatch);
    }

    let hash = validate_header_hash(header, context, future_drift_seconds, pow)
        .map_err(BlockValidationError::Header)?;

    let before: BTreeMap<Vec<u8>, Vec<u8>> = parent_state.storage_entries().into_iter().collect();
    let after: BTreeMap<Vec<u8>, Vec<u8>> = next_state.storage_entries().into_iter().collect();
    let mut state_changes = Vec::new();
    for (key, value) in &after {
        if before.get(key) != Some(value) {
            state_changes.push(StateChange {
                key: key.clone(),
                value: Some(value.clone()),
            });
        }
    }
    for key in before.keys() {
        if !after.contains_key(key) {
            state_changes.push(StateChange {
                key: key.clone(),
                value: None,
            });
        }
    }

    Ok(ValidatedBlock {
        hash,
        transaction_root,
        state_root,
        total_fees: block_fees.units(),
        resulting_state: next_state,
        state_changes,
        validated_header: header.encode(),
    })
}

/// Errors while deriving the deterministic initial monetary state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GenesisStateError {
    Descriptor(GenesisDescriptorError),
    Issuance(IssuanceError),
    MissingFounderCommitment,
    FounderCommitment(ApplyError),
    DescriptorV2(GenesisDescriptorV2Error),
}

/// Construct the initial branch state from a validated canonical genesis
/// descriptor. A non-zero founder allocation is created exactly once and
/// represented by its shielded output commitment; no private key is involved.
pub fn initialize_genesis_state(
    descriptor: &GenesisDescriptor,
) -> Result<ChainState, GenesisStateError> {
    descriptor.validate().map_err(GenesisStateError::Descriptor)?;
    let monetary = descriptor.monetary();
    let mut state = ChainState::default();

    if monetary.genesis_founder_allocation.units() > 0 {
        state.apply_issuance(
            monetary.genesis_founder_allocation,
            monetary.maximum_supply,
        ).map_err(GenesisStateError::Issuance)?;
        let commitment = descriptor.founder_recipient_commitment()
            .ok_or(GenesisStateError::MissingFounderCommitment)?;
        state.apply_coinbase_outputs(&[commitment])
            .map_err(GenesisStateError::FounderCommitment)?;
    }

    Ok(state)
}

/// Fully assembled, deterministic HOREN v0.1 genesis transition.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GenesisBlockV2 {
    pub id: Hash32,
    pub header: BlockHeader,
    pub body: BlockBody,
    pub state: ChainState,
    pub state_changes: Vec<StateChange>,
}

impl GenesisBlockV2 {
    /// Convert the fully built genesis transition into the storage record
    /// accepted by ChainStore::initialize_genesis. The deterministic anchor
    /// contributes zero cumulative work; the first RandomX block adds work.
    pub fn into_storage_parts(
        &self,
    ) -> Result<(BlockRecord, Vec<StateChange>), GenesisBuildV2Error> {
        let header = self.header.encode().to_vec();
        let body = self.body.encode().map_err(GenesisBuildV2Error::Body)?;
        Ok((
            BlockRecord {
                hash: self.id,
                parent: None,
                height: 0,
                cumulative_work: [0; 32],
                header,
                body,
            },
            self.state_changes.clone(),
        ))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GenesisBuildV2Error {
    Descriptor(GenesisDescriptorV2Error),
    CoinbaseWrongNetwork,
    CoinbaseWrongHeight,
    FounderCommitmentMismatch,
    InvalidFounderProof,
    Body(BodyError),
    GenesisId(GenesisDescriptorV2Error),
    GenesisState(GenesisStateError),
}

/// Build the only permitted v0.1 Genesis block. Genesis is an unmined,
/// deterministic anchor with nonce zero; RandomX proof-of-work begins at
/// height one. The founder output proof must prove exactly the public 10%
/// allocation and bind to the descriptor's locally generated recipient
/// commitment. No founder secret is accepted or stored here.
pub fn build_genesis_v2<V: CoinbaseProofVerifier>(
    descriptor: &GenesisDescriptorV2,
    founder_coinbase: CoinbaseTransaction,
    coinbase_verifier: &V,
) -> Result<GenesisBlockV2, GenesisBuildV2Error> {
    descriptor.validate().map_err(GenesisBuildV2Error::Descriptor)?;
    if founder_coinbase.network_id() != descriptor.network_id() {
        return Err(GenesisBuildV2Error::CoinbaseWrongNetwork);
    }
    if founder_coinbase.height() != BlockHeight::new(0) {
        return Err(GenesisBuildV2Error::CoinbaseWrongHeight);
    }
    if founder_coinbase.output_commitments().len() != 1
        || founder_coinbase.output_commitments()[0] != descriptor.founder_recipient_commitment()
    {
        return Err(GenesisBuildV2Error::FounderCommitmentMismatch);
    }
    if !coinbase_verifier.verify_coinbase(&founder_coinbase, descriptor.founder_allocation()) {
        return Err(GenesisBuildV2Error::InvalidFounderProof);
    }

    let body = BlockBody::new_with_coinbase(founder_coinbase, Vec::new())
        .map_err(GenesisBuildV2Error::Body)?;
    let transaction_root = body.transaction_root().map_err(GenesisBuildV2Error::Body)?;
    let state = initialize_genesis_state_v2(descriptor)
        .map_err(GenesisBuildV2Error::GenesisState)?;
    let state_root = state.state_commitment();
    let header = BlockHeader::new(
        descriptor.network_id(),
        BlockHeight::new(0),
        Hash32::new([0; 32]),
        descriptor.timestamp(),
        transaction_root,
        state_root,
        descriptor.initial_target(),
        0,
    );
    let canonical_body = body.encode().map_err(GenesisBuildV2Error::Body)?;
    let id = horen_consensus::deterministic_genesis_id(
        descriptor, &header, &canonical_body, transaction_root, state_root,
    ).map_err(GenesisBuildV2Error::GenesisId)?;
    let state_changes = state.storage_entries().into_iter()
        .map(|(key, value)| StateChange { key, value: Some(value) })
        .collect();

    Ok(GenesisBlockV2 { id, header, body, state, state_changes })
}

/// Initialize the HOREN v0.1 Genesis state. The profile fixes the founder
/// allocation at exactly 10% of the hard cap and has no vesting or timelock.
/// The recipient commitment must be generated by the founder's local wallet.
pub fn initialize_genesis_state_v2(
    descriptor: &GenesisDescriptorV2,
) -> Result<ChainState, GenesisStateError> {
    descriptor.validate().map_err(GenesisStateError::DescriptorV2)?;
    let mut state = ChainState::default();
    state.apply_issuance(
        descriptor.founder_allocation(),
        HOREN_MONETARY_PARAMETERS.maximum_supply,
    ).map_err(GenesisStateError::Issuance)?;
    state.apply_coinbase_outputs(&[descriptor.founder_recipient_commitment()])
        .map_err(GenesisStateError::FounderCommitment)?;
    Ok(state)
}

/// Production-oriented monetary validation bound to the canonical genesis descriptor.
///
/// Unlike the lower-level parameterized helper, this entry point derives monetary
/// parameters from the descriptor itself. This prevents a caller from validating
/// blocks with issuance rules that differ from the network's committed genesis.
/// The descriptor must be the same validated descriptor whose commitment is
/// configured for this chain.
pub fn validate_block_with_genesis<P, V, C>(
    header: &BlockHeader,
    body: &BlockBody,
    context: HeaderContext,
    future_drift_seconds: u64,
    parent_state: &ChainState,
    genesis: &GenesisDescriptor,
    pow: &P,
    proof_verifier: &V,
    coinbase_verifier: &C,
) -> Result<ValidatedBlock, BlockValidationError>
where
    P: ProofOfWork,
    V: ProofVerifier,
    C: CoinbaseProofVerifier,
{
    genesis
        .validate()
        .map_err(BlockValidationError::GenesisDescriptor)?;
    validate_block_with_monetary(
        header,
        body,
        context,
        future_drift_seconds,
        parent_state,
        genesis.monetary(),
        pow,
        proof_verifier,
        coinbase_verifier,
    )
}

/// Validate HOREN v0.1 blocks using the frozen profile and v2 Genesis
/// descriptor. The proof verifiers remain mandatory and fail closed.
pub fn validate_block_with_genesis_v2<P, V, C>(
    header: &BlockHeader,
    body: &BlockBody,
    context: HeaderContext,
    future_drift_seconds: u64,
    parent_state: &ChainState,
    genesis: &GenesisDescriptorV2,
    pow: &P,
    proof_verifier: &V,
    coinbase_verifier: &C,
) -> Result<ValidatedBlock, BlockValidationError>
where
    P: ProofOfWork,
    V: ProofVerifier,
    C: CoinbaseProofVerifier,
{
    genesis.validate().map_err(BlockValidationError::GenesisDescriptorV2)?;
    if genesis.network_id() != context.expected_network {
        return Err(BlockValidationError::GenesisNetworkMismatch);
    }
    validate_block_with_monetary(
        header, body, context, future_drift_seconds, parent_state,
        HOREN_MONETARY_PARAMETERS, pow, proof_verifier, coinbase_verifier,
    )
}

/// Validate a block using the branch-local monetary ledger and a shielded
/// coinbase proof. The coinbase proof must establish that the hidden reward
/// outputs sum to exactly subsidy plus this block's transaction fees.
pub fn validate_block_with_monetary<P, V, C>(
    header: &BlockHeader,
    body: &BlockBody,
    context: HeaderContext,
    future_drift_seconds: u64,
    parent_state: &ChainState,
    monetary: MonetaryParameters,
    pow: &P,
    proof_verifier: &V,
    coinbase_verifier: &C,
) -> Result<ValidatedBlock, BlockValidationError>
where
    P: ProofOfWork,
    V: ProofVerifier,
    C: CoinbaseProofVerifier,
{
    let coinbase = body.coinbase().ok_or(BlockValidationError::MissingCoinbase)?;
    if coinbase.network_id() != context.expected_network {
        return Err(BlockValidationError::CoinbaseWrongNetwork);
    }
    if coinbase.height() != header.height() {
        return Err(BlockValidationError::CoinbaseWrongHeight);
    }

    let encoded_body = body.encode().map_err(BlockValidationError::Body)?;
    if encoded_body.len() > MAX_BLOCK_BODY_BYTES {
        return Err(BlockValidationError::Body(BodyError::TooLarge));
    }

    let transaction_root = body.transaction_root().map_err(BlockValidationError::Body)?;
    if transaction_root != header.transaction_root() {
        return Err(BlockValidationError::TransactionRootMismatch);
    }

    let block_anchor = parent_state.orchard_anchor();
    let mut next_state = parent_state.clone();
    let mut block_fees = horen_primitives::Amount::from_units(0);
    for transaction in body.transactions() {
        block_fees = block_fees
            .checked_add(transaction.fee())
            .ok_or(BlockValidationError::Transaction(ApplyError::FeeOverflow))?;
    }

    let subsidy = monetary
        .block_subsidy_from_total_issued(header.height(), parent_state.total_issued())
        .map_err(BlockValidationError::Monetary)?;
    let expected_claim = maximum_coinbase_claim(subsidy, block_fees)
        .map_err(BlockValidationError::Monetary)?;
    if !coinbase_verifier.verify_coinbase(coinbase, expected_claim) {
        return Err(BlockValidationError::InvalidCoinbaseProof);
    }

    // Coinbase outputs are the first note-tree leaves in the block. Every
    // ordinary transaction proves against the parent-block anchor, never an
    // anchor that includes outputs created in this same block.
    next_state
        .apply_issuance(subsidy, monetary.maximum_supply)
        .map_err(BlockValidationError::Issuance)?;
    next_state
        .apply_coinbase_outputs(coinbase.output_commitments())
        .map_err(BlockValidationError::CoinbaseState)?;
    for transaction in body.transactions() {
        next_state
            .apply_transaction(
                transaction,
                context.expected_network,
                header.height(),
                block_anchor,
                proof_verifier,
            )
            .map_err(BlockValidationError::Transaction)?;
    }

    let state_root = next_state.state_commitment();
    if state_root != header.state_root() {
        return Err(BlockValidationError::StateRootMismatch);
    }

    let hash = validate_header_hash(header, context, future_drift_seconds, pow)
        .map_err(BlockValidationError::Header)?;

    let before: BTreeMap<Vec<u8>, Vec<u8>> = parent_state.storage_entries().into_iter().collect();
    let after: BTreeMap<Vec<u8>, Vec<u8>> = next_state.storage_entries().into_iter().collect();
    let mut state_changes = Vec::new();
    for (key, value) in &after {
        if before.get(key) != Some(value) {
            state_changes.push(StateChange {
                key: key.clone(),
                value: Some(value.clone()),
            });
        }
    }
    for key in before.keys() {
        if !after.contains_key(key) {
            state_changes.push(StateChange {
                key: key.clone(),
                value: None,
            });
        }
    }

    Ok(ValidatedBlock {
        hash,
        transaction_root,
        state_root,
        total_fees: block_fees.units(),
        resulting_state: next_state,
        state_changes,
        validated_header: header.encode(),
    })
}

/// Failure while deriving consensus header context from stored ancestry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ContextDerivationError {
    Storage,
    InvalidGenesisDescriptor(GenesisDescriptorError),
    InvalidGenesisDescriptorV2(GenesisDescriptorV2Error),
    InvalidStoredHeader(HeaderDecodeError),
    WrongGenesis,
    InvalidAncestry,
    Difficulty(DifficultyError),
}

/// Derive all branch-dependent header rules from the candidate's actual
/// stored parent ancestry. The only caller-supplied environmental value is
/// adjusted wall-clock time; network, height, parent, MTP and target are
/// derived from the committed genesis and stored branch.
pub fn derive_header_context(
    store: &ChainStore,
    candidate: &BlockHeader,
    genesis: &GenesisDescriptor,
    adjusted_now: u64,
) -> Result<HeaderContext, ContextDerivationError> {
    genesis
        .validate()
        .map_err(ContextDerivationError::InvalidGenesisDescriptor)?;

    let mut cursor = store
        .get_block(candidate.previous_block())
        .map_err(|_| ContextDerivationError::Storage)?
        .ok_or(ContextDerivationError::InvalidAncestry)?;
    let expected_height = cursor
        .height
        .checked_add(1)
        .ok_or(ContextDerivationError::InvalidAncestry)?;
    if expected_height != candidate.height().get() {
        return Err(ContextDerivationError::InvalidAncestry);
    }

    let mut newest_samples = Vec::with_capacity(DIFFICULTY_WINDOW + 1);
    let mut newest_timestamps = Vec::with_capacity(MEDIAN_TIME_WINDOW);
    let mut visited = 0usize;

    loop {
        visited = visited.checked_add(1).ok_or(ContextDerivationError::InvalidAncestry)?;
        if visited > 100_000 {
            return Err(ContextDerivationError::InvalidAncestry);
        }

        let decoded = BlockHeader::decode(&cursor.header)
            .map_err(ContextDerivationError::InvalidStoredHeader)?;
        if decoded.network_id() != genesis.network_id()
            || decoded.height().get() != cursor.height
            || decoded.previous_block()
                != cursor.parent.unwrap_or_else(|| Hash32::new([0; 32]))
        {
            return Err(ContextDerivationError::InvalidAncestry);
        }

        if newest_samples.len() < DIFFICULTY_WINDOW + 1 {
            newest_samples.push(WorkSample {
                timestamp: decoded.timestamp(),
                target: decoded.target(),
            });
        }
        if newest_timestamps.len() < MEDIAN_TIME_WINDOW {
            newest_timestamps.push(decoded.timestamp());
        }

        match cursor.parent {
            Some(parent_hash) => {
                let parent = store
                    .get_block(parent_hash)
                    .map_err(|_| ContextDerivationError::Storage)?
                    .ok_or(ContextDerivationError::InvalidAncestry)?;
                if parent.height.checked_add(1) != Some(cursor.height) {
                    return Err(ContextDerivationError::InvalidAncestry);
                }
                cursor = parent;
            }
            None => {
                if cursor.height != 0
                    || decoded.timestamp() != genesis.timestamp()
                    || decoded.target() != genesis.initial_target()
                {
                    return Err(ContextDerivationError::WrongGenesis);
                }
                break;
            }
        }
    }

    newest_samples.reverse();
    newest_timestamps.sort_unstable();
    let median_time_past = newest_timestamps[newest_timestamps.len() / 2];
    let expected_target = if newest_samples.len() == DIFFICULTY_WINDOW + 1 {
        next_pow_target(&newest_samples).map_err(ContextDerivationError::Difficulty)?
    } else {
        genesis.initial_target()
    };

    Ok(HeaderContext {
        expected_network: genesis.network_id(),
        expected_height: horen_primitives::BlockHeight::new(expected_height),
        expected_parent: candidate.previous_block(),
        expected_target,
        median_time_past,
        adjusted_now,
    })
}

/// Derive branch-local header context for the v0.1 descriptor. The candidate
/// parent ancestry is read from persistent storage, not the active tip.
pub fn derive_header_context_v2(
    store: &ChainStore,
    candidate: &BlockHeader,
    genesis: &GenesisDescriptorV2,
    adjusted_now: u64,
) -> Result<HeaderContext, ContextDerivationError> {
    genesis.validate().map_err(ContextDerivationError::InvalidGenesisDescriptorV2)?;
    let mut cursor = store.get_block(candidate.previous_block())
        .map_err(|_| ContextDerivationError::Storage)?
        .ok_or(ContextDerivationError::InvalidAncestry)?;
    let expected_height = cursor.height.checked_add(1)
        .ok_or(ContextDerivationError::InvalidAncestry)?;
    if expected_height != candidate.height().get() {
        return Err(ContextDerivationError::InvalidAncestry);
    }

    let mut newest_samples = Vec::with_capacity(DIFFICULTY_WINDOW + 1);
    let mut newest_timestamps = Vec::with_capacity(MEDIAN_TIME_WINDOW);
    let mut visited = 0usize;
    loop {
        visited = visited.checked_add(1).ok_or(ContextDerivationError::InvalidAncestry)?;
        if visited > 100_000 {
            return Err(ContextDerivationError::InvalidAncestry);
        }
        let decoded = BlockHeader::decode(&cursor.header)
            .map_err(ContextDerivationError::InvalidStoredHeader)?;
        if decoded.network_id() != genesis.network_id()
            || decoded.height().get() != cursor.height
            || decoded.previous_block() != cursor.parent.unwrap_or_else(|| Hash32::new([0; 32]))
        {
            return Err(ContextDerivationError::InvalidAncestry);
        }
        if newest_samples.len() < DIFFICULTY_WINDOW + 1 {
            newest_samples.push(WorkSample { timestamp: decoded.timestamp(), target: decoded.target() });
        }
        if newest_timestamps.len() < MEDIAN_TIME_WINDOW {
            newest_timestamps.push(decoded.timestamp());
        }
        match cursor.parent {
            Some(parent_hash) => {
                let parent = store.get_block(parent_hash)
                    .map_err(|_| ContextDerivationError::Storage)?
                    .ok_or(ContextDerivationError::InvalidAncestry)?;
                if parent.height.checked_add(1) != Some(cursor.height) {
                    return Err(ContextDerivationError::InvalidAncestry);
                }
                cursor = parent;
            }
            None => {
                let configured_genesis = store.canonical_hash(0)
                    .map_err(|_| ContextDerivationError::Storage)?
                    .ok_or(ContextDerivationError::WrongGenesis)?;
                if cursor.height != 0
                    || cursor.hash != configured_genesis
                    || decoded.timestamp() != genesis.timestamp()
                    || decoded.target() != genesis.initial_target()
                    || cursor.cumulative_work != [0; 32]
                {
                    return Err(ContextDerivationError::WrongGenesis);
                }
                break;
            }
        }
    }

    newest_samples.reverse();
    newest_timestamps.sort_unstable();
    let median_time_past = newest_timestamps[newest_timestamps.len() / 2];
    let expected_target = if newest_samples.len() == DIFFICULTY_WINDOW + 1 {
        next_pow_target(&newest_samples).map_err(ContextDerivationError::Difficulty)?
    } else {
        genesis.initial_target()
    };
    Ok(HeaderContext {
        expected_network: genesis.network_id(),
        expected_height: BlockHeight::new(expected_height),
        expected_parent: candidate.previous_block(),
        expected_target,
        median_time_past,
        adjusted_now,
    })
}

/// Preferred v0.1 node-facing acceptance path: derive all contextual rules
/// from the candidate's actual branch, validate proofs and roots, persist the
/// block, then atomically activate it only if its cumulative work wins.
pub fn validate_and_store_block_with_derived_context_v2<P, V, C>(
    store: &ChainStore,
    header: &BlockHeader,
    body: &BlockBody,
    adjusted_now: u64,
    genesis: &GenesisDescriptorV2,
    pow: &P,
    proof_verifier: &V,
    coinbase_verifier: &C,
) -> Result<ChainApplyOutcome, ChainApplyError>
where
    P: ProofOfWork,
    V: ProofVerifier,
    C: CoinbaseProofVerifier,
{
    let context = derive_header_context_v2(store, header, genesis, adjusted_now)
        .map_err(ChainApplyError::Context)?;
    validate_and_store_block_with_genesis_v2(
        store, header, body, context, FUTURE_TIME_LIMIT_SECONDS, genesis,
        pow, proof_verifier, coinbase_verifier,
    )
}

/// Outcome of validating and storing a block against its own parent branch.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ChainApplyOutcome {
    pub hash: Hash32,
    /// True only when this block caused the canonical chain to switch to its branch.
    pub activated: bool,
}

/// Errors from validating and storing a block.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ChainApplyError {
    Storage(StorageError),
    State(StateDecodeError),
    Validation(BlockValidationError),
    StorageBuild(StorageBuildError),
    MissingParent,
    InvalidParentHeight,
    NotActivated,
    Context(ContextDerivationError),
}

impl From<StorageError> for ChainApplyError {
    fn from(value: StorageError) -> Self { Self::Storage(value) }
}

/// Validate and persist a block against the state and cumulative work of its
/// actual stored parent branch. The caller cannot substitute active-tip state
/// or parent work. The block may remain a side-branch block when its cumulative
/// work does not exceed the current canonical tip.
pub fn validate_and_store_block<P: ProofOfWork, V: ProofVerifier>(
    store: &ChainStore,
    header: &BlockHeader,
    body: &BlockBody,
    context: HeaderContext,
    future_drift_seconds: u64,
    pow: &P,
    proof_verifier: &V,
) -> Result<ChainApplyOutcome, ChainApplyError> {
    let parent = store.get_block(header.previous_block())?
        .ok_or(ChainApplyError::MissingParent)?;
    if parent.height.checked_add(1) != Some(header.height().get()) {
        return Err(ChainApplyError::InvalidParentHeight);
    }

    let parent_state = ChainState::from_storage_entries(
        store.state_entries_at(parent.hash)?,
    ).map_err(ChainApplyError::State)?;

    let validated = validate_block(
        header,
        body,
        context,
        future_drift_seconds,
        &parent_state,
        pow,
        proof_verifier,
    ).map_err(ChainApplyError::Validation)?;

    let (record, changes) = validated.into_storage_parts(
        header,
        body,
        Some(parent.hash),
        parent.cumulative_work,
    ).map_err(ChainApplyError::StorageBuild)?;

    let hash = record.hash;
    store.insert_block(&record, &changes)?;
    let activated = store.activate_tip(hash)?;
    Ok(ChainApplyOutcome { hash, activated })
}

/// Validate and persist a monetary block against its actual stored parent
/// branch. Issuance and coinbase outputs are included in the branch state and
/// therefore detach/attach correctly during a reorganization.
pub fn validate_and_store_block_with_monetary<P, V, C>(
    store: &ChainStore,
    header: &BlockHeader,
    body: &BlockBody,
    context: HeaderContext,
    future_drift_seconds: u64,
    monetary: MonetaryParameters,
    pow: &P,
    proof_verifier: &V,
    coinbase_verifier: &C,
) -> Result<ChainApplyOutcome, ChainApplyError>
where
    P: ProofOfWork,
    V: ProofVerifier,
    C: CoinbaseProofVerifier,
{
    let parent = store.get_block(header.previous_block())?
        .ok_or(ChainApplyError::MissingParent)?;
    if parent.height.checked_add(1) != Some(header.height().get()) {
        return Err(ChainApplyError::InvalidParentHeight);
    }

    let parent_state = ChainState::from_storage_entries(
        store.state_entries_at(parent.hash)?,
    ).map_err(ChainApplyError::State)?;

    let validated = validate_block_with_monetary(
        header,
        body,
        context,
        future_drift_seconds,
        &parent_state,
        monetary,
        pow,
        proof_verifier,
        coinbase_verifier,
    ).map_err(ChainApplyError::Validation)?;

    let (record, changes) = validated.into_storage_parts(
        header,
        body,
        Some(parent.hash),
        parent.cumulative_work,
    ).map_err(ChainApplyError::StorageBuild)?;

    let hash = record.hash;
    store.insert_block(&record, &changes)?;
    let activated = store.activate_tip(hash)?;
    Ok(ChainApplyOutcome { hash, activated })
}

/// Validate and persist a monetary block using issuance rules committed by genesis.
///
/// Parent state and cumulative work are loaded from the block's actual stored
/// parent, so this entry point combines genesis-bound monetary parameters with
/// branch-local validation and atomic storage activation.
pub fn validate_and_store_block_with_genesis<P, V, C>(
    store: &ChainStore,
    header: &BlockHeader,
    body: &BlockBody,
    context: HeaderContext,
    future_drift_seconds: u64,
    genesis: &GenesisDescriptor,
    pow: &P,
    proof_verifier: &V,
    coinbase_verifier: &C,
) -> Result<ChainApplyOutcome, ChainApplyError>
where
    P: ProofOfWork,
    V: ProofVerifier,
    C: CoinbaseProofVerifier,
{
    let parent = store
        .get_block(header.previous_block())?
        .ok_or(ChainApplyError::MissingParent)?;
    if parent.height.checked_add(1) != Some(header.height().get()) {
        return Err(ChainApplyError::InvalidParentHeight);
    }

    let parent_state = ChainState::from_storage_entries(
        store.state_entries_at(parent.hash)?,
    )
    .map_err(ChainApplyError::State)?;

    let validated = validate_block_with_genesis(
        header,
        body,
        context,
        future_drift_seconds,
        &parent_state,
        genesis,
        pow,
        proof_verifier,
        coinbase_verifier,
    )
    .map_err(ChainApplyError::Validation)?;

    let (record, changes) = validated
        .into_storage_parts(
            header,
            body,
            Some(parent.hash),
            parent.cumulative_work,
        )
        .map_err(ChainApplyError::StorageBuild)?;

    let hash = record.hash;
    store.insert_block(&record, &changes)?;
    let activated = store.activate_tip(hash)?;
    Ok(ChainApplyOutcome { hash, activated })
}

/// Validate and persist a HOREN v0.1 block using the frozen profile and
/// the actual state/work of its stored parent branch.
pub fn validate_and_store_block_with_genesis_v2<P, V, C>(
    store: &ChainStore,
    header: &BlockHeader,
    body: &BlockBody,
    context: HeaderContext,
    future_drift_seconds: u64,
    genesis: &GenesisDescriptorV2,
    pow: &P,
    proof_verifier: &V,
    coinbase_verifier: &C,
) -> Result<ChainApplyOutcome, ChainApplyError>
where
    P: ProofOfWork,
    V: ProofVerifier,
    C: CoinbaseProofVerifier,
{
    let parent = store.get_block(header.previous_block())?
        .ok_or(ChainApplyError::MissingParent)?;
    if parent.height.checked_add(1) != Some(header.height().get()) {
        return Err(ChainApplyError::InvalidParentHeight);
    }
    let parent_state = ChainState::from_storage_entries(store.state_entries_at(parent.hash)?)
        .map_err(ChainApplyError::State)?;
    let validated = validate_block_with_genesis_v2(
        header, body, context, future_drift_seconds, &parent_state,
        genesis, pow, proof_verifier, coinbase_verifier,
    ).map_err(ChainApplyError::Validation)?;
    let (record, changes) = validated.into_storage_parts(
        header, body, Some(parent.hash), parent.cumulative_work,
    ).map_err(ChainApplyError::StorageBuild)?;
    let hash = record.hash;
    store.insert_block(&record, &changes)?;
    let activated = store.activate_tip(hash)?;
    Ok(ChainApplyOutcome { hash, activated })
}

/// Validate and store a genesis-bound monetary block with consensus context
/// derived internally from its actual parent branch. This is the preferred
/// node-facing entry point: callers cannot choose the target or MTP.
pub fn validate_and_store_block_with_derived_context<P, V, C>(
    store: &ChainStore,
    header: &BlockHeader,
    body: &BlockBody,
    adjusted_now: u64,
    genesis: &GenesisDescriptor,
    pow: &P,
    proof_verifier: &V,
    coinbase_verifier: &C,
) -> Result<ChainApplyOutcome, ChainApplyError>
where
    P: ProofOfWork,
    V: ProofVerifier,
    C: CoinbaseProofVerifier,
{
    let context = derive_header_context(store, header, genesis, adjusted_now)
        .map_err(ChainApplyError::Context)?;
    validate_and_store_block_with_genesis(
        store,
        header,
        body,
        context,
        FUTURE_TIME_LIMIT_SECONDS,
        genesis,
        pow,
        proof_verifier,
        coinbase_verifier,
    )
}

/// Convenience path for a block that must extend the current canonical tip.
pub fn validate_and_store_tip_extension<P: ProofOfWork, V: ProofVerifier>(
    store: &ChainStore,
    header: &BlockHeader,
    body: &BlockBody,
    context: HeaderContext,
    future_drift_seconds: u64,
    pow: &P,
    proof_verifier: &V,
) -> Result<Hash32, ChainApplyError> {
    let tip = store.tip()?.ok_or(ChainApplyError::MissingParent)?;
    if tip.hash != header.previous_block()
        || tip.height.checked_add(1) != Some(header.height().get())
    {
        return Err(ChainApplyError::InvalidParentHeight);
    }
    let outcome = validate_and_store_block(
        store, header, body, context, future_drift_seconds, pow, proof_verifier,
    )?;
    if !outcome.activated {
        return Err(ChainApplyError::NotActivated);
    }
    Ok(outcome.hash)
}

#[cfg(test)]
mod tests {
    use super::*;
    use horen_consensus::{BlockHeader, PowTarget, ProofOfWork, PowError};
    use horen_primitives::{Amount, BlockHeight, NetworkId};
    use horen_protocol::{ProofVerifier, ShieldedTransaction};
    use horen_shielded::{
        bundle_public_effects, create_local_testnet_founder, decode_ironwood_bundle,
        decrypt_ironwood_outputs, derive_note_nullifier, new_ironwood_transaction_builder_at,
        note_value_from_amount, orchard_tree_witness, testnet_full_viewing_key,
        testnet_incoming_viewing_key, testnet_spend_authorizing_key, IronwoodProver,
    };

    struct AlwaysAccept;
    impl ProofVerifier for AlwaysAccept {
        fn verify(&self, _: &ShieldedTransaction, _: Hash32) -> bool { true }
    }

    struct FixedPow;
    impl ProofOfWork for FixedPow {
        fn digest(&self, _: &[u8]) -> Result<Hash32, PowError> { Ok(Hash32::new([0; 32])) }
    }

    struct AcceptCoinbase { expected: Amount }
    impl CoinbaseProofVerifier for AcceptCoinbase {
        fn verify_coinbase(
            &self,
            _: &CoinbaseTransaction,
            expected_claim: Amount,
        ) -> bool {
            expected_claim == self.expected
        }
    }

    struct RejectCoinbase;
    impl CoinbaseProofVerifier for RejectCoinbase {
        fn verify_coinbase(&self, _: &CoinbaseTransaction, _: Amount) -> bool {
            false
        }
    }

    fn monetary_parameters() -> MonetaryParameters {
        MonetaryParameters {
            maximum_supply: Amount::from_units(1_000),
            genesis_founder_allocation: Amount::from_units(100),
            initial_block_subsidy: Amount::from_units(100),
            halving_interval: 10,
        }
    }

    fn tx(n: u8, o: u8) -> ShieldedTransaction {
        ShieldedTransaction::new(
            NetworkId::new([4; 16]), BlockHeight::new(5), Amount::from_units(7),
            vec![Hash32::new([n; 32])], vec![Hash32::new([o; 32])], vec![1, 2, 3],
        ).unwrap()
    }

    fn header(body: &BlockBody, state: &ChainState) -> BlockHeader {
        BlockHeader::new(
            NetworkId::new([4; 16]), BlockHeight::new(5), Hash32::new([3; 32]), 1_500,
            body.transaction_root().unwrap(), state.state_commitment(),
            PowTarget::new([0xff; 32]), 99,
        )
    }

    fn context() -> HeaderContext {
        HeaderContext {
            expected_network: NetworkId::new([4; 16]),
            expected_height: BlockHeight::new(5),
            expected_parent: Hash32::new([3; 32]),
            expected_target: PowTarget::new([0xff; 32]),
            median_time_past: 1_400,
            adjusted_now: 1_500,
        }
    }

    #[test]
    fn body_encoding_round_trips_and_rejects_trailing_bytes() {
        let body = BlockBody::new(vec![tx(1, 2), tx(3, 4)]).unwrap();
        assert_eq!(BlockBody::decode(&body.encode().unwrap()), Ok(body.clone()));
        let mut bytes = body.encode().unwrap();
        bytes.push(0);
        assert_eq!(BlockBody::decode(&bytes), Err(BodyError::TrailingBytes));
    }

    #[test]
    fn coinbase_is_canonically_encoded_and_committed_before_regular_transactions() {
        let coinbase = CoinbaseTransaction::new(
            NetworkId::new([4; 16]),
            BlockHeight::new(5),
            vec![Hash32::new([8; 32])],
            vec![1, 2, 3, 4],
        ).unwrap();
        let with_reward = BlockBody::new_with_coinbase(
            coinbase,
            vec![tx(1, 2)],
        ).unwrap();
        let without_reward = BlockBody::new(vec![tx(1, 2)]).unwrap();

        assert_eq!(
            BlockBody::decode(&with_reward.encode().unwrap()),
            Ok(with_reward.clone())
        );
        assert_ne!(
            with_reward.transaction_root().unwrap(),
            without_reward.transaction_root().unwrap()
        );
    }

    #[test]
    fn legacy_validation_path_rejects_coinbase_without_monetary_rules() {
        let coinbase = CoinbaseTransaction::new(
            NetworkId::new([4; 16]),
            BlockHeight::new(5),
            vec![Hash32::new([8; 32])],
            vec![1, 2, 3, 4],
        ).unwrap();
        let body = BlockBody::new_with_coinbase(coinbase, vec![tx(1, 2)]).unwrap();
        let parent = ChainState::default();
        let mut resulting = parent.clone();
        resulting.apply_transaction(
            &tx(1, 2),
            NetworkId::new([4; 16]),
            BlockHeight::new(5),
            parent.orchard_anchor(),
            &AlwaysAccept,
        ).unwrap();
        let header = header(&body, &resulting);
        assert_eq!(
            validate_block(
                &header, &body, context(), 720, &parent, &FixedPow, &AlwaysAccept
            ),
            Err(BlockValidationError::CoinbaseRequiresMonetaryValidation)
        );
    }

    #[test]
    fn transaction_merkle_root_is_order_sensitive_and_deterministic() {
        let a = BlockBody::new(vec![tx(1, 2), tx(3, 4)]).unwrap();
        let same = BlockBody::decode(&a.encode().unwrap()).unwrap();
        let reversed = BlockBody::new(vec![tx(3, 4), tx(1, 2)]).unwrap();

        assert_eq!(a.transaction_root(), same.transaction_root());
        assert_ne!(a.transaction_root(), reversed.transaction_root());
    }

    #[test]
    fn transaction_merkle_root_commits_leaf_count_to_prevent_duplicate_last_ambiguity() {
        let three = BlockBody::new(vec![tx(1, 2), tx(3, 4), tx(5, 6)]).unwrap();
        let four = BlockBody::new(vec![tx(1, 2), tx(3, 4), tx(5, 6), tx(5, 6)]).unwrap();

        // The unwrapped duplicate-last tree would be identical; v2 commits
        // the canonical leaf count and therefore distinguishes these bodies.
        assert_ne!(three.transaction_root(), four.transaction_root());
    }

    fn genesis_descriptor(founder_allocation: u128) -> GenesisDescriptor {
        GenesisDescriptor::new(
            NetworkId::new([4; 16]),
            1_800_000_000,
            PowTarget::new([0xff; 32]),
            [7; 32],
            MonetaryParameters {
                maximum_supply: Amount::from_units(1_000),
                genesis_founder_allocation: Amount::from_units(founder_allocation),
                initial_block_subsidy: Amount::from_units(100),
                halving_interval: 10,
            },
            if founder_allocation == 0 {
                None
            } else {
                Some(Hash32::new([8; 32]))
            },
            if founder_allocation == 0 {
                None
            } else {
                Some(horen_consensus::FounderVestingSchedule {
                    vesting_start: BlockHeight::new(1),
                    cliff_height: BlockHeight::new(10),
                    duration_blocks: 100,
                })
            },
        )
    }

    fn hex_array<const N: usize>(value: &str) -> [u8; N] {
        fn nibble(byte: u8) -> u8 {
            match byte {
                b'0'..=b'9' => byte - b'0',
                b'a'..=b'f' => byte - b'a' + 10,
                b'A'..=b'F' => byte - b'A' + 10,
                _ => panic!("invalid hexadecimal test vector"),
            }
        }
        let bytes = value.as_bytes();
        assert_eq!(bytes.len(), N * 2);
        let mut out = [0u8; N];
        for index in 0..N {
            out[index] = (nibble(bytes[index * 2]) << 4) | nibble(bytes[index * 2 + 1]);
        }
        out
    }

    #[test]
    fn v2_branch_acceptance_validates_reward_and_atomically_activates_working_block() {
        let directory = tempfile::tempdir().unwrap();
        let database_path = directory.path().join("chain.redb");
        let store = ChainStore::open(&database_path).unwrap();
        let descriptor = GenesisDescriptorV2::new(
            NetworkId::new([4; 16]), 1_800_000_000, horen_consensus::INITIAL_POW_TARGET,
            [7; 32], Hash32::new([8; 32]),
        );
        let founder_coinbase = CoinbaseTransaction::new(
            NetworkId::new([4; 16]), BlockHeight::new(0),
            vec![Hash32::new([8; 32])], vec![1, 2, 3, 4],
        ).unwrap();
        let genesis = build_genesis_v2(
            &descriptor, founder_coinbase,
            &AcceptCoinbase { expected: horen_consensus::FOUNDER_ALLOCATION },
        ).unwrap();
        let (genesis_record, genesis_changes) = genesis.into_storage_parts().unwrap();
        store.initialize_genesis(&genesis_record, &genesis_changes).unwrap();

        let reward_output = Hash32::new([11; 32]);
        let coinbase = CoinbaseTransaction::new(
            descriptor.network_id(), BlockHeight::new(1),
            vec![reward_output], vec![5, 6, 7, 8],
        ).unwrap();
        let body = BlockBody::new_with_coinbase(coinbase, Vec::new()).unwrap();
        let mut expected_state = genesis.state.clone();
        expected_state.apply_issuance(
            horen_consensus::INITIAL_MINER_SUBSIDY,
            horen_consensus::MAXIMUM_SUPPLY,
        ).unwrap();
        expected_state.apply_coinbase_outputs(&[reward_output]).unwrap();
        let header = BlockHeader::new(
            descriptor.network_id(), BlockHeight::new(1), genesis.id,
            descriptor.timestamp() + 120, body.transaction_root().unwrap(),
            expected_state.state_commitment(), descriptor.initial_target(), 0,
        );

        let outcome = validate_and_store_block_with_derived_context_v2(
            &store,
            &header,
            &body,
            descriptor.timestamp() + 120,
            &descriptor,
            &FixedPow,
            &AlwaysAccept,
            &AcceptCoinbase { expected: horen_consensus::INITIAL_MINER_SUBSIDY },
        ).unwrap();

        assert!(outcome.activated);
        assert_eq!(store.tip().unwrap().unwrap().height, 1);
        let persisted_state = ChainState::from_storage_entries(
            store.state_entries_at(outcome.hash).unwrap()
        ).unwrap();
        assert_eq!(
            persisted_state.total_issued(),
            horen_consensus::FOUNDER_ALLOCATION
                .checked_add(horen_consensus::INITIAL_MINER_SUBSIDY).unwrap()
        );
        assert!(persisted_state.contains_output_commitment(&reward_output));
        drop(store);
        let reopened = ChainStore::open(&database_path).unwrap();
        assert_eq!(reopened.tip().unwrap().unwrap().height, 1);
        let recovered_state = ChainState::from_storage_entries(
            reopened.state_entries_at(outcome.hash).unwrap()
        ).unwrap();
        assert_eq!(recovered_state.state_commitment(), persisted_state.state_commitment());
    }

    #[test]
    fn v2_branch_local_state_and_greater_work_reorganization_are_atomic() {
        let directory = tempfile::tempdir().unwrap();
        let database_path = directory.path().join("chain.redb");
        let store = ChainStore::open(&database_path).unwrap();
        let descriptor = GenesisDescriptorV2::new(
            NetworkId::new([4; 16]), 1_800_000_000, horen_consensus::INITIAL_POW_TARGET,
            [7; 32], Hash32::new([8; 32]),
        );
        let founder_coinbase = CoinbaseTransaction::new(
            descriptor.network_id(), BlockHeight::new(0),
            vec![descriptor.founder_recipient_commitment()], vec![1, 2, 3, 4],
        ).unwrap();
        let genesis = build_genesis_v2(
            &descriptor, founder_coinbase,
            &AcceptCoinbase { expected: horen_consensus::FOUNDER_ALLOCATION },
        ).unwrap();
        let (record, changes) = genesis.into_storage_parts().unwrap();
        store.initialize_genesis(&record, &changes).unwrap();

        let make_block = |height: u64, parent: Hash32, parent_state: &ChainState, output: Hash32| {
            let mut next_state = parent_state.clone();
            next_state.apply_issuance(
                horen_consensus::INITIAL_MINER_SUBSIDY,
                horen_consensus::MAXIMUM_SUPPLY,
            ).unwrap();
            next_state.apply_coinbase_outputs(&[output]).unwrap();
            let coinbase = CoinbaseTransaction::new(
                descriptor.network_id(), BlockHeight::new(height), vec![output], vec![height as u8 + 1],
            ).unwrap();
            let body = BlockBody::new_with_coinbase(coinbase, Vec::new()).unwrap();
            let header = BlockHeader::new(
                descriptor.network_id(), BlockHeight::new(height), parent,
                descriptor.timestamp() + 120 * height,
                body.transaction_root().unwrap(), next_state.state_commitment(),
                descriptor.initial_target(), 0,
            );
            (header, body)
        };

        let output_a = Hash32::new([12; 32]);
        let (header_a, body_a) = make_block(1, genesis.id, &genesis.state, output_a);
        let branch_a = validate_and_store_block_with_derived_context_v2(
            &store, &header_a, &body_a, descriptor.timestamp() + 120,
            &descriptor, &FixedPow, &AlwaysAccept,
            &AcceptCoinbase { expected: horen_consensus::INITIAL_MINER_SUBSIDY },
        ).unwrap();
        assert!(branch_a.activated);

        let output_b = Hash32::new([13; 32]);
        let (header_b, body_b) = make_block(1, genesis.id, &genesis.state, output_b);
        let branch_b = validate_and_store_block_with_derived_context_v2(
            &store, &header_b, &body_b, descriptor.timestamp() + 120,
            &descriptor, &FixedPow, &AlwaysAccept,
            &AcceptCoinbase { expected: horen_consensus::INITIAL_MINER_SUBSIDY },
        ).unwrap();
        assert!(!branch_b.activated, "equal-work branch must not reorganize");

        let branch_b_state = ChainState::from_storage_entries(
            store.state_entries_at(branch_b.hash).unwrap()
        ).unwrap();
        let output_c = Hash32::new([14; 32]);
        let (header_b2, body_b2) = make_block(2, branch_b.hash, &branch_b_state, output_c);
        let branch_b2 = validate_and_store_block_with_derived_context_v2(
            &store, &header_b2, &body_b2, descriptor.timestamp() + 240,
            &descriptor, &FixedPow, &AlwaysAccept,
            &AcceptCoinbase { expected: horen_consensus::INITIAL_MINER_SUBSIDY },
        ).unwrap();
        assert!(branch_b2.activated);
        assert_eq!(store.tip().unwrap().unwrap().hash, branch_b2.hash);
        assert_eq!(store.canonical_hash(1).unwrap(), Some(branch_b.hash));
        assert_eq!(store.canonical_hash(2).unwrap(), Some(branch_b2.hash));

        let canonical_state = ChainState::from_storage_entries(
            store.state_entries_at(branch_b2.hash).unwrap()
        ).unwrap();
        assert!(!canonical_state.contains_output_commitment(&output_a));
        assert!(canonical_state.contains_output_commitment(&output_b));
        assert!(canonical_state.contains_output_commitment(&output_c));
    }

    #[test]
    fn v2_context_derivation_uses_the_stored_unmined_genesis_anchor() {
        let directory = tempfile::tempdir().unwrap();
        let store = ChainStore::open(directory.path().join("chain.redb")).unwrap();
        let descriptor = GenesisDescriptorV2::new(
            NetworkId::new([4; 16]), 1_800_000_000, horen_consensus::INITIAL_POW_TARGET,
            [7; 32], Hash32::new([8; 32]),
        );
        let founder_coinbase = CoinbaseTransaction::new(
            NetworkId::new([4; 16]), BlockHeight::new(0),
            vec![Hash32::new([8; 32])], vec![1, 2, 3, 4],
        ).unwrap();
        let genesis = build_genesis_v2(
            &descriptor, founder_coinbase,
            &AcceptCoinbase { expected: horen_consensus::FOUNDER_ALLOCATION },
        ).unwrap();
        let (record, changes) = genesis.into_storage_parts().unwrap();
        store.initialize_genesis(&record, &changes).unwrap();

        let candidate = BlockHeader::new(
            descriptor.network_id(), BlockHeight::new(1), genesis.id,
            descriptor.timestamp() + 120, Hash32::new([9; 32]), Hash32::new([10; 32]),
            descriptor.initial_target(), 0,
        );
        let context = derive_header_context_v2(&store, &candidate, &descriptor, descriptor.timestamp() + 120).unwrap();
        assert_eq!(context.expected_network, descriptor.network_id());
        assert_eq!(context.expected_height, BlockHeight::new(1));
        assert_eq!(context.expected_parent, genesis.id);
        assert_eq!(context.expected_target, descriptor.initial_target());
        assert_eq!(context.median_time_past, descriptor.timestamp());
    }

    #[test]
    fn genesis_builder_binds_founder_coinbase_roots_and_descriptor() {
        let descriptor = GenesisDescriptorV2::new(
            NetworkId::new([1; 16]),
            1_800_000_000,
            horen_consensus::INITIAL_POW_TARGET,
            [4; 32],
            Hash32::new([5; 32]),
        );
        let founder_coinbase = CoinbaseTransaction::new(
            NetworkId::new([1; 16]),
            BlockHeight::new(0),
            vec![Hash32::new([5; 32])],
            vec![1, 2, 3, 4],
        ).unwrap();
        let built = build_genesis_v2(
            &descriptor,
            founder_coinbase.clone(),
            &AcceptCoinbase { expected: horen_consensus::FOUNDER_ALLOCATION },
        ).unwrap();

        assert_eq!(built.header.height(), BlockHeight::new(0));
        assert_eq!(built.header.nonce(), 0);
        assert_eq!(descriptor.encode().unwrap().as_slice(), &hex_array::<124>("020001000101010101010101010101010101010100d2496b00000000000100000000000000000000000000000000000000000000000000000000000004040404040404040404040404040404040404040404040404040404040404040505050505050505050505050505050505050505050505050505050505050505"));
        assert_eq!(descriptor.descriptor_commitment().unwrap().as_bytes(), &hex_array::<32>("d75acfe6d957426ab20538088604d84cc3edc879b3cdb4090e9bcf97e955e6f4"));
        assert_eq!(built.body.encode().unwrap().as_slice(), &hex_array::<78>("020044000000010001010101010101010101010101010101000000000000000001000400000005050505050505050505050505050505050505050505050505050505050505050102030400000000"));
        assert_eq!(built.header.encode().len(), 170);
        assert_eq!(built.header.transaction_root().as_bytes(), &hex_array::<32>("433f3197306da7365c83dc1d2d97f70cf74ca543b9992b1a1ec2723e859fc7ff"));
        assert_eq!(built.header.state_root(), built.state.state_commitment());
        let repeated = build_genesis_v2(
            &descriptor,
            founder_coinbase.clone(),
            &AcceptCoinbase { expected: horen_consensus::FOUNDER_ALLOCATION },
        ).unwrap();
        assert_eq!(built.header.encode(), repeated.header.encode());
        assert_eq!(built.body.encode().unwrap(), repeated.body.encode().unwrap());
        assert_eq!(built.id, repeated.id);
        assert_eq!(built.state.orchard_tree_size(), 1);
        assert_eq!(built.state.total_issued(), horen_consensus::FOUNDER_ALLOCATION);
        let (stored_genesis, genesis_changes) = built.into_storage_parts().unwrap();
        assert_eq!(stored_genesis.hash, built.id);
        assert_eq!(stored_genesis.cumulative_work, [0; 32]);
        assert!(!genesis_changes.is_empty());
        assert_eq!(built.id, horen_consensus::deterministic_genesis_id(
            &descriptor,
            &built.header,
            &built.body.encode().unwrap(),
            built.header.transaction_root(),
            built.header.state_root(),
        ).unwrap());
        assert_eq!(
            build_genesis_v2(&descriptor, founder_coinbase, &RejectCoinbase),
            Err(GenesisBuildV2Error::InvalidFounderProof)
        );
    }

    #[test]
    fn genesis_v2_issues_fixed_ten_percent_founder_allocation_without_vesting() {
        let descriptor = GenesisDescriptorV2::new(
            NetworkId::new([4; 16]),
            1_800_000_000,
            horen_consensus::INITIAL_POW_TARGET,
            [7; 32],
            Hash32::new([8; 32]),
        );
        let state = initialize_genesis_state_v2(&descriptor).unwrap();
        assert_eq!(state.total_issued(), horen_consensus::FOUNDER_ALLOCATION);
        assert!(state.contains_output_commitment(&Hash32::new([8; 32])));
        assert_eq!(state.state_commitment(), ChainState::from_storage_entries(
            state.storage_entries()
        ).unwrap().state_commitment());
    }

    #[test]
    fn genesis_state_creates_founder_allocation_once_and_binds_shielded_output() {
        let descriptor = genesis_descriptor(250);
        let state = initialize_genesis_state(&descriptor).unwrap();
        assert_eq!(state.total_issued(), Amount::from_units(250));
        assert!(state.contains_output_commitment(&Hash32::new([8; 32])));
        assert_eq!(
            initialize_genesis_state(&descriptor),
            Ok(state)
        );
    }

    #[test]
    fn zero_founder_regtest_genesis_starts_with_zero_issuance() {
        let state = initialize_genesis_state(&genesis_descriptor(0)).unwrap();
        assert_eq!(state.total_issued(), Amount::from_units(0));
        assert!(state.storage_entries().iter().all(|(key, _)| key.first() != Some(&0x02)));
    }

    #[test]
    fn header_context_is_derived_from_the_stored_parent_branch() {
        let directory = tempfile::tempdir().unwrap();
        let store = ChainStore::open(directory.path().join("context.redb")).unwrap();
        let genesis = genesis_descriptor(0);
        let network = genesis.network_id();
        let genesis_hash = Hash32::new([1; 32]);
        let genesis_header = BlockHeader::new(
            network,
            horen_primitives::BlockHeight::new(0),
            Hash32::new([0; 32]),
            genesis.timestamp(),
            Hash32::new([3; 32]),
            Hash32::new([4; 32]),
            genesis.initial_target(),
            0,
        );
        store.insert_block(
            &BlockRecord {
                hash: genesis_hash,
                parent: None,
                height: 0,
                cumulative_work: [1; 32],
                header: genesis_header.encode().to_vec(),
                body: Vec::new(),
            },
            &[],
        ).unwrap();

        let parent_hash = Hash32::new([2; 32]);
        let parent_header = BlockHeader::new(
            network,
            horen_primitives::BlockHeight::new(1),
            genesis_hash,
            genesis.timestamp() + 120,
            Hash32::new([5; 32]),
            Hash32::new([6; 32]),
            genesis.initial_target(),
            1,
        );
        store.insert_block(
            &BlockRecord {
                hash: parent_hash,
                parent: Some(genesis_hash),
                height: 1,
                cumulative_work: [2; 32],
                header: parent_header.encode().to_vec(),
                body: Vec::new(),
            },
            &[],
        ).unwrap();

        let candidate = BlockHeader::new(
            network,
            horen_primitives::BlockHeight::new(2),
            parent_hash,
            genesis.timestamp() + 240,
            Hash32::new([7; 32]),
            Hash32::new([8; 32]),
            genesis.initial_target(),
            2,
        );
        let context = derive_header_context(
            &store,
            &candidate,
            &genesis,
            genesis.timestamp() + 240,
        ).unwrap();

        assert_eq!(context.expected_network, network);
        assert_eq!(context.expected_height, horen_primitives::BlockHeight::new(2));
        assert_eq!(context.expected_parent, parent_hash);
        assert_eq!(context.expected_target, genesis.initial_target());
        assert_eq!(context.median_time_past, genesis.timestamp() + 120);
    }

    #[test]
    fn genesis_bound_validation_rejects_an_invalid_network_descriptor() {
        let invalid_genesis = GenesisDescriptor::new(
            NetworkId::new([0; 16]),
            1_800_000_000,
            PowTarget::new([0xff; 32]),
            [7; 32],
            monetary_parameters(),
            None,
            None,
        );
        let body = BlockBody::new(Vec::new()).unwrap();
        let result = validate_block_with_genesis(
            &header(&body, &ChainState::default()),
            &body,
            context(),
            720,
            &ChainState::default(),
            &invalid_genesis,
            &FixedPow,
            &AlwaysAccept,
            &RejectCoinbase,
        );
        assert_eq!(
            result,
            Err(BlockValidationError::GenesisDescriptor(
                GenesisDescriptorError::ZeroNetworkId
            ))
        );
    }

    #[test]
    fn monetary_validation_checks_hidden_coinbase_claim_and_branch_supply() {
        let network = NetworkId::new([4; 16]);
        let monetary = monetary_parameters();
        let mut parent = ChainState::default();
        parent.apply_issuance(Amount::from_units(100), monetary.maximum_supply).unwrap();

        let transaction = tx(1, 2);
        let coinbase = CoinbaseTransaction::new(
            network,
            BlockHeight::new(5),
            vec![Hash32::new([9; 32])],
            vec![1, 2, 3],
        ).unwrap();
        let body = BlockBody::new_with_coinbase(coinbase, vec![transaction.clone()]).unwrap();

        let mut resulting = parent.clone();
        resulting.apply_transaction(&transaction, network, BlockHeight::new(5), parent.orchard_anchor(), &AlwaysAccept).unwrap();
        resulting.apply_issuance(Amount::from_units(100), monetary.maximum_supply).unwrap();
        resulting.apply_coinbase_outputs(&[Hash32::new([9; 32])]).unwrap();
        let block_header = header(&body, &resulting);

        let validated = validate_block_with_monetary(
            &block_header,
            &body,
            context(),
            720,
            &parent,
            monetary,
            &FixedPow,
            &AlwaysAccept,
            &AcceptCoinbase { expected: Amount::from_units(107) },
        ).unwrap();

        assert_eq!(validated.resulting_state.total_issued(), Amount::from_units(200));
        assert_eq!(validated.total_fees, 7);
        assert_eq!(validated.state_root, block_header.state_root());
        assert_eq!(parent.total_issued(), Amount::from_units(100));
    }

    #[test]
    fn monetary_validation_rejects_bad_or_missing_coinbase_proofs_atomically() {
        let network = NetworkId::new([4; 16]);
        let monetary = monetary_parameters();
        let mut parent = ChainState::default();
        parent.apply_issuance(Amount::from_units(100), monetary.maximum_supply).unwrap();

        let coinbase = CoinbaseTransaction::new(
            network,
            BlockHeight::new(5),
            vec![Hash32::new([9; 32])],
            vec![1, 2, 3],
        ).unwrap();
        let body = BlockBody::new_with_coinbase(coinbase, vec![tx(1, 2)]).unwrap();
        let mut resulting = parent.clone();
        resulting.apply_transaction(&tx(1, 2), network, BlockHeight::new(5), ChainState::default().orchard_anchor(), &AlwaysAccept).unwrap();
        resulting.apply_issuance(Amount::from_units(100), monetary.maximum_supply).unwrap();
        resulting.apply_coinbase_outputs(&[Hash32::new([9; 32])]).unwrap();
        let block_header = header(&body, &resulting);

        assert_eq!(
            validate_block_with_monetary(
                &block_header, &body, context(), 720, &parent, monetary,
                &FixedPow, &AlwaysAccept, &RejectCoinbase,
            ),
            Err(BlockValidationError::InvalidCoinbaseProof)
        );
        assert_eq!(parent.total_issued(), Amount::from_units(100));
        assert!(!parent.contains_output_commitment(&Hash32::new([9; 32])));

        let no_coinbase = BlockBody::new(vec![tx(3, 4)]).unwrap();
        assert_eq!(
            validate_block_with_monetary(
                &block_header, &no_coinbase, context(), 720, &parent, monetary,
                &FixedPow, &AlwaysAccept, &AcceptCoinbase { expected: Amount::from_units(107) },
            ),
            Err(BlockValidationError::MissingCoinbase)
        );
    }

    #[test]
    fn valid_block_applies_transactions_without_mutating_parent_snapshot() {
        let parent = ChainState::default();
        let body = BlockBody::new(vec![tx(1, 2), tx(3, 4)]).unwrap();
        let mut resulting = parent.clone();
        for transaction in body.transactions() {
            resulting.apply_transaction(transaction, NetworkId::new([4; 16]),
                BlockHeight::new(5), ChainState::default().orchard_anchor(), &AlwaysAccept).unwrap();
        }
        let header = header(&body, &resulting);
        let validated = validate_block(&header, &body, context(), 720, &parent, &FixedPow, &AlwaysAccept).unwrap();
        assert_eq!(validated.total_fees, 14);
        assert_eq!(validated.resulting_state.state_commitment(), header.state_root());
    }

    #[test]
    fn block_fee_overflow_is_rejected_without_mutating_parent_state() {
        let network = NetworkId::new([4; 16]);
        let first = ShieldedTransaction::new(
            network, BlockHeight::new(5), Amount::from_units(u128::MAX),
            vec![Hash32::new([11; 32])], vec![Hash32::new([12; 32])], vec![1],
        ).unwrap();
        let second = ShieldedTransaction::new(
            network, BlockHeight::new(5), Amount::from_units(1),
            vec![Hash32::new([13; 32])], vec![Hash32::new([14; 32])], vec![1],
        ).unwrap();
        let parent = ChainState::default();
        let body = BlockBody::new(vec![first, second]).unwrap();
        let header = header(&body, &parent);
        assert_eq!(
            validate_block(&header, &body, context(), 720, &parent, &FixedPow, &AlwaysAccept),
            Err(BlockValidationError::Transaction(ApplyError::FeeOverflow))
        );
        assert!(!parent.contains_nullifier(&Hash32::new([11; 32])));
        assert!(!parent.contains_nullifier(&Hash32::new([13; 32])));
    }

    #[test]
    fn rejects_transaction_root_state_root_and_duplicate_spends() {
        let parent = ChainState::default();
        let body = BlockBody::new(vec![tx(1, 2)]).unwrap();
        let mut state = parent.clone();
        state.apply_transaction(&tx(1, 2), NetworkId::new([4; 16]),
            BlockHeight::new(5), ChainState::default().orchard_anchor(), &AlwaysAccept).unwrap();
        let valid = header(&body, &state);
        let bad_root = BlockHeader::new(
            NetworkId::new([4; 16]), BlockHeight::new(5), Hash32::new([3; 32]), 1_500,
            Hash32::new([9; 32]), valid.state_root(), PowTarget::new([0xff; 32]), 99,
        );
        assert_eq!(validate_block(&bad_root, &body, context(), 720, &parent, &FixedPow, &AlwaysAccept),
            Err(BlockValidationError::TransactionRootMismatch));

        let bad_state = BlockHeader::new(
            NetworkId::new([4; 16]), BlockHeight::new(5), Hash32::new([3; 32]), 1_500,
            valid.transaction_root(), Hash32::new([8; 32]), PowTarget::new([0xff; 32]), 99,
        );
        assert_eq!(validate_block(&bad_state, &body, context(), 720, &parent, &FixedPow, &AlwaysAccept),
            Err(BlockValidationError::StateRootMismatch));

        let duplicate = BlockBody::new(vec![tx(1, 2), tx(1, 3)]).unwrap();
        let mut duplicate_state = parent.clone();
        duplicate_state.apply_transaction(&tx(1, 2), NetworkId::new([4; 16]),
            BlockHeight::new(5), ChainState::default().orchard_anchor(), &AlwaysAccept).unwrap();
        let dup_header = header(&duplicate, &duplicate_state);
        assert!(matches!(validate_block(&dup_header, &duplicate, context(), 720, &parent, &FixedPow, &AlwaysAccept),
            Err(BlockValidationError::Transaction(_))));
    }

    #[test]
    fn validated_block_exports_deterministic_storage_delta() {
        let parent = ChainState::default();
        let body = BlockBody::new(vec![tx(1, 2)]).unwrap();
        let mut resulting = parent.clone();
        resulting.apply_transaction(&tx(1, 2), NetworkId::new([4; 16]),
            BlockHeight::new(5), ChainState::default().orchard_anchor(), &AlwaysAccept).unwrap();
        let header = header(&body, &resulting);
        let validated = validate_block(&header, &body, context(), 720, &parent, &FixedPow, &AlwaysAccept).unwrap();
        assert_eq!(validated.state_changes.len(), 4);
        let mut parent_work = [0; 32];
        parent_work[31] = 1;
        let (record, changes) = validated.into_storage_parts(
            &header, &body, Some(Hash32::new([3; 32])), parent_work,
        ).unwrap();
        let mut expected_work = [0; 32];
        expected_work[31] = 2;
        assert_eq!(record.hash, Hash32::new([0; 32]));
        assert_eq!(record.height, 5);
        assert_eq!(record.cumulative_work, expected_work);
        assert_eq!(record.parent, Some(Hash32::new([3; 32])));
        assert_eq!(changes.len(), 3);
    }

    #[test]
    fn storage_conversion_rejects_unvalidated_header_or_body_substitution() {
        let parent = ChainState::default();
        let body = BlockBody::new(vec![tx(1, 2)]).unwrap();
        let mut resulting = parent.clone();
        resulting.apply_transaction(&tx(1, 2), NetworkId::new([4; 16]),
            BlockHeight::new(5), ChainState::default().orchard_anchor(), &AlwaysAccept).unwrap();
        let header = header(&body, &resulting);
        let validated = validate_block(&header, &body, context(), 720, &parent, &FixedPow, &AlwaysAccept).unwrap();
        let changed_body = BlockBody::new(vec![tx(9, 8)]).unwrap();
        let mut parent_work = [0; 32];
        parent_work[31] = 1;
        assert_eq!(
            validated.into_storage_parts(&header, &changed_body, Some(Hash32::new([3; 32])), parent_work),
            Err(StorageBuildError::ValidatedBodyMismatch)
        );
    }

    #[test]
    fn tip_extension_uses_persisted_parent_work_and_state() {
        let dir = tempfile::tempdir().unwrap();
        let store = ChainStore::open(dir.path().join("chain.redb")).unwrap();
        let ids = [1u8, 2, 4, 5, 3];
        let mut parent = None;
        let mut parent_hash = Hash32::new([0; 32]);
        for (height, id) in ids.into_iter().enumerate() {
            let mut cumulative_work = [0u8; 32];
            cumulative_work[31] = (height + 1) as u8;
            let hash = Hash32::new([id; 32]);
            store.insert_block(&BlockRecord {
                hash,
                parent,
                height: height as u64,
                cumulative_work,
                header: vec![id],
                body: vec![],
            }, &[]).unwrap();
            parent = Some(hash);
            parent_hash = hash;
        }
        assert!(store.activate_tip(parent_hash).unwrap());

        let body = BlockBody::new(vec![tx(1, 2)]).unwrap();
        let mut expected_state = ChainState::default();
        expected_state.apply_transaction(
            &tx(1, 2), NetworkId::new([4; 16]), BlockHeight::new(5), ChainState::default().orchard_anchor(), &AlwaysAccept,
        ).unwrap();
        let header = header(&body, &expected_state);

        let hash = validate_and_store_tip_extension(
            &store, &header, &body, context(), 720, &FixedPow, &AlwaysAccept,
        ).unwrap();

        let tip = store.tip().unwrap().unwrap();
        assert_eq!(tip.hash, hash);
        assert_eq!(tip.height, 5);
        assert_eq!(tip.cumulative_work[31], 6);
    }

    #[test]
    fn side_branch_validation_uses_its_parent_state_and_reorgs_by_work() {
        let dir = tempfile::tempdir().unwrap();
        let store = ChainStore::open(dir.path().join("chain.redb")).unwrap();
        let genesis_hash = Hash32::new([42; 32]);
        let mut genesis_work = [0u8; 32];
        genesis_work[31] = 1;
        store.insert_block(&BlockRecord {
            hash: genesis_hash,
            parent: None,
            height: 0,
            cumulative_work: genesis_work,
            header: vec![0],
            body: vec![],
        }, &[]).unwrap();
        assert!(store.activate_tip(genesis_hash).unwrap());

        let body_a = BlockBody::new(vec![tx(1, 2)]).unwrap();
        let mut state_a = ChainState::default();
        state_a.apply_transaction(&tx(1, 2), NetworkId::new([4; 16]),
            BlockHeight::new(5), ChainState::default().orchard_anchor(), &AlwaysAccept).unwrap();
        let header_a = BlockHeader::new(
            NetworkId::new([4; 16]), BlockHeight::new(1), genesis_hash, 1_500,
            body_a.transaction_root().unwrap(), state_a.state_commitment(),
            PowTarget::new([0xff; 32]), 1,
        );
        let context_a = HeaderContext {
            expected_network: NetworkId::new([4; 16]),
            expected_height: BlockHeight::new(1),
            expected_parent: genesis_hash,
            expected_target: PowTarget::new([0xff; 32]),
            median_time_past: 1_400,
            adjusted_now: 1_500,
        };
        let a = validate_and_store_block(
            &store, &header_a, &body_a, context_a, 720, &FixedPow, &AlwaysAccept,
        ).unwrap();
        assert!(a.activated);

        // This competing block is validated against genesis, not branch A's
        // state. Its harder target gives it strictly more cumulative work.
        let body_b = BlockBody::new(vec![tx(3, 4)]).unwrap();
        let mut state_b = ChainState::default();
        state_b.apply_transaction(&tx(3, 4), NetworkId::new([4; 16]),
            BlockHeight::new(5), ChainState::default().orchard_anchor(), &AlwaysAccept).unwrap();
        let harder_target = PowTarget::new([0x7f; 32]);
        let header_b = BlockHeader::new(
            NetworkId::new([4; 16]), BlockHeight::new(1), genesis_hash, 1_500,
            body_b.transaction_root().unwrap(), state_b.state_commitment(),
            harder_target, 2,
        );
        let context_b = HeaderContext {
            expected_network: NetworkId::new([4; 16]),
            expected_height: BlockHeight::new(1),
            expected_parent: genesis_hash,
            expected_target: harder_target,
            median_time_past: 1_400,
            adjusted_now: 1_500,
        };
        let b = validate_and_store_block(
            &store, &header_b, &body_b, context_b, 720, &FixedPow, &AlwaysAccept,
        ).unwrap();
        assert!(b.activated);
        assert_eq!(store.tip().unwrap().unwrap().hash, b.hash);
        assert_eq!(store.canonical_hash(1).unwrap(), Some(b.hash));
        assert_eq!(store.state_entries_at(a.hash).unwrap(),
            state_a.storage_entries());
        assert_eq!(store.state_entries_at(b.hash).unwrap(),
            state_b.storage_entries());
    }

    #[test]
    fn invalid_tip_extension_does_not_change_canonical_tip() {
        let dir = tempfile::tempdir().unwrap();
        let store = ChainStore::open(dir.path().join("chain.redb")).unwrap();
        let ids = [1u8, 2, 4, 5, 3];
        let mut parent = None;
        let mut parent_hash = Hash32::new([0; 32]);
        for (height, id) in ids.into_iter().enumerate() {
            let mut cumulative_work = [0u8; 32];
            cumulative_work[31] = (height + 1) as u8;
            let hash = Hash32::new([id; 32]);
            store.insert_block(&BlockRecord {
                hash,
                parent,
                height: height as u64,
                cumulative_work,
                header: vec![id],
                body: vec![],
            }, &[]).unwrap();
            parent = Some(hash);
            parent_hash = hash;
        }
        store.activate_tip(parent_hash).unwrap();

        let body = BlockBody::new(vec![tx(1, 2)]).unwrap();
        let bad_header = BlockHeader::new(
            NetworkId::new([4; 16]), BlockHeight::new(5), parent_hash,
            1_500, Hash32::new([9; 32]), Hash32::new([8; 32]),
            PowTarget::new([0xff; 32]), 99,
        );
        assert!(validate_and_store_tip_extension(
            &store, &bad_header, &body, context(), 720, &FixedPow, &AlwaysAccept,
        ).is_err());
        assert_eq!(store.tip().unwrap().unwrap().hash, parent_hash);
    }

    #[test]
    fn invalid_proof_fails_without_mutating_parent_state() {
        struct Reject;
        impl ProofVerifier for Reject { fn verify(&self, _: &ShieldedTransaction, _: Hash32) -> bool { false } }
        let parent = ChainState::default();
        let body = BlockBody::new(vec![tx(1, 2)]).unwrap();
        let mut resulting = parent.clone();
        resulting.apply_transaction(&tx(1, 2), NetworkId::new([4; 16]),
            BlockHeight::new(5), ChainState::default().orchard_anchor(), &AlwaysAccept).unwrap();
        let header = header(&body, &resulting);
        assert_eq!(validate_block(&header, &body, context(), 720, &parent, &FixedPow, &Reject),
            Err(BlockValidationError::Transaction(ApplyError::InvalidProof)));
    }
    #[test]
    fn real_ironwood_private_transfer_verifies_anchor_fee_and_nullifier_replay() {
        let network = NetworkId::new([0x51; 16]);
        let amount = horen_consensus::FOUNDER_ALLOCATION;
        let prover = IronwoodProver::new();
        let mut rng = rand::rng();
        let (secret_key, pending_coinbase, founder_commitment) =
            create_local_testnet_founder(&prover, amount, &mut rng).unwrap();
        let descriptor = GenesisDescriptorV2::new(
            network,
            1_800_000_000,
            horen_consensus::INITIAL_POW_TARGET,
            [0x52; 32],
            founder_commitment,
        );
        let descriptor_commitment = descriptor.descriptor_commitment().unwrap();
        let founder_proof = prover.prove_prepared_coinbase(
            pending_coinbase,
            network,
            descriptor_commitment,
            BlockHeight::new(0),
            amount,
            &mut rng,
        ).unwrap();
        let founder_coinbase = CoinbaseTransaction::new(
            network, BlockHeight::new(0), vec![founder_commitment], founder_proof.clone(),
        ).unwrap();
        let verifier = IronwoodConsensusVerifier::new(&descriptor).unwrap();
        let genesis = build_genesis_v2(&descriptor, founder_coinbase, &verifier).unwrap();
        let mut state = genesis.state;
        drop(verifier);

        let fvk = testnet_full_viewing_key(secret_key).unwrap();
        let ivk = testnet_incoming_viewing_key(secret_key).unwrap();
        let decrypted = decrypt_ironwood_outputs(&founder_proof, &[ivk]).unwrap();
        assert_eq!(decrypted.len(), 1);
        let note = decrypted[0].note.clone();
        let recipient = decrypted[0].recipient;
        let note_nullifier = derive_note_nullifier(&note, &fvk);
        let note_position = state.note_position(&founder_commitment).unwrap();
        let witness = orchard_tree_witness(state.note_commitments(), note_position).unwrap();

        let fee = Amount::from_units(1_000);
        let output_amount = Amount::from_units(amount.units() - fee.units());
        let mut builder = new_ironwood_transaction_builder_at(state.orchard_anchor()).unwrap();
        builder.add_spend(fvk, note, witness).unwrap();
        builder.add_output(
            None,
            recipient,
            note_value_from_amount(output_amount).unwrap(),
            [0u8; 512],
        ).unwrap();

        let ask = testnet_spend_authorizing_key(secret_key).unwrap();
        let proof_bytes = prover.prove_transaction(
            builder,
            network,
            descriptor_commitment,
            BlockHeight::new(100),
            &[ask],
            &mut rng,
        ).unwrap().unwrap();
        let bundle = decode_ironwood_bundle(&proof_bytes).unwrap();
        let (nullifiers, outputs) = bundle_public_effects(&bundle);
        let expected_tree_size = 1 + outputs.len() as u64;
        assert!(nullifiers.contains(&note_nullifier));
        let transaction = ShieldedTransaction::new(
            network,
            BlockHeight::new(100),
            fee,
            nullifiers,
            outputs,
            proof_bytes,
        ).unwrap();

        let verifier = IronwoodConsensusVerifier::new(&descriptor).unwrap();
        let parent_anchor = state.orchard_anchor();
        let mut wrong_anchor_state = state.clone();
        assert_eq!(
            wrong_anchor_state.apply_transaction(
                &transaction, network, BlockHeight::new(1),
                Hash32::new([0x99; 32]), &verifier,
            ),
            Err(ApplyError::InvalidProof),
        );
        assert_eq!(wrong_anchor_state.state_commitment(), state.state_commitment());

        state.apply_transaction(
            &transaction, network, BlockHeight::new(1), parent_anchor, &verifier,
        ).unwrap();
        assert_eq!(state.orchard_tree_size(), expected_tree_size);
        assert!(state.contains_nullifier(&note_nullifier));
        assert_eq!(
            state.apply_transaction(
                &transaction, network, BlockHeight::new(2), parent_anchor, &verifier,
            ),
            Err(ApplyError::AlreadySpent),
        );
    }


}
