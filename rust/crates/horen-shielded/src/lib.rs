#![forbid(unsafe_code)]

//! HOREN's pinned Ironwood V3 verification adapter.
//!
//! This crate deliberately does not parse or hash HOREN transactions. The
//! caller must construct the HOREN-specific transaction sighash, including
//! network ID and genesis descriptor commitment, and pass it to this adapter.

use blake3::Hasher;
use horen_primitives::{Amount, BlockHeight, Hash32, NetworkId};
use incrementalmerkletree::{frontier::Frontier, Hashable, Level, Position};
use orchard::{
    bundle::{Authorization, Authorized, BatchError, BatchValidator, Bundle, BundleVersion, Flags, TxVersion},
    builder::{BuildError, Builder, BundleType, InProgress, Unproven, Unauthorized},
    circuit::{OrchardCircuitVersion, ProvingKey, VerifyingKey},
    keys::{FullViewingKey, IncomingViewingKey, Scope, SpendAuthorizingKey, SpendingKey},
    note::Note,
    address::Address,
    tree::{Anchor, MerkleHashOrchard, MerklePath},
    note::NoteVersion,
    value::NoteValue,
    ValuePool,
};
use zcash_primitives::transaction::components::orchard::{read_v6_bundle, write_v6_bundle};
use zcash_protocol::{consensus::BranchId, value::ZatBalance};

const TRANSACTION_SIGHASH_DOMAIN: &[u8] = b"HOREN_IRONWOOD_TX_SIGHASH_V1";
const COINBASE_SIGHASH_DOMAIN: &[u8] = b"HOREN_IRONWOOD_COINBASE_SIGHASH_V1";
pub const MAX_IRONWOOD_BUNDLE_BYTES: usize = 1_000_000;

pub const ORCHARD_TREE_DEPTH: u8 = 32;

/// Canonical serialization of the compact Orchard commitment-tree frontier.
/// It contains at most 32 field elements and is suitable for consensus state.
pub fn empty_orchard_frontier() -> Vec<u8> {
    vec![1, 0]
}

pub fn append_orchard_commitments(
    encoded_frontier: &[u8],
    commitments: &[Hash32],
) -> Result<Vec<u8>, OrchardTreeError> {
    let mut frontier = decode_orchard_frontier(encoded_frontier)?;
    for commitment in commitments {
        let leaf = Option::<orchard::tree::MerkleHashOrchard>::from(
            orchard::tree::MerkleHashOrchard::from_bytes(commitment.as_bytes()),
        ).ok_or(OrchardTreeError::InvalidCommitment)?;
        if frontier.tree_size() >= (1u64 << ORCHARD_TREE_DEPTH) {
            return Err(OrchardTreeError::TreeFull);
        }
        frontier.append(leaf);
    }
    Ok(encode_orchard_frontier(&frontier))
}

pub fn orchard_tree_root(encoded_frontier: &[u8]) -> Result<Hash32, OrchardTreeError> {
    let frontier = decode_orchard_frontier(encoded_frontier)?;
    Ok(Hash32::new(frontier.root().to_bytes()))
}

pub fn orchard_tree_size(encoded_frontier: &[u8]) -> Result<u64, OrchardTreeError> {
    Ok(decode_orchard_frontier(encoded_frontier)?.tree_size())
}

/// Construct an Orchard membership witness for an ordered note commitment.
/// This deliberately rebuilds from the full canonical leaf sequence; the
/// wallet may cache these paths, while consensus stores only the compact
/// frontier plus the ordered leaves needed to audit/reconstruct it.
pub fn orchard_tree_witness(
    commitments: &[Hash32],
    index: u64,
) -> Result<MerklePath, OrchardTreeError> {
    if index >= commitments.len() as u64 || index >= (1u64 << ORCHARD_TREE_DEPTH) {
        return Err(OrchardTreeError::InvalidWitnessIndex);
    }
    let mut level_nodes = commitments.iter().map(|commitment| {
        Option::<MerkleHashOrchard>::from(MerkleHashOrchard::from_bytes(commitment.as_bytes()))
            .ok_or(OrchardTreeError::InvalidCommitment)
    }).collect::<Result<Vec<_>, _>>()?;
    let mut position = index;
    let mut path = Vec::with_capacity(ORCHARD_TREE_DEPTH as usize);
    for level in 0..ORCHARD_TREE_DEPTH {
        let sibling_index = (position ^ 1) as usize;
        let sibling = level_nodes.get(sibling_index).cloned()
            .unwrap_or_else(|| MerkleHashOrchard::empty_root(Level::from(level)));
        path.push(sibling);
        let empty = MerkleHashOrchard::empty_root(Level::from(level));
        let mut parents = Vec::with_capacity((level_nodes.len() + 1) / 2);
        for pair in level_nodes.chunks(2) {
            let right = pair.get(1).unwrap_or(&empty);
            parents.push(MerkleHashOrchard::combine(Level::from(level), &pair[0], right));
        }
        level_nodes = parents;
        position >>= 1;
    }
    let incremental_path = incrementalmerkletree::MerklePath::<MerkleHashOrchard, ORCHARD_TREE_DEPTH>::from_parts(
        path, Position::from(index),
    ).map_err(|_| OrchardTreeError::InvalidWitnessIndex)?;
    Ok(incremental_path.into())
}

