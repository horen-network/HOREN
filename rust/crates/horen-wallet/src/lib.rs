#![forbid(unsafe_code)]

//! HOREN wallet core using Orchard ZIP-32 and BIP-39.
//!
//! The provisional coin type is TESTNET ONLY. It must not be used to promise
//! stable mainnet addresses until HOREN's registered coin type is fixed.
//! This crate does not write plaintext wallet files, export spending keys,
//! or invent an address prefix. Blocks passed to the scanner must already
//! have been accepted by HOREN's consensus validation pipeline.

use bip39::{Language, Mnemonic};
use horen_primitives::{Amount, BlockHeight, Hash32, NetworkId};
use horen_shielded::{
    bundle_public_effects, decode_ironwood_bundle, decrypt_ironwood_outputs, derive_note_nullifier,
    new_ironwood_transaction_builder_at, note_value_from_amount, orchard_tree_witness,
    DecryptedOutput, IronwoodProver,
};
use orchard::{
    address::Address,
    keys::{FullViewingKey, IncomingViewingKey, Scope, SpendAuthorizingKey, SpendingKey},
    note::Note,
    zip32::AccountId,
};
use horen_protocol::ShieldedTransaction;
use rand::Rng;
use slip39_core::{EncryptedSecret, GroupSpec, Share};
use chacha20poly1305::{aead::{Aead, KeyInit, Payload}, XChaCha20Poly1305, XNonce};
use argon2::{Algorithm, Argon2, Params, Version};
use zeroize::{Zeroize, Zeroizing};

/// Provisional ZIP-32 coin type for isolated development/test networks only.
pub const PROVISIONAL_TESTNET_COIN_TYPE: u32 = 1;
pub const DEFAULT_ACCOUNT: u32 = 0;
pub const WALLET_ENTROPY_BYTES: usize = 32;
pub const MAX_TRACKED_COMMITMENTS: u64 = 1u64 << 32;
pub const MAX_WALLET_JOURNAL_BLOCKS: u64 = 1_000_000;
pub const MAX_WALLET_CHECKPOINT_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_SLIP39_ITERATION_EXPONENT: u8 = 3;

pub struct Wallet {
    spending_key: SpendingKey,
    full_viewing_key: FullViewingKey,
    account: u32,
    coin_type: u32,
    backup_entropy: Zeroizing<[u8; WALLET_ENTROPY_BYTES]>,
}

impl core::fmt::Debug for Wallet {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Wallet")
            .field("account", &self.account)
            .field("coin_type", &self.coin_type)
            .field("secret_material", &"[REDACTED]")
            .finish()
    }
}

/// The mnemonic is returned once to the caller. Applications must not log it.
pub struct CreatedWallet {
    pub wallet: Wallet,
    pub mnemonic: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WalletError {
    InvalidMnemonic,
    InvalidCoinType,
    InvalidAccount,
    KeyDerivationFailed,
    InvalidChainTransition,
    CommitmentLimitExceeded,
    UnknownOrNonTipBlock,
    InvalidWitnessPosition,
    ShieldedScanFailed,
    InvalidCheckpoint,
    CheckpointTooLarge,
    WrongGenesis,
    CommitmentSequenceMismatch,
    Slip39GenerationFailed,
    InvalidSlip39Shares,
    UnsupportedSlip39Cost,
    InvalidSlip39SecretLength,
}

impl Wallet {
    /// Generate 256 bits of CSPRNG entropy and a 24-word English BIP-39 phrase.
    pub fn create_testnet() -> Result<CreatedWallet, WalletError> {
        let mut entropy = Zeroizing::new([0u8; WALLET_ENTROPY_BYTES]);
        rand::rng().fill(&mut entropy[..]);
        let mnemonic = Mnemonic::from_entropy_in(Language::English, &entropy[..])
            .map_err(|_| WalletError::InvalidMnemonic)?;
        let phrase = mnemonic.words().collect::<Vec<_>>().join(" ");
        let wallet = Self::from_mnemonic_object(
            &mnemonic, "", PROVISIONAL_TESTNET_COIN_TYPE, DEFAULT_ACCOUNT,
        )?;
        entropy.zeroize();
        Ok(CreatedWallet { wallet, mnemonic: phrase })
    }

    /// Restore from an English BIP-39 mnemonic and optional BIP-39 passphrase.
    pub fn restore_testnet(phrase: &str, passphrase: &str) -> Result<Self, WalletError> {
        let normalized_phrase = phrase.split_whitespace().collect::<Vec<_>>().join(" ");
        let mnemonic = Mnemonic::parse_in_normalized(Language::English, &normalized_phrase)
            .map_err(|_| WalletError::InvalidMnemonic)?;
        Self::from_mnemonic_object(
            &mnemonic, passphrase, PROVISIONAL_TESTNET_COIN_TYPE, DEFAULT_ACCOUNT,
        )
    }

    /// Restore a separate hardened account under the same seed.
    pub fn restore_account(
        phrase: &str,
        passphrase: &str,
        account: u32,
    ) -> Result<Self, WalletError> {
        if account >= (1 << 31) {
            return Err(WalletError::InvalidAccount);
        }
        let normalized_phrase = phrase.split_whitespace().collect::<Vec<_>>().join(" ");
        let mnemonic = Mnemonic::parse_in_normalized(Language::English, &normalized_phrase)
            .map_err(|_| WalletError::InvalidMnemonic)?;
        Self::from_mnemonic_object(
            &mnemonic, passphrase, PROVISIONAL_TESTNET_COIN_TYPE, account,
        )
    }

    fn from_mnemonic_object(
        mnemonic: &Mnemonic,
        passphrase: &str,
        coin_type: u32,
        account: u32,
    ) -> Result<Self, WalletError> {
        if coin_type >= (1 << 31) {
            return Err(WalletError::InvalidCoinType);
        }
        let entropy_bytes = Zeroizing::new(mnemonic.to_entropy());
        if entropy_bytes.len() != WALLET_ENTROPY_BYTES {
            return Err(WalletError::InvalidMnemonic);
        }
        let mut entropy = [0u8; WALLET_ENTROPY_BYTES];
        entropy.copy_from_slice(&entropy_bytes);
        let backup_entropy = Zeroizing::new(entropy);
        let mut seed = Zeroizing::new(mnemonic.to_seed(passphrase));
        let account_id = AccountId::try_from(account).map_err(|_| WalletError::InvalidAccount)?;
        let spending_key = SpendingKey::from_zip32_seed(&seed[..], coin_type, account_id)
            .map_err(|_| WalletError::KeyDerivationFailed)?;
        seed.zeroize();
        let full_viewing_key = FullViewingKey::from(&spending_key);
        Ok(Self { spending_key, full_viewing_key, account, coin_type, backup_entropy })
    }

