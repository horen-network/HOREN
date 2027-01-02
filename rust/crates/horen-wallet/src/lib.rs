#![forbid(unsafe_code)]

//! HOREN wallet core using Orchard ZIP-32 and BIP-39.
//!
//! The provisional coin type is TESTNET ONLY. It must not be used to promise
//! stable mainnet addresses until HOREN's registered coin type is fixed.
//! This crate does not write plaintext wallet files, export spending keys,
//! or invent an address prefix. Blocks passed to the scanner must already
//! have been accepted by HOREN's consensus validation pipeline.

use bip39::{Language, Mnemonic};
use horen_primitives::Hash32;
use horen_shielded::{
    decrypt_ironwood_outputs, derive_note_nullifier, orchard_tree_witness, DecryptedOutput,
};
use orchard::{
    keys::{FullViewingKey, IncomingViewingKey, Scope, SpendingKey},
    note::Note,
    zip32::AccountId,
};
use rand::Rng;
use zeroize::{Zeroize, Zeroizing};

/// Provisional ZIP-32 coin type for isolated development/test networks only.
pub const PROVISIONAL_TESTNET_COIN_TYPE: u32 = 1;
pub const DEFAULT_ACCOUNT: u32 = 0;
pub const WALLET_ENTROPY_BYTES: usize = 32;
pub const MAX_TRACKED_COMMITMENTS: u64 = 1u64 << 32;

pub struct Wallet {
    spending_key: SpendingKey,
    full_viewing_key: FullViewingKey,
    account: u32,
    coin_type: u32,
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
        let mut seed = Zeroizing::new(mnemonic.to_seed(passphrase));
        let account_id = AccountId::try_from(account).map_err(|_| WalletError::InvalidAccount)?;
        let spending_key = SpendingKey::from_zip32_seed(&seed[..], coin_type, account_id)
            .map_err(|_| WalletError::KeyDerivationFailed)?;
        seed.zeroize();
        let full_viewing_key = FullViewingKey::from(&spending_key);
        Ok(Self { spending_key, full_viewing_key, account, coin_type })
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
    height: u64,
    tip: Hash32,
    commitments: Vec<Hash32>,
    journal: Vec<AppliedBlock>,
}

impl WalletChainTracker {
    /// Start at a consensus-verified Genesis block.
    pub fn from_genesis(genesis_hash: Hash32) -> Self {
        Self { height: 0, tip: genesis_hash, commitments: Vec::new(), journal: Vec::new() }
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

    /// Rebuild a witness from the current canonical commitment sequence.
    pub fn witness(&self, position: u64) -> Result<orchard::tree::MerklePath, WalletError> {
        orchard_tree_witness(&self.commitments, position)
            .map_err(|_| WalletError::InvalidWitnessPosition)
    }

    pub const fn height(&self) -> u64 { self.height }

    pub const fn tip(&self) -> Hash32 { self.tip }

    pub fn commitment_count(&self) -> usize { self.commitments.len() }
}

#[cfg(test)]
mod tests {
    use super::*;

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