pub fn empty_orchard_anchor() -> Hash32 {
    orchard_tree_root(&empty_orchard_frontier())
        .expect("the canonical empty Orchard frontier is valid")
}

fn encode_orchard_frontier(
    frontier: &Frontier<orchard::tree::MerkleHashOrchard, ORCHARD_TREE_DEPTH>,
) -> Vec<u8> {
    let mut out = vec![1];
    match frontier.value() {
        None => out.push(0),
        Some(value) => {
            out.push(1);
            out.extend_from_slice(&u64::from(value.position()).to_le_bytes());
            out.extend_from_slice(&value.leaf().to_bytes());
            out.push(value.ommers().len() as u8);
            for ommer in value.ommers() {
                out.extend_from_slice(&ommer.to_bytes());
            }
        }
    }
    out
}

fn decode_orchard_frontier(
    bytes: &[u8],
) -> Result<Frontier<orchard::tree::MerkleHashOrchard, ORCHARD_TREE_DEPTH>, OrchardTreeError> {
    if bytes == [1, 0] {
        return Ok(Frontier::empty());
    }
    if bytes.len() < 43 || bytes[0] != 1 || bytes[1] != 1 {
        return Err(OrchardTreeError::InvalidFrontierEncoding);
    }
    let position = u64::from_le_bytes(bytes[2..10].try_into()
        .map_err(|_| OrchardTreeError::InvalidFrontierEncoding)?);
    let leaf_bytes: [u8; 32] = bytes[10..42].try_into()
        .map_err(|_| OrchardTreeError::InvalidFrontierEncoding)?;
    let leaf = Option::<orchard::tree::MerkleHashOrchard>::from(
        orchard::tree::MerkleHashOrchard::from_bytes(&leaf_bytes),
    ).ok_or(OrchardTreeError::InvalidFrontierEncoding)?;
    let count = bytes[42] as usize;
    if count > ORCHARD_TREE_DEPTH as usize
        || bytes.len() != 43usize.checked_add(count.checked_mul(32)
            .ok_or(OrchardTreeError::InvalidFrontierEncoding)?)
            .ok_or(OrchardTreeError::InvalidFrontierEncoding)?
    {
        return Err(OrchardTreeError::InvalidFrontierEncoding);
    }
    let mut ommers = Vec::with_capacity(count);
    for chunk in bytes[43..].chunks_exact(32) {
        let raw: [u8; 32] = chunk.try_into()
            .map_err(|_| OrchardTreeError::InvalidFrontierEncoding)?;
        let node = Option::<orchard::tree::MerkleHashOrchard>::from(
            orchard::tree::MerkleHashOrchard::from_bytes(&raw),
        ).ok_or(OrchardTreeError::InvalidFrontierEncoding)?;
        ommers.push(node);
    }
    let frontier = Frontier::from_parts(Position::from(position), leaf, ommers)
        .map_err(|_| OrchardTreeError::InvalidFrontierEncoding)?;
    if encode_orchard_frontier(&frontier) != bytes {
        return Err(OrchardTreeError::InvalidFrontierEncoding);
    }
    Ok(frontier)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OrchardTreeError {
    InvalidFrontierEncoding,
    InvalidCommitment,
    TreeFull,
    InvalidWitnessIndex,
}

/// The only shielded bundle version accepted for new HOREN funds.
pub const fn bundle_version() -> BundleVersion {
    BundleVersion::ironwood_v3()
}

/// The note plaintext version required by the selected bundle version.
pub fn note_version() -> NoteVersion {
    bundle_version().note_version()
}

/// The circuit version required for HOREN's new shielded bundles.
pub const fn circuit_version() -> OrchardCircuitVersion {
    OrchardCircuitVersion::PostNu6_3
}

/// Convert HOREN's wide atomic amount to an Ironwood note value.
/// The conversion is checked because Ironwood note values are u64.
pub fn note_value_from_amount(amount: Amount) -> Result<NoteValue, ShieldedVerifyError> {
    let value = u64::try_from(amount.units())
        .map_err(|_| ShieldedVerifyError::NoteValueOutOfRange)?;
    Ok(NoteValue::from_raw(value))
}

/// Convert a HOREN amount to the signed per-transaction value-balance domain.
/// This is narrower than both HOREN's u128 supply ledger and Ironwood's u64
/// individual note-value domain.
pub fn value_balance_from_amount(amount: Amount) -> Result<i64, ShieldedVerifyError> {
    i64::try_from(amount.units())
        .map_err(|_| ShieldedVerifyError::ValueBalanceOutOfRange)
}

/// Output-only flags for shielded miner coinbase bundles.
pub const fn coinbase_flags() -> Flags {
    Flags::SPENDS_DISABLED
}

/// Compute the HOREN-specific authorization digest for canonical transaction
/// effects. The caller must supply the complete canonical effects encoding,
/// including the shielded bundle commitment, nullifiers, outputs, fee fields,
/// and transaction version. Network and genesis context are always bound here.
pub fn transaction_sighash(
    network_id: NetworkId,
    genesis_descriptor_commitment: Hash32,
    expiry_height: BlockHeight,
    canonical_effects: &[u8],
) -> [u8; 32] {
    let mut hasher = Hasher::new();
    hasher.update(TRANSACTION_SIGHASH_DOMAIN);
    hasher.update(network_id.as_bytes());
    hasher.update(genesis_descriptor_commitment.as_bytes());
    hasher.update(&expiry_height.get().to_le_bytes());
    hasher.update(&(canonical_effects.len() as u64).to_le_bytes());
    hasher.update(canonical_effects);
    *hasher.finalize().as_bytes()
}

/// Decode the canonical Ironwood v6 bundle encoding used by HOREN transactions.
/// The v6 wire grammar is delegated to the pinned Zcash protocol codec; HOREN
/// selects only the Ironwood V3 pool and does not inherit Zcash consensus rules.
pub fn decode_ironwood_bundle(
    bytes: &[u8],
) -> Result<Bundle<Authorized, i64>, ShieldedVerifyError> {
    if bytes.is_empty() || bytes.len() > MAX_IRONWOOD_BUNDLE_BYTES {
        return Err(ShieldedVerifyError::InvalidBundleLength);
    }
    let mut remaining = bytes;
    let decoded = read_v6_bundle(&mut remaining, BranchId::Nu6_3, ValuePool::Ironwood)
        .map_err(|_| ShieldedVerifyError::MalformedBundle)?
        .ok_or(ShieldedVerifyError::EmptyBundle)?;
    if !remaining.is_empty() {
        return Err(ShieldedVerifyError::TrailingBundleBytes);
    }
    decoded
        .try_map_value_balance(|balance| Ok::<i64, core::convert::Infallible>(i64::from(balance)))
        .map_err(|_| ShieldedVerifyError::MalformedBundle)
}

/// Encode an authorized Ironwood V3 bundle using the canonical v6 component
/// codec. No HOREN-specific wrapper bytes are added inside this field.
pub fn encode_ironwood_bundle(
    bundle: &Bundle<Authorized, i64>,
) -> Result<Vec<u8>, ShieldedVerifyError> {
    if bundle.bundle_version() != bundle_version() {
        return Err(ShieldedVerifyError::WrongBundleVersion);
    }
    let value_balance = ZatBalance::from_i64(*bundle.value_balance())
        .map_err(|_| ShieldedVerifyError::ValueBalanceOutOfRange)?;
    let bundle = bundle.clone()
        .try_map_value_balance(|_| Ok::<ZatBalance, core::convert::Infallible>(value_balance))
        .map_err(|_| ShieldedVerifyError::ValueBalanceOutOfRange)?;
    let mut bytes = Vec::new();
    write_v6_bundle(Some(&bundle), &mut bytes)
        .map_err(|_| ShieldedVerifyError::BundleEncodingFailure)?;
    if bytes.len() > MAX_IRONWOOD_BUNDLE_BYTES {
        return Err(ShieldedVerifyError::InvalidBundleLength);
    }
    Ok(bytes)
}

/// Canonical, signature-independent HOREN effect bytes derived from the typed
/// Ironwood bundle. The bundle commitment binds all actions and value balance;
/// the anchor is added explicitly because v6 carries it in authorizing data.
pub fn canonical_bundle_effects<T: Authorization<Anchor = Anchor>>(
    bundle: &Bundle<T, i64>,
) -> Result<Vec<u8>, ShieldedVerifyError> {
    if bundle.bundle_version() != bundle_version() {
        return Err(ShieldedVerifyError::WrongBundleVersion);
    }
    let commitment: [u8; 32] = bundle
        .commitment(TxVersion::V6)
        .map_err(|_| ShieldedVerifyError::BundleCommitmentFailure)?
        .into();
    let mut effects = Vec::with_capacity(96);
    effects.extend_from_slice(b"HOREN_IRONWOOD_EFFECTS_V1");
    effects.extend_from_slice(&commitment);
    effects.extend_from_slice(&bundle.anchor().to_bytes());
    effects.extend_from_slice(&bundle.value_balance().to_le_bytes());
    Ok(effects)
}

/// Extract the ordered public nullifier and output-commitment lists. HOREN
/// requires the envelope lists to match these exactly, not merely as sets.
/// A note recovered by trial decryption of a canonical Ironwood bundle.
#[derive(Clone, Debug)]
pub struct DecryptedOutput {
    pub action_index: usize,
    pub note: Note,
    pub recipient: Address,
    pub memo: [u8; 512],
}

/// Trial-decrypt every action output for the supplied incoming viewing keys.
/// Unknown notes are omitted; malformed bundle encodings fail closed.
pub fn decrypt_ironwood_outputs(
    bundle_bytes: &[u8],
    incoming_viewing_keys: &[IncomingViewingKey],
) -> Result<Vec<DecryptedOutput>, ShieldedVerifyError> {
    let bundle = decode_ironwood_bundle(bundle_bytes)?;
    Ok(bundle.decrypt_outputs_with_keys(incoming_viewing_keys)
        .into_iter()
        .map(|(action_index, _ivk, note, recipient, memo)| DecryptedOutput {
            action_index, note, recipient, memo,
        })
        .collect())
}

/// Derive the canonical nullifier for a decrypted note using its full viewing
/// key. The caller must persist the nullifier and note position in its wallet.
pub fn derive_note_nullifier(note: &Note, full_viewing_key: &FullViewingKey) -> Hash32 {
    Hash32::new(note.nullifier(full_viewing_key).to_bytes())
}

/// Recover the full viewing key for a locally stored testnet spending key.
pub fn testnet_full_viewing_key(secret_key: [u8; 32]) -> Option<FullViewingKey> {
    Option::<SpendingKey>::from(SpendingKey::from_bytes(secret_key))
        .map(|spending_key| (&spending_key).into())
}

pub fn testnet_spend_authorizing_key(secret_key: [u8; 32]) -> Option<SpendAuthorizingKey> {
    Option::<SpendingKey>::from(SpendingKey::from_bytes(secret_key))
        .map(|spending_key| SpendAuthorizingKey::from(&spending_key))
}

pub fn testnet_incoming_viewing_key(secret_key: [u8; 32]) -> Option<IncomingViewingKey> {
    testnet_full_viewing_key(secret_key).map(|fvk| fvk.to_ivk(Scope::External))
}

pub fn bundle_public_effects(
    bundle: &Bundle<Authorized, i64>,
) -> (Vec<Hash32>, Vec<Hash32>) {
    let nullifiers = bundle.actions().iter()
        .map(|action| Hash32::new(action.nullifier().to_bytes()))
        .collect();
    let outputs = bundle.actions().iter()
        .map(|action| Hash32::new(action.cmx().to_bytes()))
        .collect();
    (nullifiers, outputs)
}

/// Coinbase authorization is bound to the exact height, network, genesis
/// descriptor, claim amount, and signature-independent bundle effects.
pub fn coinbase_sighash(
    network_id: NetworkId,
    genesis_descriptor_commitment: Hash32,
    height: BlockHeight,
    expected_claim: Amount,
    canonical_effects: &[u8],
) -> [u8; 32] {
    let mut hasher = Hasher::new();
    hasher.update(COINBASE_SIGHASH_DOMAIN);
    hasher.update(network_id.as_bytes());
    hasher.update(genesis_descriptor_commitment.as_bytes());
    hasher.update(&height.get().to_le_bytes());
    hasher.update(&expected_claim.units().to_le_bytes());
    hasher.update(&(canonical_effects.len() as u64).to_le_bytes());
    hasher.update(canonical_effects);
    *hasher.finalize().as_bytes()
}

/// Construct a privacy-preserving transactional Ironwood builder with the
/// protocol default two-action padding policy.
pub fn new_ironwood_transaction_builder(anchor: Anchor) -> Result<Builder, BuildError> {
    Builder::new(
        BundleType::Transactional { bundle_required: true, pad_to_minimum: None },
        bundle_version(),
        Flags::ENABLED,
        anchor,
    )
}

/// Construct a transactional builder at a canonical HOREN Orchard anchor.
pub fn new_ironwood_transaction_builder_at(anchor: Hash32) -> Result<Builder, ShieldedProverError> {
    let orchard_anchor = Option::<Anchor>::from(Anchor::from_bytes(*anchor.as_bytes()))
        .ok_or(ShieldedProverError::InvalidAnchor)?;
    new_ironwood_transaction_builder(orchard_anchor)
        .map_err(|error| ShieldedProverError::Build(format!("{error:?}")))
}

/// Construct the output-only Ironwood builder used for miner and Genesis
/// coinbase bundles. The caller must add at least one real output.
pub fn new_ironwood_coinbase_builder(anchor: Anchor) -> Result<Builder, BuildError> {
    Builder::new(BundleType::Coinbase, bundle_version(), coinbase_flags(), anchor)
}

/// Prepare a local-testnet miner coinbase output for an existing local-only
/// testnet spending key. The same key may be used for founder and miner notes.
pub fn prepare_local_testnet_coinbase_for_secret<R: rand::Rng>(
    prover: &IronwoodProver,
    secret_key: [u8; 32],
    amount: Amount,
    mut rng: R,
) -> Result<(PendingIronwoodCoinbase, Hash32), ShieldedProverError> {
    let fvk = testnet_full_viewing_key(secret_key)
        .ok_or(ShieldedProverError::InvalidLocalFounderKey)?;
    let address = fvk.address_at(0u32, Scope::External);
    let mut builder = new_ironwood_coinbase_builder(Anchor::empty_tree())
        .map_err(|error| ShieldedProverError::Build(format!("{error:?}")))?;
    builder.add_output(None, address, note_value_from_amount(amount)
        .map_err(ShieldedProverError::Verification)?, [0u8; 512])
        .map_err(|error| ShieldedProverError::Build(format!("{error:?}")))?;
    let pending = prover.prepare_coinbase(builder, &mut rng)?
        .ok_or(ShieldedProverError::InvalidCoinbaseBuilder)?;
    let outputs = pending.output_commitments();
    if outputs.len() != 1 {
        return Err(ShieldedProverError::InvalidCoinbaseBuilder);
    }
    Ok((pending, outputs[0]))
}

/// Generate a fresh local-only testnet founder key and prepare its real
/// Ironwood coinbase output. This must never be used for a public/mainnet
/// founder allocation; it intentionally creates a disposable test key.
pub fn create_local_testnet_founder<R: rand::Rng + rand::CryptoRng>(
    prover: &IronwoodProver,
    amount: Amount,
    mut rng: R,
) -> Result<([u8; 32], PendingIronwoodCoinbase, Hash32), ShieldedProverError> {
    let (secret_key, spending_key) = loop {
        let mut candidate = [0u8; 32];
        rng.fill(&mut candidate);
        if let Some(key) = Option::<SpendingKey>::from(SpendingKey::from_bytes(candidate)) {
            break (candidate, key);
        }
    };
    let viewing_key: FullViewingKey = (&spending_key).into();
    let address = viewing_key.address_at(0u32, Scope::External);
    let mut builder = new_ironwood_coinbase_builder(Anchor::empty_tree())
        .map_err(|error| ShieldedProverError::Build(format!("{error:?}")))?;
    builder.add_output(None, address, note_value_from_amount(amount)
        .map_err(ShieldedProverError::Verification)?, [0u8; 512])
        .map_err(|error| ShieldedProverError::Build(format!("{error:?}")))?;
    let pending = prover.prepare_coinbase(builder, &mut rng)?;
    let pending = pending.ok_or(ShieldedProverError::InvalidCoinbaseBuilder)?;
    let outputs = pending.output_commitments();
    if outputs.len() != 1 {
        return Err(ShieldedProverError::InvalidCoinbaseBuilder);
    }
    Ok((secret_key, pending, outputs[0]))
}

/// An output-only coinbase bundle after action construction but before
/// proof generation. This split lets Genesis derive the founder commitment
/// from the actual output action, place it in the descriptor, and only then
/// sign the descriptor-bound proof.
pub struct PendingIronwoodCoinbase {
    bundle: Bundle<InProgress<Unproven, Unauthorized>, i64>,
}

impl PendingIronwoodCoinbase {
    pub fn output_commitments(&self) -> Vec<Hash32> {
        self.bundle.actions().iter()
            .map(|action| Hash32::new(action.cmx().to_bytes()))
            .collect()
    }

    pub fn value_balance(&self) -> i64 {
        *self.bundle.value_balance()
    }
}

/// Cached Ironwood V3 proving key. Circuit setup is expensive; construct once
/// per wallet/miner process and reuse it.
pub struct IronwoodProver {
    proving_key: ProvingKey,
}

impl IronwoodProver {
    pub fn new() -> Self {
        Self { proving_key: ProvingKey::build(circuit_version()) }
    }

    /// Build the output-only coinbase actions without proving them yet.
    pub fn prepare_coinbase<R: rand::Rng>(
        &self,
        builder: Builder,
        mut rng: R,
    ) -> Result<Option<PendingIronwoodCoinbase>, ShieldedProverError> {
        let Some((bundle, _metadata)) = builder
            .build::<i64>(&mut rng)
            .map_err(|error| ShieldedProverError::Build(error.to_string()))?
        else {
            return Ok(None);
        };
        if bundle.flags().spends_enabled() || !bundle.flags().outputs_enabled() {
            return Err(ShieldedProverError::InvalidCoinbaseBuilder);
        }
        Ok(Some(PendingIronwoodCoinbase { bundle }))
    }

    /// Complete a prepared coinbase after its output commitment has been
    /// committed in the Genesis descriptor or block-height context.
    pub fn prove_prepared_coinbase<R: rand::Rng + rand::CryptoRng>(
        &self,
        pending: PendingIronwoodCoinbase,
        network_id: NetworkId,
        genesis_descriptor_commitment: Hash32,
        height: BlockHeight,
        expected_claim: Amount,
        mut rng: R,
    ) -> Result<Vec<u8>, ShieldedProverError> {
        if pending.value_balance() != -i64::try_from(expected_claim.units())
            .map_err(|_| ShieldedProverError::InvalidCoinbaseBuilder)?
        {
            return Err(ShieldedProverError::InvalidCoinbaseBuilder);
        }
        let effects = canonical_bundle_effects(&pending.bundle)
            .map_err(ShieldedProverError::Verification)?;
        let sighash = coinbase_sighash(
            network_id,
            genesis_descriptor_commitment,
            height,
            expected_claim,
            &effects,
        );
        let action_sighashes = vec![sighash; pending.bundle.actions().len()];
        let proved = pending.bundle
            .create_proof(&self.proving_key, &mut rng)
            .map_err(|error| ShieldedProverError::Build(error.to_string()))?;
        let authorized = proved
            .apply_signatures_with_sighashes(&mut rng, &action_sighashes, sighash, &[])
            .map_err(|error| ShieldedProverError::Build(error.to_string()))?;
        encode_ironwood_bundle(&authorized)
            .map_err(ShieldedProverError::Verification)
    }

    /// Build a real proof, sign every action and the binding key with the
    /// HOREN network-bound transaction sighash, then encode the canonical v6
    /// Ironwood bundle. The builder must contain valid spends, witnesses and outputs.
    /// Generate and authorize an output-only miner or Genesis coinbase bundle.
    /// The caller must pass the exact consensus claim and block height.
    pub fn prove_coinbase<R: rand::Rng + rand::CryptoRng>(
        &self,
        builder: Builder,
        network_id: NetworkId,
        genesis_descriptor_commitment: Hash32,
        height: BlockHeight,
        expected_claim: Amount,
        mut rng: R,
    ) -> Result<Option<Vec<u8>>, ShieldedProverError> {
        let Some((unproven, _metadata)) = builder
            .build::<i64>(&mut rng)
            .map_err(|error| ShieldedProverError::Build(error.to_string()))?
        else {
            return Ok(None);
        };
        let effects = canonical_bundle_effects(&unproven)
            .map_err(ShieldedProverError::Verification)?;
        let sighash = coinbase_sighash(
            network_id,
            genesis_descriptor_commitment,
            height,
            expected_claim,
            &effects,
        );
        let action_sighashes = vec![sighash; unproven.actions().len()];
        let proved = unproven
            .create_proof(&self.proving_key, &mut rng)
            .map_err(|error| ShieldedProverError::Build(error.to_string()))?;
        let authorized = proved
            .apply_signatures_with_sighashes(&mut rng, &action_sighashes, sighash, &[])
            .map_err(|error| ShieldedProverError::Build(error.to_string()))?;
        encode_ironwood_bundle(&authorized)
            .map(Some)
            .map_err(ShieldedProverError::Verification)
    }

    pub fn prove_transaction<R: rand::Rng + rand::CryptoRng>(
        &self,
        builder: Builder,
        network_id: NetworkId,
        genesis_descriptor_commitment: Hash32,
        expiry_height: BlockHeight,
        signing_keys: &[SpendAuthorizingKey],
        mut rng: R,
    ) -> Result<Option<Vec<u8>>, ShieldedProverError> {
        let Some((unproven, _metadata)) = builder
            .build::<i64>(&mut rng)
            .map_err(|error| ShieldedProverError::Build(error.to_string()))?
        else {
            return Ok(None);
        };
        let effects = canonical_bundle_effects(&unproven)
            .map_err(ShieldedProverError::Verification)?;
        let sighash = transaction_sighash(
            network_id,
            genesis_descriptor_commitment,
            expiry_height,
            &effects,
        );
        let action_sighashes = vec![sighash; unproven.actions().len()];
        let proved = unproven
            .create_proof(&self.proving_key, &mut rng)
            .map_err(|error| ShieldedProverError::Build(error.to_string()))?;
        let authorized = proved
            .apply_signatures_with_sighashes(
                &mut rng,
                &action_sighashes,
                sighash,
                signing_keys,
            )
            .map_err(|error| ShieldedProverError::Build(error.to_string()))?;
        encode_ironwood_bundle(&authorized)
            .map(Some)
            .map_err(ShieldedProverError::Verification)
    }
}

impl Default for IronwoodProver {
    fn default() -> Self { Self::new() }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ShieldedProverError {
    Build(String),
    Verification(ShieldedVerifyError),
    InvalidCoinbaseBuilder,
    InvalidAnchor,
    InvalidLocalFounderKey,
}

/// A long-lived verifier. Construct once and reuse the verifying key.
pub struct IronwoodVerifier {
    verifying_key: VerifyingKey,
}

#[allow(clippy::new_without_default)]
impl IronwoodVerifier {
    /// Build the canonical post-NU6.3 verifier key.
    ///
    /// The upstream key construction is deterministic for this circuit
    /// version. It is intentionally explicit; no insecure historical key is
    /// selected by a default.
    pub fn new() -> Self {
        Self {
            verifying_key: VerifyingKey::build(circuit_version()),
        }
    }

    pub fn verifying_key(&self) -> &VerifyingKey {
        &self.verifying_key
    }

    /// Verify a single authorized Ironwood V3 bundle.
    ///
    /// The supplied sighash must already commit to all HOREN transaction
    /// effects, authorization data, NetworkId, genesis descriptor commitment,
    /// and expiry context. This adapter cannot construct that HOREN digest.
    /// Verify a bundle while constructing the HOREN network-bound digest
    /// from canonical transaction effects.
    pub fn verify_bundle_for_context<R>(
        &self,
        bundle: &Bundle<Authorized, i64>,
        network_id: NetworkId,
        genesis_descriptor_commitment: Hash32,
        expiry_height: BlockHeight,
        canonical_effects: &[u8],
        rng: R,
    ) -> Result<(), ShieldedVerifyError>
    where
        R: rand::Rng + rand::CryptoRng,
    {
        let sighash = transaction_sighash(
            network_id,
            genesis_descriptor_commitment,
            expiry_height,
            canonical_effects,
        );
        self.verify_bundle(bundle, sighash, rng)
    }

    pub fn verify_bundle<R>(
        &self,
        bundle: &Bundle<Authorized, i64>,
        sighash: [u8; 32],
        rng: R,
    ) -> Result<(), ShieldedVerifyError>
    where
        R: rand::Rng + rand::CryptoRng,
    {
        let action_sighashes = vec![sighash; bundle.actions().len()];
        self.verify_bundle_with_sighashes(bundle, &action_sighashes, sighash, rng)
    }

    /// Verify an output-only Ironwood coinbase bundle against the exact
    /// subsidy-plus-fees claim, returning its shielded output commitments.
    ///
    /// Orchard's Action circuit proves the hidden output values sum to the
    /// bundle's value balance. Coinbase bundles use spends-disabled flags and
    /// a negative value balance because value is entering the shielded pool.
    pub fn verify_coinbase_bundle<R>(
        &self,
        bundle: &Bundle<Authorized, i64>,
        expected_claim: Amount,
        sighash: [u8; 32],
        rng: R,
    ) -> Result<Vec<Hash32>, ShieldedVerifyError>
    where
        R: rand::Rng + rand::CryptoRng,
    {
        if bundle.bundle_version() != bundle_version() {
            return Err(ShieldedVerifyError::WrongBundleVersion);
        }
        if bundle.flags().spends_enabled() {
            return Err(ShieldedVerifyError::CoinbaseSpendsEnabled);
        }
        if !bundle.flags().outputs_enabled() {
            return Err(ShieldedVerifyError::CoinbaseOutputsDisabled);
        }
        let claim = i64::try_from(expected_claim.units())
            .map_err(|_| ShieldedVerifyError::ValueOutOfRange)?;
        if *bundle.value_balance() != -claim {
            return Err(ShieldedVerifyError::CoinbaseValueBalanceMismatch);
        }
        self.verify_bundle(bundle, sighash, rng)?;
        Ok(bundle.actions().iter()
            .map(|action| Hash32::new(action.cmx().to_bytes()))
            .collect())
    }

    /// Verify an authorized bundle with one HOREN digest per Action and a
    /// separate binding-signature digest.
    pub fn verify_bundle_with_sighashes<R>(
        &self,
        bundle: &Bundle<Authorized, i64>,
        action_sighashes: &[[u8; 32]],
        binding_sighash: [u8; 32],
        rng: R,
    ) -> Result<(), ShieldedVerifyError>
    where
        R: rand::Rng + rand::CryptoRng,
    {
        if bundle.bundle_version() != bundle_version() {
            return Err(ShieldedVerifyError::WrongBundleVersion);
        }

        let mut validator = BatchValidator::new(&self.verifying_key);
        validator
            .add_bundle_with_sighashes(bundle, action_sighashes, binding_sighash)
            .map_err(map_batch_error)?;

        if validator.validate(rng) {
            Ok(())
        } else {
            Err(ShieldedVerifyError::InvalidProofOrSignature)
        }
    }
}

fn map_batch_error(error: BatchError) -> ShieldedVerifyError {
    match error {
        BatchError::RestrictionUnsupportedByKey => {
            ShieldedVerifyError::RestrictionUnsupportedByVerifier
        }
        BatchError::SighashCountMismatch { .. } => ShieldedVerifyError::SighashCountMismatch,
        _ => ShieldedVerifyError::InvalidProofOrSignature,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShieldedVerifyError {
    WrongBundleVersion,
    RestrictionUnsupportedByVerifier,
    SighashCountMismatch,
    InvalidProofOrSignature,
    CoinbaseSpendsEnabled,
    CoinbaseOutputsDisabled,
    CoinbaseValueBalanceMismatch,
    ValueOutOfRange,
    NoteValueOutOfRange,
    ValueBalanceOutOfRange,
    InvalidBundleLength,
    MalformedBundle,
    EmptyBundle,
    TrailingBundleBytes,
    BundleEncodingFailure,
    BundleCommitmentFailure,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_testnet_coinbase_can_be_scanned_with_its_incoming_viewing_key() {
        let amount = Amount::from_units(210_000_000_000_000);
        let network = NetworkId::new([0x33; 16]);
        let genesis_commitment = Hash32::new([0x44; 32]);
        let prover = IronwoodProver::new();
        let mut rng = rand::rng();
        let (secret_key, pending, _output) =
            create_local_testnet_founder(&prover, amount, &mut rng).unwrap();
        let proof = prover.prove_prepared_coinbase(
            pending, network, genesis_commitment, BlockHeight::new(0), amount, &mut rng,
        ).unwrap();
        let fvk = testnet_full_viewing_key(secret_key).unwrap();
        let ivk = fvk.to_ivk(Scope::External);
        let notes = decrypt_ironwood_outputs(&proof, &[ivk]).unwrap();
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].note.value(), NoteValue::from_raw(amount.units() as u64));
        let _nullifier = derive_note_nullifier(&notes[0].note, &fvk);
    }

    #[test]
    fn local_testnet_coinbase_proves_and_verifies_real_ironwood_value_conservation() {
        let amount = Amount::from_units(210_000_000_000_000);
        let network = NetworkId::new([0x31; 16]);
        let genesis_commitment = Hash32::new([0x42; 32]);
        let prover = IronwoodProver::new();
        let mut rng = rand::rng();
        let (_testnet_secret, pending, output) =
            create_local_testnet_founder(&prover, amount, &mut rng).unwrap();
        assert_eq!(pending.output_commitments(), vec![output]);
        assert_eq!(pending.value_balance(), -i64::try_from(amount.units()).unwrap());

        let proof_bytes = prover.prove_prepared_coinbase(
            pending, network, genesis_commitment, BlockHeight::new(0), amount, &mut rng,
        ).unwrap();
        let bundle = decode_ironwood_bundle(&proof_bytes).unwrap();
        assert_eq!(encode_ironwood_bundle(&bundle).unwrap(), proof_bytes);
        let (nullifiers, outputs) = bundle_public_effects(&bundle);
        assert!(nullifiers.len() == 1);
        assert_eq!(outputs, vec![output]);

        let effects = canonical_bundle_effects(&bundle).unwrap();
        let sighash = coinbase_sighash(
            network, genesis_commitment, BlockHeight::new(0), amount, &effects,
        );
        IronwoodVerifier::new()
            .verify_coinbase_bundle(&bundle, amount, sighash, &mut rng)
            .unwrap();
    }

    #[test]
    fn orchard_membership_witnesses_reconstruct_the_same_anchor() {
        let commitments = vec![
            Hash32::new([1; 32]),
            Hash32::new([2; 32]),
            Hash32::new([3; 32]),
            Hash32::new([4; 32]),
            Hash32::new([5; 32]),
        ];
        let frontier = append_orchard_commitments(&empty_orchard_frontier(), &commitments).unwrap();
        let expected_root = orchard_tree_root(&frontier).unwrap();
        for (index, commitment) in commitments.iter().enumerate() {
            let witness = orchard_tree_witness(&commitments, index as u64).unwrap();
            let leaf = Option::<orchard::note::ExtractedNoteCommitment>::from(
                orchard::note::ExtractedNoteCommitment::from_bytes(commitment.as_bytes()),
            ).unwrap();
            assert_eq!(witness.position(), index as u32);
            assert_eq!(witness.root(leaf).to_bytes().as_slice(), expected_root.as_bytes());
            assert!(orchard_tree_witness(&commitments, commitments.len() as u64).is_err());
        }
        assert_eq!(orchard_tree_root(&frontier).unwrap(), expected_root);
    }

    #[test]
    fn orchard_frontier_is_canonical_incremental_and_matches_empty_anchor() {
        let empty = empty_orchard_frontier();
        assert_eq!(orchard_tree_size(&empty).unwrap(), 0);
        assert_eq!(
            orchard_tree_root(&empty).unwrap().as_bytes(),
            &orchard::tree::Anchor::empty_tree().to_bytes(),
        );
        let first = Hash32::new([1; 32]);
        let second = Hash32::new([2; 32]);
        let one = append_orchard_commitments(&empty, &[first]).unwrap();
        let two = append_orchard_commitments(&one, &[second]).unwrap();
        assert_eq!(orchard_tree_size(&two).unwrap(), 2);
        assert_ne!(orchard_tree_root(&one).unwrap(), orchard_tree_root(&two).unwrap());
        assert_eq!(append_orchard_commitments(&empty, &[first, second]).unwrap(), two);
        let mut malformed = two.clone();
        malformed.push(0);
        assert_eq!(orchard_tree_root(&malformed), Err(OrchardTreeError::InvalidFrontierEncoding));
    }

    #[test]
    fn ironwood_bundle_decoder_fails_closed_on_empty_and_noncanonical_bytes() {
        assert!(matches!(decode_ironwood_bundle(&[]), Err(ShieldedVerifyError::InvalidBundleLength)));
        assert!(decode_ironwood_bundle(&[0u8; 64]).is_err());
        assert_eq!(MAX_IRONWOOD_BUNDLE_BYTES, 1_000_000);
    }

    #[test]
    fn only_ironwood_v3_is_selected_for_horen() {
        assert_eq!(bundle_version(), BundleVersion::ironwood_v3());
        assert_eq!(note_version(), NoteVersion::V3);
        assert_eq!(circuit_version(), OrchardCircuitVersion::PostNu6_3);
    }

    #[test]
    fn coinbase_flags_are_output_only_for_ironwood() {
        let flags = coinbase_flags();
        assert!(!flags.spends_enabled());
        assert!(flags.outputs_enabled());
    }

    #[test]
    fn transaction_sighash_binds_network_genesis_expiry_and_effects() {
        let network = NetworkId::new([1; 16]);
        let genesis = Hash32::new([2; 32]);
        let expiry = BlockHeight::new(500);
        let effects = [3, 4, 5, 6];
        let expected = transaction_sighash(network, genesis, expiry, &effects);

        assert_ne!(
            expected,
            transaction_sighash(NetworkId::new([9; 16]), genesis, expiry, &effects)
        );
        assert_ne!(
            expected,
            transaction_sighash(network, Hash32::new([9; 32]), expiry, &effects)
        );
        assert_ne!(
            expected,
            transaction_sighash(network, genesis, BlockHeight::new(501), &effects)
        );
        assert_ne!(
            expected,
            transaction_sighash(network, genesis, expiry, &[3, 4, 5, 7])
        );
    }

    #[test]
    fn amount_conversions_enforce_ironwood_ranges() {
        assert_eq!(
            note_value_from_amount(Amount::from_units(u128::from(u64::MAX)))
                .unwrap().inner(),
            u64::MAX
        );
        assert_eq!(
            note_value_from_amount(Amount::from_units(u128::from(u64::MAX) + 1)),
            Err(ShieldedVerifyError::NoteValueOutOfRange)
        );
        assert_eq!(
            value_balance_from_amount(Amount::from_units(u128::from(i64::MAX))),
            Ok(i64::MAX)
        );
        assert_eq!(
            value_balance_from_amount(Amount::from_units(u128::from(i64::MAX) + 1)),
            Err(ShieldedVerifyError::ValueBalanceOutOfRange)
        );
    }

    #[test]
    fn coinbase_flags_disable_spends_and_allow_outputs() {
        assert!(!coinbase_flags().spends_enabled());
        assert!(coinbase_flags().outputs_enabled());
    }
}