    /// Create three standard SLIP-39 shares with a 2-of-3 threshold.
    /// The SLIP-39 passphrase is intentionally empty: a wrong passphrase is
    /// indistinguishable from a different valid secret in the standard.
    pub fn split_recovery_shares(&self) -> Result<Vec<String>, WalletError> {
        let groups = slip39_core::generate_mnemonics(
            1,
            &[GroupSpec::new(2, 3)],
            &self.backup_entropy[..],
            b"",
            true,
            1,
        ).map_err(|_| WalletError::Slip39GenerationFailed)?;
        let shares = groups.into_iter().next().ok_or(WalletError::Slip39GenerationFailed)?;
        if shares.len() != 3 {
            return Err(WalletError::Slip39GenerationFailed);
        }
        Ok(shares)
    }

    /// Restore a testnet wallet from any two of the three SLIP-39 shares.
    /// The optional BIP-39 passphrase must match the one used when the wallet
    /// was created. Compare the returned fingerprint with a separately stored
    /// fingerprint to detect a wrong BIP-39 passphrase.
    pub fn restore_from_recovery_shares(
        mnemonics: &[&str],
        bip39_passphrase: &str,
    ) -> Result<Self, WalletError> {
        Self::restore_from_recovery_shares_for_account(mnemonics, bip39_passphrase, DEFAULT_ACCOUNT)
    }

    pub fn restore_from_recovery_shares_for_account(
        mnemonics: &[&str],
        bip39_passphrase: &str,
        account: u32,
    ) -> Result<Self, WalletError> {
        if mnemonics.len() != 2 {
            return Err(WalletError::InvalidSlip39Shares);
        }
        let shares = mnemonics.iter()
            .map(|mnemonic| Share::from_mnemonic(mnemonic).map_err(|_| WalletError::InvalidSlip39Shares))
            .collect::<Result<Vec<_>, _>>()?;
        let headers: Vec<_> = shares.iter().map(Share::header).collect();
        let first = headers.first().ok_or(WalletError::InvalidSlip39Shares)?;
        if headers.iter().any(|header| {
            header.identifier != first.identifier
                || !header.extendable
                || header.iteration_exponent != first.iteration_exponent
                || header.group_index != 0
                || header.group_threshold != 1
                || header.group_count != 1
                || header.member_threshold != 2
                || header.member_index >= 3
        }) || headers[0].member_index == headers[1].member_index {
            return Err(WalletError::InvalidSlip39Shares);
        }
        if first.iteration_exponent > MAX_SLIP39_ITERATION_EXPONENT {
            return Err(WalletError::UnsupportedSlip39Cost);
        }
        let encrypted = EncryptedSecret::recover(&shares)
            .map_err(|_| WalletError::InvalidSlip39Shares)?;
        if encrypted.iteration_exponent() > MAX_SLIP39_ITERATION_EXPONENT {
            return Err(WalletError::UnsupportedSlip39Cost);
        }
        let entropy = encrypted.decrypt(b"");
        if entropy.len() != WALLET_ENTROPY_BYTES {
            return Err(WalletError::InvalidSlip39SecretLength);
        }
        let mnemonic = Mnemonic::from_entropy_in(Language::English, &entropy)
            .map_err(|_| WalletError::InvalidSlip39SecretLength)?;
        Self::from_mnemonic_object(
            &mnemonic,
            bip39_passphrase,
            PROVISIONAL_TESTNET_COIN_TYPE,
            account,
        )
    }

    /// Raw 43-byte Orchard receiver. This is not a bech32m display address.
    /// HOREN's address HRP and mainnet coin type must be frozen first.
    pub fn address_raw(&self, diversifier_index: u32, scope: Scope) -> [u8; 43] {
        self.full_viewing_key.address_at(diversifier_index, scope).to_raw_address_bytes()
    }

    pub fn incoming_viewing_keys(&self) -> [IncomingViewingKey; 2] {
        [
            self.full_viewing_key.to_ivk(Scope::External),
            self.full_viewing_key.to_ivk(Scope::Internal),
        ]
    }

    /// Public fingerprint; not an authentication secret or ownership proof.
    pub fn fingerprint(&self) -> [u8; 32] {
        *blake3::hash(&self.full_viewing_key.to_bytes()).as_bytes()
    }

    /// Expose the typed key only to trusted wallet/prover code.
    pub fn spending_key(&self) -> &SpendingKey { &self.spending_key }

    pub fn full_viewing_key(&self) -> &FullViewingKey { &self.full_viewing_key }

    pub const fn account(&self) -> u32 { self.account }

    pub const fn coin_type(&self) -> u32 { self.coin_type }

    /// Trial-decrypt every output in a canonical Ironwood bundle. The caller
    /// must validate the containing block/transaction against consensus first.
    pub fn scan_ironwood_bundle(
        &self,
        canonical_bundle: &[u8],
    ) -> Result<Vec<DiscoveredPayment>, WalletError> {
        let keys = self.incoming_viewing_keys();
        let outputs = decrypt_ironwood_outputs(canonical_bundle, &keys)
            .map_err(|_| WalletError::ShieldedScanFailed)?;
        Ok(outputs.into_iter().map(|output| self.discovered_payment(output)).collect())
    }

    /// Scan all shielded bundles in one already consensus-validated block,
    /// verify that their ordered output commitments exactly equal the block's
    /// canonical commitment list, then attach the block to the wallet journal.
    /// Returned note positions are global Orchard tree positions.
    pub fn scan_canonical_block(
        &self,
        tracker: &mut WalletChainTracker,
        parent: Hash32,
        block_hash: Hash32,
        height: u64,
        canonical_bundles: &[Vec<u8>],
        canonical_commitments: &[Hash32],
    ) -> Result<Vec<SpendableNote>, WalletError> {
        let mut derived_commitments = Vec::new();
        let mut discovered = Vec::new();
        for bundle_bytes in canonical_bundles {
            let bundle = decode_ironwood_bundle(bundle_bytes)
                .map_err(|_| WalletError::ShieldedScanFailed)?;
            let (_, outputs) = bundle_public_effects(&bundle);
            let block_offset = derived_commitments.len() as u64;
            for payment in self.scan_ironwood_bundle(bundle_bytes)? {
                let position = block_offset.checked_add(payment.action_index as u64)
                    .ok_or(WalletError::CommitmentLimitExceeded)?;
                if payment.action_index >= outputs.len() {
                    return Err(WalletError::CommitmentSequenceMismatch);
                }
                discovered.push(payment.into_spendable(position));
            }
            derived_commitments.extend(outputs);
        }
        if derived_commitments != canonical_commitments {
            return Err(WalletError::CommitmentSequenceMismatch);
        }
        tracker.attach_block(parent, block_hash, height, canonical_commitments)?;
        Ok(discovered)
    }

