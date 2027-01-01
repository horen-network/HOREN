#![forbid(unsafe_code)]

//! HOREN's pinned Ironwood V3 verification adapter.
//!
//! This crate deliberately does not parse or hash HOREN transactions. The
//! caller must construct the HOREN-specific transaction sighash, including
//! network ID and genesis descriptor commitment, and pass it to this adapter.

use orchard::{
    bundle::{Authorized, BatchError, BatchValidator, Bundle, BundleVersion, Flags},
    circuit::{OrchardCircuitVersion, VerifyingKey},
    note::NoteVersion,
};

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

/// Output-only flags for shielded miner coinbase bundles.
pub const fn coinbase_flags() -> Flags {
    Flags::SPENDS_DISABLED
}

/// A long-lived verifier. Construct once and reuse the verifying key.
pub struct IronwoodVerifier {
    verifying_key: VerifyingKey,
}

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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_ironwood_v3_is_selected_for_horen() {
        assert_eq!(bundle_version(), BundleVersion::ironwood_v3());
        assert_eq!(note_version(), NoteVersion::V3);
        assert_eq!(circuit_version(), OrchardCircuitVersion::PostNu6_3);
    }

    #[test]
    fn coinbase_flags_disable_spends_and_allow_outputs() {
        assert!(!coinbase_flags().spends_enabled());
        assert!(coinbase_flags().outputs_enabled());
    }
}