    fn discovered_payment(&self, output: DecryptedOutput) -> DiscoveredPayment {
        let nullifier = derive_note_nullifier(&output.note, &self.full_viewing_key);
        DiscoveredPayment {
            action_index: output.action_index,
            nullifier,
            note: output.note,
            recipient_raw: output.recipient.to_raw_address_bytes(),
            memo: output.memo,
        }
    }
}

/// A decrypted note owned by this wallet. Never log or persist this value in
/// plaintext; its note and memo are private wallet data.
pub struct DiscoveredPayment {
    pub action_index: usize,
    pub nullifier: Hash32,
    pub note: Note,
    pub recipient_raw: [u8; 43],
    pub memo: [u8; 512],
}

impl DiscoveredPayment {
    /// Convert a scanned note to a candidate spend. The position must come
    /// from the canonical output-commitment index, not the action index.
    pub fn into_spendable(self, position: u64) -> SpendableNote {
        SpendableNote { note: self.note, position }
    }
}

impl core::fmt::Debug for DiscoveredPayment {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("DiscoveredPayment")
            .field("action_index", &self.action_index)
            .field("nullifier", &self.nullifier)
            .field("note", &"[REDACTED]")
            .field("memo", &"[REDACTED]")
            .finish()
    }
}

#[derive(Clone, Debug)]
struct AppliedBlock {
    height: u64,
    hash: Hash32,
    parent: Hash32,
    previous_commitment_len: usize,
}

/// In-memory, branch-aware commitment journal. Persist this journal atomically
/// with wallet note records before claiming crash-safe witness recovery.
#[derive(Clone, Debug)]
pub struct WalletChainTracker {
    genesis_hash: Hash32,
    height: u64,
    tip: Hash32,
    commitments: Vec<Hash32>,
    journal: Vec<AppliedBlock>,
}

impl WalletChainTracker {
    /// Start at a consensus-verified Genesis block.
    pub fn from_genesis(genesis_hash: Hash32) -> Self {
        Self { genesis_hash, height: 0, tip: genesis_hash, commitments: Vec::new(), journal: Vec::new() }
    }

    /// Append commitments from the next validated canonical block, in exact
    /// transaction/output order. Reject gaps and wrong-parent attachments.
    pub fn attach_block(
        &mut self,
        parent: Hash32,
        hash: Hash32,
        height: u64,
        commitments: &[Hash32],
    ) -> Result<(), WalletError> {
        if parent != self.tip
            || hash == parent
            || self.journal.iter().any(|block| block.hash == hash)
            || height != self.height.checked_add(1).ok_or(WalletError::InvalidChainTransition)?
        {
            return Err(WalletError::InvalidChainTransition);
        }
        let next_len = self.commitments.len()
            .checked_add(commitments.len())
            .ok_or(WalletError::CommitmentLimitExceeded)?;
        if next_len as u64 > MAX_TRACKED_COMMITMENTS {
            return Err(WalletError::CommitmentLimitExceeded);
        }
        let previous_commitment_len = self.commitments.len();
        self.commitments.extend_from_slice(commitments);
        self.journal.push(AppliedBlock { height, hash, parent, previous_commitment_len });
        self.height = height;
        self.tip = hash;
        Ok(())
    }

    /// Roll back exactly the current tip. Repeat for deeper reorgs, then attach
    /// the winning branch. Non-tip rollback is rejected.
    pub fn detach_tip(&mut self, expected_tip: Hash32) -> Result<(), WalletError> {
        let block = self.journal.last().ok_or(WalletError::UnknownOrNonTipBlock)?;
        if block.hash != expected_tip || block.height != self.height {
            return Err(WalletError::UnknownOrNonTipBlock);
        }
        let block = self.journal.pop().ok_or(WalletError::UnknownOrNonTipBlock)?;
        self.commitments.truncate(block.previous_commitment_len);
        self.height = block.height - 1;
        self.tip = block.parent;
        Ok(())
    }

    pub fn encode_checkpoint(&self) -> Result<Vec<u8>, WalletError> {
        if self.height > MAX_WALLET_JOURNAL_BLOCKS
            || self.commitments.len() as u64 > MAX_TRACKED_COMMITMENTS
            || self.journal.len() as u64 != self.height
        {
            return Err(WalletError::CheckpointTooLarge);
        }
        let commitment_bytes = self.commitments.len().checked_mul(32)
            .ok_or(WalletError::CheckpointTooLarge)?;
        let journal_bytes = self.journal.len().checked_mul(80)
            .ok_or(WalletError::CheckpointTooLarge)?;
        let total = 97usize.checked_add(commitment_bytes)
            .and_then(|value| value.checked_add(journal_bytes))
            .ok_or(WalletError::CheckpointTooLarge)?;
        if total > MAX_WALLET_CHECKPOINT_BYTES {
            return Err(WalletError::CheckpointTooLarge);
        }
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(b"HRNWCP01");
        out.push(1);
        out.extend_from_slice(self.genesis_hash.as_bytes());
        out.extend_from_slice(&self.height.to_le_bytes());
        out.extend_from_slice(self.tip.as_bytes());
        out.extend_from_slice(&(self.commitments.len() as u64).to_le_bytes());
        out.extend_from_slice(&(self.journal.len() as u64).to_le_bytes());
        for commitment in &self.commitments {
            out.extend_from_slice(commitment.as_bytes());
        }
        for block in &self.journal {
            out.extend_from_slice(&block.height.to_le_bytes());
            out.extend_from_slice(block.hash.as_bytes());
            out.extend_from_slice(block.parent.as_bytes());
            out.extend_from_slice(&(block.previous_commitment_len as u64).to_le_bytes());
        }
        Ok(out)
    }

    pub fn decode_checkpoint(bytes: &[u8], expected_genesis: Hash32) -> Result<Self, WalletError> {
        if bytes.len() < 97 || bytes.len() > MAX_WALLET_CHECKPOINT_BYTES
            || &bytes[..8] != b"HRNWCP01" || bytes[8] != 1
        {
            return Err(WalletError::InvalidCheckpoint);
        }
        let mut cursor = 9usize;
        let genesis_hash = read_hash(bytes, &mut cursor)?;
        if genesis_hash != expected_genesis {
            return Err(WalletError::WrongGenesis);
        }
        let height = read_u64(bytes, &mut cursor)?;
        let tip = read_hash(bytes, &mut cursor)?;
        let commitment_count = read_u64(bytes, &mut cursor)?;
        let journal_count = read_u64(bytes, &mut cursor)?;
        if height > MAX_WALLET_JOURNAL_BLOCKS
            || journal_count != height
            || commitment_count > MAX_TRACKED_COMMITMENTS
            || commitment_count > (MAX_WALLET_CHECKPOINT_BYTES / 32) as u64
        {
            return Err(WalletError::CheckpointTooLarge);
        }
        let commitment_bytes = usize::try_from(commitment_count)
            .ok().and_then(|count| count.checked_mul(32))
            .ok_or(WalletError::CheckpointTooLarge)?;
        let journal_bytes = usize::try_from(journal_count)
            .ok().and_then(|count| count.checked_mul(80))
            .ok_or(WalletError::CheckpointTooLarge)?;
        let expected_len = 97usize.checked_add(commitment_bytes)
            .and_then(|value| value.checked_add(journal_bytes))
            .ok_or(WalletError::CheckpointTooLarge)?;
        if bytes.len() != expected_len {
            return Err(WalletError::InvalidCheckpoint);
        }

        let mut commitments = Vec::with_capacity(commitment_count as usize);
        for _ in 0..commitment_count {
            commitments.push(read_hash(bytes, &mut cursor)?);
        }
        let mut journal = Vec::with_capacity(journal_count as usize);
        let mut parent = genesis_hash;
        let mut previous_len = 0usize;
        let mut seen = std::collections::HashSet::with_capacity(journal_count as usize);
        for index in 0..journal_count {
            let block_height = read_u64(bytes, &mut cursor)?;
            let hash = read_hash(bytes, &mut cursor)?;
            let block_parent = read_hash(bytes, &mut cursor)?;
            let prior_len = usize::try_from(read_u64(bytes, &mut cursor)?)
                .map_err(|_| WalletError::InvalidCheckpoint)?;
            if block_height != index + 1
                || block_parent != parent
                || hash == block_parent
                || !seen.insert(hash)
                || prior_len < previous_len
                || prior_len > commitments.len()
                || (index == 0 && prior_len != 0)
            {
                return Err(WalletError::InvalidCheckpoint);
            }
            journal.push(AppliedBlock {
                height: block_height,
                hash,
                parent: block_parent,
                previous_commitment_len: prior_len,
            });
            parent = hash;
            previous_len = prior_len;
        }
        if cursor != bytes.len()
            || (height == 0 && tip != genesis_hash)
            || (height > 0 && journal.last().map(|block| block.hash) != Some(tip))
        {
            return Err(WalletError::InvalidCheckpoint);
        }
        Ok(Self { genesis_hash, height, tip, commitments, journal })
    }

    pub fn encrypted_checkpoint(&self, password: &str) -> Result<Vec<u8>, WalletStorageError> {
        let checkpoint = self.encode_checkpoint()
            .map_err(|_| WalletStorageError::InvalidCheckpoint)?;
        EncryptedWalletData::encrypt(&checkpoint, password)
    }

    pub fn restore_encrypted_checkpoint(
        blob: &[u8],
        password: &str,
        expected_genesis: Hash32,
    ) -> Result<Self, WalletStorageError> {
        let checkpoint = EncryptedWalletData::decrypt(blob, password)?;
        Self::decode_checkpoint(&checkpoint, expected_genesis).map_err(|error| match error {
            WalletError::WrongGenesis => WalletStorageError::WrongGenesis,
            _ => WalletStorageError::InvalidCheckpoint,
        })
    }

    pub fn commitment_at(&self, position: u64) -> Option<Hash32> {
        self.commitments.get(usize::try_from(position).ok()?).copied()
    }

    /// Return the root of the wallet's current canonical commitment sequence.
    pub fn orchard_anchor(&self) -> Result<Hash32, WalletError> {
        let frontier = horen_shielded::append_orchard_commitments(
            &horen_shielded::empty_orchard_frontier(),
            &self.commitments,
        ).map_err(|_| WalletError::InvalidWitnessPosition)?;
        horen_shielded::orchard_tree_root(&frontier)
            .map_err(|_| WalletError::InvalidWitnessPosition)
    }

    /// Rebuild a witness from the current canonical commitment sequence.
    pub fn witness(&self, position: u64) -> Result<orchard::tree::MerklePath, WalletError> {
        orchard_tree_witness(&self.commitments, position)
            .map_err(|_| WalletError::InvalidWitnessPosition)
    }

    pub const fn height(&self) -> u64 { self.height }

    pub const fn tip(&self) -> Hash32 { self.tip }

    pub fn commitment_count(&self) -> usize { self.commitments.len() }
}


/// A candidate note and its canonical Orchard tree position.
#[derive(Clone)]
pub struct SpendableNote {
    pub note: Note,
    pub position: u64,
}

/// A recipient receiver and amount. Memo is fixed-width to match Orchard.
#[derive(Clone)]
pub struct PaymentOutput {
    pub recipient_raw: [u8; 43],
    pub amount: Amount,
    pub memo: [u8; 512],
}

/// Local fee estimation policy. The default is aligned with the node mempool's
/// minimum one atomic unit per encoded byte, with a conservative per-action
/// size allowance. Nodes may require a higher fee; the mempool remains final.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FeePolicy {
    pub base_fee: Amount,
    pub minimum_fee_per_byte: u128,
    pub per_action_surcharge: u128,
    pub estimated_action_bytes: u64,
    pub fixed_overhead_bytes: u64,
    pub maximum_fee: Amount,
}

impl Default for FeePolicy {
    fn default() -> Self {
        Self {
            base_fee: Amount::from_units(0),
            minimum_fee_per_byte: 1,
            per_action_surcharge: 0,
            estimated_action_bytes: 4096,
            fixed_overhead_bytes: 2048,
            maximum_fee: Amount::from_units(u64::MAX as u128),
        }
    }
}

impl FeePolicy {
    pub fn estimate_fee(
        &self,
        input_count: usize,
        output_count: usize,
    ) -> Result<Amount, WalletTransactionError> {
        if input_count == 0 || output_count == 0
            || input_count > horen_protocol::MAX_NULLIFIERS
            || output_count > horen_protocol::MAX_OUTPUT_COMMITMENTS
            || self.estimated_action_bytes == 0
        {
            return Err(WalletTransactionError::InvalidFeePolicy);
        }
        let actions = input_count.max(output_count).max(2) as u128;
        let estimated_bytes = (self.fixed_overhead_bytes as u128)
            .checked_add(actions.checked_mul(self.estimated_action_bytes as u128)
                .ok_or(WalletTransactionError::FeeOverflow)?)
            .ok_or(WalletTransactionError::FeeOverflow)?;
        let byte_fee = estimated_bytes.checked_mul(self.minimum_fee_per_byte)
            .ok_or(WalletTransactionError::FeeOverflow)?;
        let action_fee = actions.checked_mul(self.per_action_surcharge)
            .ok_or(WalletTransactionError::FeeOverflow)?;
        let total = self.base_fee.units()
            .checked_add(byte_fee)
            .and_then(|value| value.checked_add(action_fee))
            .ok_or(WalletTransactionError::FeeOverflow)?;
        if total > self.maximum_fee.units() {
            return Err(WalletTransactionError::FeeCapExceeded);
        }
        Ok(Amount::from_units(total))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WalletTransactionError {
    NoOutputs,
    TooManyOutputs,
    TooManyInputs,
    InvalidRecipient,
    ZeroOutput,
    AmountOverflow,
    InsufficientFunds,
    DuplicateInput,
    CommitmentMismatch,
    FeeOutOfRange,
    ProofConstructionFailed,
    InvalidGeneratedTransaction,
    InvalidFeePolicy,
    FeeOverflow,
    FeeCapExceeded,
}

impl Wallet {
    /// Select spendable notes deterministically, construct a shielded
    /// transaction, generate the real Ironwood proof and authorize it with
    /// this wallet's ZIP-32 spending key. Candidate notes are checked against
    /// the current canonical commitment journal before use.
    pub fn build_transaction<R: rand::Rng + rand::CryptoRng>(
        &self,
        prover: &IronwoodProver,
        tracker: &WalletChainTracker,
        network_id: NetworkId,
        genesis_descriptor_commitment: Hash32,
        expiry_height: u64,
        fee: Amount,
        outputs: &[PaymentOutput],
        candidates: &[SpendableNote],
        change_index: u32,
        mut rng: R,
    ) -> Result<ShieldedTransaction, WalletTransactionError> {
        if outputs.is_empty() {
            return Err(WalletTransactionError::NoOutputs);
        }
        if outputs.len() > horen_protocol::MAX_OUTPUT_COMMITMENTS {
            return Err(WalletTransactionError::TooManyOutputs);
        }
        if fee.units() > i64::MAX as u128 {
            return Err(WalletTransactionError::FeeOutOfRange);
        }

        let mut output_total = 0u128;
        let mut decoded_outputs = Vec::with_capacity(outputs.len());
        for output in outputs {
            if output.amount.units() == 0 {
                return Err(WalletTransactionError::ZeroOutput);
            }
            output_total = output_total.checked_add(output.amount.units())
                .ok_or(WalletTransactionError::AmountOverflow)?;
            let address = Option::<Address>::from(Address::from_raw_address_bytes(&output.recipient_raw))
                .ok_or(WalletTransactionError::InvalidRecipient)?;
            let value = note_value_from_amount(output.amount)
                .map_err(|_| WalletTransactionError::AmountOverflow)?;
            decoded_outputs.push((address, value, output.memo));
        }
        let required = output_total.checked_add(fee.units())
            .ok_or(WalletTransactionError::AmountOverflow)?;

        let mut eligible = Vec::with_capacity(candidates.len());
        let mut seen_positions = std::collections::HashSet::with_capacity(candidates.len());
        for candidate in candidates {
            if !seen_positions.insert(candidate.position) {
                return Err(WalletTransactionError::DuplicateInput);
            }
            let commitment = candidate.note.commitment();
            let cmx: orchard::note::ExtractedNoteCommitment = commitment.into();
            let note_commitment = Hash32::new(cmx.to_bytes());
            if tracker.commitment_at(candidate.position) != Some(note_commitment) {
                return Err(WalletTransactionError::CommitmentMismatch);
            }
            let value = candidate.note.value().inner() as u128;
            if value > 0 {
                eligible.push((value, candidate.position, candidate.note.clone()));
            }
        }
        // Deterministic largest-first selection minimizes the number of
        // spends. The canonical position breaks ties reproducibly.
        eligible.sort_by(|left, right| right.0.cmp(&left.0).then_with(|| left.1.cmp(&right.1)));

        let mut selected = Vec::new();
        let mut selected_total = 0u128;
        for (value, position, note) in eligible {
            selected_total = selected_total.checked_add(value)
                .ok_or(WalletTransactionError::AmountOverflow)?;
            selected.push((position, note));
            if selected_total >= required {
                break;
            }
            if selected.len() >= horen_protocol::MAX_NULLIFIERS {
                return Err(WalletTransactionError::TooManyInputs);
            }
        }
        if selected_total < required {
            return Err(WalletTransactionError::InsufficientFunds);
        }
        if selected.len() > horen_protocol::MAX_NULLIFIERS {
            return Err(WalletTransactionError::TooManyInputs);
        }

        let anchor = tracker.orchard_anchor()
            .map_err(|_| WalletTransactionError::ProofConstructionFailed)?;
        let mut builder = new_ironwood_transaction_builder_at(anchor)
            .map_err(|_| WalletTransactionError::ProofConstructionFailed)?;
        let mut nullifiers = Vec::with_capacity(selected.len());
        let mut signing_keys = Vec::with_capacity(selected.len());
        for (position, note) in selected {
            let witness = tracker.witness(position)
                .map_err(|_| WalletTransactionError::ProofConstructionFailed)?;
            nullifiers.push(derive_note_nullifier(&note, &self.full_viewing_key));
            signing_keys.push(SpendAuthorizingKey::from(&self.spending_key));
            builder.add_spend(self.full_viewing_key.clone(), note, witness)
                .map_err(|_| WalletTransactionError::ProofConstructionFailed)?;
        }

        for (address, value, memo) in decoded_outputs {
            builder.add_output(None, address, value, memo)
                .map_err(|_| WalletTransactionError::ProofConstructionFailed)?;
        }

        let change = selected_total - required;
        if change > 0 {
            let change_amount = Amount::from_units(change);
            let change_value = note_value_from_amount(change_amount)
                .map_err(|_| WalletTransactionError::AmountOverflow)?;
            let change_address = self.full_viewing_key.address_at(change_index, Scope::Internal);
            builder.add_output(None, change_address, change_value, [0u8; 512])
                .map_err(|_| WalletTransactionError::ProofConstructionFailed)?;
        }

        let proof = prover.prove_transaction(
            builder,
            network_id,
            genesis_descriptor_commitment,
            BlockHeight::new(expiry_height),
            &signing_keys,
            &mut rng,
        ).map_err(|_| WalletTransactionError::ProofConstructionFailed)?
            .ok_or(WalletTransactionError::ProofConstructionFailed)?;
        let bundle = decode_ironwood_bundle(&proof)
            .map_err(|_| WalletTransactionError::InvalidGeneratedTransaction)?;
        let (proof_nullifiers, output_commitments) = bundle_public_effects(&bundle);
        if nullifiers.iter().any(|nullifier| !proof_nullifiers.contains(nullifier)) {
            return Err(WalletTransactionError::InvalidGeneratedTransaction);
        }
        ShieldedTransaction::new(
            network_id,
            BlockHeight::new(expiry_height),
            fee,
            proof_nullifiers,
            output_commitments,
            proof,
        ).map_err(|_| WalletTransactionError::InvalidGeneratedTransaction)
    }
}

pub struct EncryptedWalletData;

impl EncryptedWalletData {
    const MAGIC: &'static [u8; 8] = b"HRNWDB01";
    const VERSION: u8 = 1;
    const MEMORY_KIB: u32 = 65_536;
    const ITERATIONS: u32 = 3;
    const LANES: u32 = 1;
    const HEADER_LEN: usize = 58;

    fn derive_key(password: &str, salt: &[u8]) -> Result<Zeroizing<[u8; 32]>, WalletStorageError> {
        if password.is_empty() { return Err(WalletStorageError::EmptyPassword); }
        let params = Params::new(Self::MEMORY_KIB, Self::ITERATIONS, Self::LANES, Some(32))
            .map_err(|_| WalletStorageError::KdfFailure)?;
        let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
        let mut key = Zeroizing::new([0u8; 32]);
        argon2.hash_password_into(password.as_bytes(), salt, &mut key[..])
            .map_err(|_| WalletStorageError::KdfFailure)?;
        Ok(key)
    }

    pub fn encrypt(plaintext: &[u8], password: &str) -> Result<Vec<u8>, WalletStorageError> {
        if plaintext.len() > MAX_WALLET_CHECKPOINT_BYTES {
            return Err(WalletStorageError::PayloadTooLarge);
        }
        let mut salt = [0u8; 16];
        let mut nonce = [0u8; 24];
        rand::rng().fill(&mut salt);
        rand::rng().fill(&mut nonce);
        let key = Self::derive_key(password, &salt)?;
        let cipher = XChaCha20Poly1305::new_from_slice(&key[..])
            .map_err(|_| WalletStorageError::EncryptionFailure)?;
        let mut header = Vec::with_capacity(Self::HEADER_LEN);
        header.extend_from_slice(Self::MAGIC);
        header.push(Self::VERSION);
        header.extend_from_slice(&Self::MEMORY_KIB.to_le_bytes());
        header.extend_from_slice(&Self::ITERATIONS.to_le_bytes());
        header.push(Self::LANES as u8);
        header.extend_from_slice(&salt);
        header.extend_from_slice(&nonce);
        let ciphertext = cipher.encrypt(
            XNonce::from_slice(&nonce),
            Payload { msg: plaintext, aad: &header },
        ).map_err(|_| WalletStorageError::EncryptionFailure)?;
        header.extend_from_slice(&ciphertext);
        Ok(header)
    }

    pub fn decrypt(blob: &[u8], password: &str) -> Result<Vec<u8>, WalletStorageError> {
        if blob.len() < Self::HEADER_LEN + 16
            || blob.len() > Self::HEADER_LEN + MAX_WALLET_CHECKPOINT_BYTES + 16
            || &blob[..8] != Self::MAGIC
            || blob[8] != Self::VERSION
        {
            return Err(WalletStorageError::InvalidFormat);
        }
        let memory = u32::from_le_bytes(blob[9..13].try_into().map_err(|_| WalletStorageError::InvalidFormat)?);
        let iterations = u32::from_le_bytes(blob[13..17].try_into().map_err(|_| WalletStorageError::InvalidFormat)?);
        let lanes = blob[17] as u32;
        if memory != Self::MEMORY_KIB || iterations != Self::ITERATIONS || lanes != Self::LANES {
            return Err(WalletStorageError::UnsupportedKdfParameters);
        }
        let salt = &blob[18..34];
        let nonce = &blob[34..58];
        let key = Self::derive_key(password, salt)?;
        let cipher = XChaCha20Poly1305::new_from_slice(&key[..])
            .map_err(|_| WalletStorageError::DecryptionFailure)?;
        let plaintext = Zeroizing::new(cipher.decrypt(
            XNonce::from_slice(nonce),
            Payload { msg: &blob[Self::HEADER_LEN..], aad: &blob[..Self::HEADER_LEN] },
        ).map_err(|_| WalletStorageError::WrongPasswordOrCorrupt)?);
        Ok(plaintext.to_vec())
    }
}

/// Encrypted local backup of a BIP-39 phrase. The format uses Argon2id and
/// XChaCha20-Poly1305 with fixed, versioned KDF parameters and authenticated
/// header bytes. It stores no BIP-39 passphrase.
pub struct EncryptedMnemonic;

impl EncryptedMnemonic {
    const MAGIC: &'static [u8; 8] = b"HRNWLT01";
    const VERSION: u8 = 1;
    const MEMORY_KIB: u32 = 65_536;
    const ITERATIONS: u32 = 3;
    const LANES: u32 = 1;
    const SALT_LEN: usize = 16;
    const NONCE_LEN: usize = 24;
    const HEADER_LEN: usize = 8 + 1 + 4 + 4 + 1 + Self::SALT_LEN + Self::NONCE_LEN;
    const MAX_CIPHERTEXT_LEN: usize = 512;

    fn derive_key(password: &str, salt: &[u8]) -> Result<Zeroizing<[u8; 32]>, WalletStorageError> {
        if password.is_empty() {
            return Err(WalletStorageError::EmptyPassword);
        }
        let params = Params::new(Self::MEMORY_KIB, Self::ITERATIONS, Self::LANES, Some(32))
            .map_err(|_| WalletStorageError::KdfFailure)?;
        let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
        let mut key = Zeroizing::new([0u8; 32]);
        argon2.hash_password_into(password.as_bytes(), salt, &mut key[..])
            .map_err(|_| WalletStorageError::KdfFailure)?;
        Ok(key)
    }

    pub fn encrypt(phrase: &str, password: &str) -> Result<Vec<u8>, WalletStorageError> {
        let normalized = phrase.split_whitespace().collect::<Vec<_>>().join(" ");
        Mnemonic::parse_in_normalized(Language::English, &normalized)
            .map_err(|_| WalletStorageError::InvalidMnemonic)?;
        if normalized.len() > Self::MAX_CIPHERTEXT_LEN - 16 {
            return Err(WalletStorageError::InvalidMnemonic);
        }
        let mut salt = [0u8; Self::SALT_LEN];
        let mut nonce = [0u8; Self::NONCE_LEN];
        rand::rng().fill(&mut salt);
        rand::rng().fill(&mut nonce);
        let key = Self::derive_key(password, &salt)?;
        let cipher = XChaCha20Poly1305::new_from_slice(&key[..])
            .map_err(|_| WalletStorageError::EncryptionFailure)?;
        let mut header = Vec::with_capacity(Self::HEADER_LEN);
        header.extend_from_slice(Self::MAGIC);
        header.push(Self::VERSION);
        header.extend_from_slice(&Self::MEMORY_KIB.to_le_bytes());
        header.extend_from_slice(&Self::ITERATIONS.to_le_bytes());
        header.push(Self::LANES as u8);
        header.extend_from_slice(&salt);
        header.extend_from_slice(&nonce);
        let plaintext = Zeroizing::new(normalized.into_bytes());
        let ciphertext = cipher.encrypt(
            XNonce::from_slice(&nonce),
            Payload { msg: &plaintext, aad: &header },
        ).map_err(|_| WalletStorageError::EncryptionFailure)?;
        header.extend_from_slice(&ciphertext);
        Ok(header)
    }

    pub fn decrypt(blob: &[u8], password: &str) -> Result<String, WalletStorageError> {
        if blob.len() < Self::HEADER_LEN + 16
            || blob.len() > Self::HEADER_LEN + Self::MAX_CIPHERTEXT_LEN
            || &blob[..8] != Self::MAGIC
            || blob[8] != Self::VERSION
        {
            return Err(WalletStorageError::InvalidFormat);
        }
        let memory = u32::from_le_bytes(blob[9..13].try_into().map_err(|_| WalletStorageError::InvalidFormat)?);
        let iterations = u32::from_le_bytes(blob[13..17].try_into().map_err(|_| WalletStorageError::InvalidFormat)?);
        let lanes = blob[17] as u32;
        if memory != Self::MEMORY_KIB || iterations != Self::ITERATIONS || lanes != Self::LANES {
            return Err(WalletStorageError::UnsupportedKdfParameters);
        }
        let salt_start = 18;
        let nonce_start = salt_start + Self::SALT_LEN;
        let cipher_start = Self::HEADER_LEN;
        let salt = &blob[salt_start..nonce_start];
        let nonce = &blob[nonce_start..cipher_start];
        let key = Self::derive_key(password, salt)?;
        let cipher = XChaCha20Poly1305::new_from_slice(&key[..])
            .map_err(|_| WalletStorageError::DecryptionFailure)?;
        let plaintext = Zeroizing::new(cipher.decrypt(
            XNonce::from_slice(nonce),
            Payload { msg: &blob[cipher_start..], aad: &blob[..cipher_start] },
        ).map_err(|_| WalletStorageError::WrongPasswordOrCorrupt)?);
        let phrase = String::from_utf8(plaintext.to_vec())
            .map_err(|_| WalletStorageError::InvalidMnemonic)?;
        let normalized = phrase.split_whitespace().collect::<Vec<_>>().join(" ");
        Mnemonic::parse_in_normalized(Language::English, &normalized)
            .map_err(|_| WalletStorageError::InvalidMnemonic)?;
        Ok(normalized)
    }
}

fn read_u64(bytes: &[u8], cursor: &mut usize) -> Result<u64, WalletError> {
    let end = (*cursor).checked_add(8).ok_or(WalletError::InvalidCheckpoint)?;
    let value = bytes.get(*cursor..end).ok_or(WalletError::InvalidCheckpoint)?;
    *cursor = end;
    Ok(u64::from_le_bytes(value.try_into().map_err(|_| WalletError::InvalidCheckpoint)?))
}

fn read_hash(bytes: &[u8], cursor: &mut usize) -> Result<Hash32, WalletError> {
    let end = (*cursor).checked_add(32).ok_or(WalletError::InvalidCheckpoint)?;
    let value = bytes.get(*cursor..end).ok_or(WalletError::InvalidCheckpoint)?;
    *cursor = end;
    Ok(Hash32::new(value.try_into().map_err(|_| WalletError::InvalidCheckpoint)?))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WalletStorageError {
    EmptyPassword,
    InvalidMnemonic,
    InvalidFormat,
    UnsupportedKdfParameters,
    KdfFailure,
    EncryptionFailure,
    DecryptionFailure,
    WrongPasswordOrCorrupt,
    PayloadTooLarge,
    InvalidCheckpoint,
    WrongGenesis,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fee_policy_estimates_bounded_fee_from_input_and_output_counts() {
        let policy = FeePolicy::default();
        let fee_two_actions = policy.estimate_fee(1, 1).unwrap();
        let fee_many_actions = policy.estimate_fee(4, 3).unwrap();
        assert_eq!(fee_two_actions.units(), 10_240);
        assert_eq!(fee_many_actions.units(), 18_432);
        assert!(fee_many_actions > fee_two_actions);
        let capped = FeePolicy { maximum_fee: Amount::from_units(1), ..policy };
        assert_eq!(capped.estimate_fee(1, 1), Err(WalletTransactionError::FeeCapExceeded));
    }

    #[test]
    fn slip39_two_of_three_restores_the_same_wallet_and_rejects_bad_share_sets() {
        let entropy = [42u8; WALLET_ENTROPY_BYTES];
        let mnemonic = Mnemonic::from_entropy_in(Language::English, &entropy).unwrap();
        let wallet = Wallet::from_mnemonic_object(
            &mnemonic, "wallet-passphrase", PROVISIONAL_TESTNET_COIN_TYPE, DEFAULT_ACCOUNT,
        ).unwrap();
        let shares = wallet.split_recovery_shares().unwrap();
        assert_eq!(shares.len(), 3);
        let restored_a = Wallet::restore_from_recovery_shares(
            &[&shares[0], &shares[1]], "wallet-passphrase",
        ).unwrap();
        let restored_b = Wallet::restore_from_recovery_shares(
            &[&shares[0], &shares[2]], "wallet-passphrase",
        ).unwrap();
        assert_eq!(restored_a.fingerprint(), wallet.fingerprint());
        assert_eq!(restored_b.fingerprint(), wallet.fingerprint());
        let account_one = Wallet::restore_account(
            &mnemonic.words().collect::<Vec<_>>().join(" "),
            "wallet-passphrase",
            1,
        ).unwrap();
        let recovered_account_one = Wallet::restore_from_recovery_shares_for_account(
            &[&shares[0], &shares[1]], "wallet-passphrase", 1,
        ).unwrap();
        assert_eq!(recovered_account_one.fingerprint(), account_one.fingerprint());
        assert_eq!(
            Wallet::restore_from_recovery_shares(&[&shares[0]], "wallet-passphrase").err(),
            Some(WalletError::InvalidSlip39Shares)
        );
        assert_eq!(
            Wallet::restore_from_recovery_shares(
                &[&shares[0], &shares[0]], "wallet-passphrase",
            ).err(),
            Some(WalletError::InvalidSlip39Shares)
        );
    }

    #[test]
    fn bip39_restore_reproduces_zip32_wallet_and_address() {
        let mnemonic = Mnemonic::from_entropy_in(Language::English, &[0u8; 32]).unwrap();
        let phrase = mnemonic.words().collect::<Vec<_>>().join(" ");
        let first = Wallet::restore_testnet(&phrase, "").unwrap();
        let restored = Wallet::restore_testnet(&phrase, "").unwrap();
        assert_eq!(first.fingerprint(), restored.fingerprint());
        assert_eq!(first.address_raw(0, Scope::External), restored.address_raw(0, Scope::External));
        assert_eq!(first.address_raw(0, Scope::External).len(), 43);
    }

    #[test]
    fn passphrase_and_account_separate_key_domains() {
        let mnemonic = Mnemonic::from_entropy_in(Language::English, &[7u8; 32]).unwrap();
        let phrase = mnemonic.words().collect::<Vec<_>>().join(" ");
        let base = Wallet::restore_testnet(&phrase, "").unwrap();
        let protected = Wallet::restore_testnet(&phrase, "correct horse battery staple").unwrap();
        let account_one = Wallet::restore_account(&phrase, "", 1).unwrap();
        assert_ne!(base.fingerprint(), protected.fingerprint());
        assert_ne!(base.fingerprint(), account_one.fingerprint());
    }

    #[test]
    fn malformed_mnemonic_and_out_of_range_account_are_rejected() {
        assert!(matches!(Wallet::restore_testnet("not a valid phrase", ""), Err(WalletError::InvalidMnemonic)));
        let mnemonic = Mnemonic::from_entropy_in(Language::English, &[9u8; 32]).unwrap();
        let phrase = mnemonic.words().collect::<Vec<_>>().join(" ");
        assert_eq!(Wallet::restore_account(&phrase, "", 1 << 31).err(), Some(WalletError::InvalidAccount));
    }

    #[test]
    fn encrypted_checkpoint_survives_restore_and_reorg() {
        let genesis = Hash32::new([0; 32]);
        let one = Hash32::new([1; 32]);
        let two = Hash32::new([2; 32]);
        let mut tracker = WalletChainTracker::from_genesis(genesis);
        tracker.attach_block(genesis, one, 1, &[Hash32::new([3; 32])]).unwrap();
        tracker.attach_block(one, two, 2, &[Hash32::new([4; 32])]).unwrap();
        let blob = tracker.encrypted_checkpoint("wallet passphrase").unwrap();
        let mut restored = WalletChainTracker::restore_encrypted_checkpoint(
            &blob, "wallet passphrase", genesis,
        ).unwrap();
        assert_eq!(restored.height(), 2);
        assert_eq!(restored.tip(), two);
        assert_eq!(restored.commitment_count(), 2);
        restored.detach_tip(two).unwrap();
        assert_eq!(restored.tip(), one);
        assert_eq!(restored.commitment_count(), 1);
        assert_eq!(
            WalletChainTracker::restore_encrypted_checkpoint(&blob, "wrong", genesis).err(),
            Some(WalletStorageError::WrongPasswordOrCorrupt)
        );
        assert_eq!(
            WalletChainTracker::restore_encrypted_checkpoint(&blob, "wallet passphrase", Hash32::new([9; 32])).err(),
            Some(WalletStorageError::WrongGenesis)
        );
    }

    #[test]
    fn encrypted_mnemonic_round_trips_and_rejects_wrong_password_or_tampering() {
        let mnemonic = Mnemonic::from_entropy_in(Language::English, &[11u8; 32]).unwrap();
        let phrase = mnemonic.words().collect::<Vec<_>>().join(" ");
        let encrypted = EncryptedMnemonic::encrypt(&phrase, "strong local wallet password").unwrap();
        assert_ne!(encrypted, phrase.as_bytes());
        assert_eq!(
            EncryptedMnemonic::decrypt(&encrypted, "strong local wallet password").unwrap(),
            phrase
        );
        assert_eq!(
            EncryptedMnemonic::decrypt(&encrypted, "incorrect password"),
            Err(WalletStorageError::WrongPasswordOrCorrupt)
        );
        let mut tampered = encrypted;
        let last = tampered.len() - 1;
        tampered[last] ^= 1;
        assert_eq!(
            EncryptedMnemonic::decrypt(&tampered, "strong local wallet password"),
            Err(WalletStorageError::WrongPasswordOrCorrupt)
        );
    }

    #[test]
    fn chain_tracker_rejects_wrong_parent_and_rolls_back_tip_only() {
        let genesis = Hash32::new([0; 32]);
        let block_one = Hash32::new([1; 32]);
        let block_two = Hash32::new([2; 32]);
        let mut tracker = WalletChainTracker::from_genesis(genesis);
        let commitments = [Hash32::new([3; 32]), Hash32::new([4; 32])];
        tracker.attach_block(genesis, block_one, 1, &commitments).unwrap();
        assert_eq!(tracker.commitment_count(), 2);
        assert_eq!(tracker.attach_block(genesis, block_two, 2, &[]), Err(WalletError::InvalidChainTransition));
        tracker.detach_tip(block_one).unwrap();
        assert_eq!(tracker.height(), 0);
        assert_eq!(tracker.tip(), genesis);
        assert_eq!(tracker.commitment_count(), 0);
        assert_eq!(tracker.detach_tip(block_one), Err(WalletError::UnknownOrNonTipBlock));
    }
}
