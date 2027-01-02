#![forbid(unsafe_code)]

//! HOREN v0.1 genesis descriptor and deterministic genesis identifier.
//!
//! V2 deliberately has no vesting fields: the founder allocation is the
//! public, immediately spendable 10% Genesis allocation defined by the
//! frozen monetary profile. The genesis anchor is deterministic and is not
//! RandomX-mined; height one is the first RandomX proof-of-work block.

use blake3::Hasher;
use horen_primitives::{Hash32, NetworkId};
use crate::{
    BlockHeader, BlockHeight, PowTarget, HOREN_MONETARY_PARAMETERS,
    HEADER_ENCODED_LEN, HOREN_PROFILE_VERSION, INITIAL_POW_TARGET,
};

pub const GENESIS_DESCRIPTOR_V2_VERSION: u16 = 2;
pub const MAX_GENESIS_BODY_BYTES: usize = 4 * 1024 * 1024;
const DESCRIPTOR_DOMAIN: &[u8] = b"HOREN_GENESIS_DESCRIPTOR_V2";
const GENESIS_ID_DOMAIN: &[u8] = b"HOREN_GENESIS_ID_V2";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GenesisDescriptorV2 {
    network_id: NetworkId,
    timestamp: u64,
    initial_target: PowTarget,
    randomx_bootstrap_key: [u8; 32],
    founder_recipient_commitment: Hash32,
}

impl GenesisDescriptorV2 {
    pub const fn new(
        network_id: NetworkId,
        timestamp: u64,
        initial_target: PowTarget,
        randomx_bootstrap_key: [u8; 32],
        founder_recipient_commitment: Hash32,
    ) -> Self {
        Self { network_id, timestamp, initial_target, randomx_bootstrap_key, founder_recipient_commitment }
    }

    pub const fn network_id(&self) -> NetworkId { self.network_id }
    pub const fn timestamp(&self) -> u64 { self.timestamp }
    pub const fn initial_target(&self) -> PowTarget { self.initial_target }
    pub const fn randomx_bootstrap_key(&self) -> &[u8; 32] { &self.randomx_bootstrap_key }
    pub const fn founder_recipient_commitment(&self) -> Hash32 { self.founder_recipient_commitment }
    pub const fn founder_allocation(&self) -> horen_primitives::Amount {
        HOREN_MONETARY_PARAMETERS.genesis_founder_allocation
    }

    pub fn validate(&self) -> Result<(), GenesisDescriptorV2Error> {
        if self.network_id.as_bytes().iter().all(|byte| *byte == 0) {
            return Err(GenesisDescriptorV2Error::ZeroNetworkId);
        }
        if self.initial_target.is_zero() {
            return Err(GenesisDescriptorV2Error::ZeroInitialTarget);
        }
        if self.initial_target != INITIAL_POW_TARGET {
            return Err(GenesisDescriptorV2Error::UnexpectedInitialTarget);
        }
        if self.randomx_bootstrap_key.iter().all(|byte| *byte == 0) {
            return Err(GenesisDescriptorV2Error::ZeroBootstrapKey);
        }
        if self.founder_recipient_commitment.as_bytes().iter().all(|byte| *byte == 0) {
            return Err(GenesisDescriptorV2Error::ZeroFounderCommitment);
        }
        HOREN_MONETARY_PARAMETERS.validate()
            .map_err(|_| GenesisDescriptorV2Error::InvalidMonetaryProfile)?;
        Ok(())
    }

    /// Canonical fixed-width v2 encoding. There is intentionally no founder
    /// vesting schedule or caller-supplied founder amount.
    pub fn encode(&self) -> Result<[u8; 124], GenesisDescriptorV2Error> {
        self.validate()?;
        let mut out = [0u8; 124];
        let mut cursor = 0usize;
        put(&mut out, &mut cursor, &GENESIS_DESCRIPTOR_V2_VERSION.to_le_bytes());
        put(&mut out, &mut cursor, &HOREN_PROFILE_VERSION.to_le_bytes());
        put(&mut out, &mut cursor, self.network_id.as_bytes());
        put(&mut out, &mut cursor, &self.timestamp.to_le_bytes());
        put(&mut out, &mut cursor, self.initial_target.as_bytes());
        put(&mut out, &mut cursor, &self.randomx_bootstrap_key);
        put(&mut out, &mut cursor, self.founder_recipient_commitment.as_bytes());
        debug_assert_eq!(cursor, out.len());
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, GenesisDescriptorV2Error> {
        if bytes.len() != 124 {
            return Err(if bytes.len() < 124 {
                GenesisDescriptorV2Error::Truncated
            } else {
                GenesisDescriptorV2Error::TrailingBytes
            });
        }
        let version = u16::from_le_bytes(bytes[0..2].try_into().unwrap());
        if version != GENESIS_DESCRIPTOR_V2_VERSION {
            return Err(GenesisDescriptorV2Error::UnsupportedVersion);
        }
        let profile_version = u16::from_le_bytes(bytes[2..4].try_into().unwrap());
        if profile_version != HOREN_PROFILE_VERSION {
            return Err(GenesisDescriptorV2Error::UnsupportedProfileVersion);
        }
        let descriptor = Self {
            network_id: NetworkId::new(bytes[4..20].try_into().unwrap()),
            timestamp: u64::from_le_bytes(bytes[20..28].try_into().unwrap()),
            initial_target: PowTarget::new(bytes[28..60].try_into().unwrap()),
            randomx_bootstrap_key: bytes[60..92].try_into().unwrap(),
            founder_recipient_commitment: Hash32::new(bytes[92..124].try_into().unwrap()),
        };
        descriptor.validate()?;
        Ok(descriptor)
    }

    pub fn descriptor_commitment(&self) -> Result<Hash32, GenesisDescriptorV2Error> {
        let encoded = self.encode()?;
        let mut hasher = Hasher::new();
        hasher.update(DESCRIPTOR_DOMAIN);
        hasher.update(&encoded);
        Ok(Hash32::new(*hasher.finalize().as_bytes()))
    }
}

/// Compute the one canonical Genesis ID. Genesis is an unmined deterministic
/// anchor; PoW begins at height one. The caller must pass the canonical body
/// bytes and independently computed roots from the consensus body/state
/// transition. All inputs are committed, including the body byte length.
pub fn deterministic_genesis_id(
    descriptor: &GenesisDescriptorV2,
    header: &BlockHeader,
    canonical_body: &[u8],
    computed_transaction_root: Hash32,
    computed_state_root: Hash32,
) -> Result<Hash32, GenesisDescriptorV2Error> {
    descriptor.validate()?;
    if canonical_body.len() > MAX_GENESIS_BODY_BYTES {
        return Err(GenesisDescriptorV2Error::GenesisBodyTooLarge);
    }
    if header.network_id() != descriptor.network_id {
        return Err(GenesisDescriptorV2Error::HeaderNetworkMismatch);
    }
    if header.height() != BlockHeight::new(0) {
        return Err(GenesisDescriptorV2Error::InvalidGenesisHeight);
    }
    if header.nonce() != 0 {
        return Err(GenesisDescriptorV2Error::InvalidGenesisNonce);
    }
    if header.previous_block().as_bytes() != &[0u8; 32] {
        return Err(GenesisDescriptorV2Error::InvalidGenesisParent);
    }
    if header.timestamp() != descriptor.timestamp {
        return Err(GenesisDescriptorV2Error::HeaderTimestampMismatch);
    }
    if header.target() != descriptor.initial_target {
        return Err(GenesisDescriptorV2Error::HeaderTargetMismatch);
    }
    if header.transaction_root() != computed_transaction_root {
        return Err(GenesisDescriptorV2Error::TransactionRootMismatch);
    }
    if header.state_root() != computed_state_root {
        return Err(GenesisDescriptorV2Error::StateRootMismatch);
    }

    let descriptor_commitment = descriptor.descriptor_commitment()?;
    let encoded_header = header.encode();
    if encoded_header.len() != HEADER_ENCODED_LEN {
        return Err(GenesisDescriptorV2Error::InvalidHeaderLength);
    }
    let mut hasher = Hasher::new();
    hasher.update(GENESIS_ID_DOMAIN);
    hasher.update(descriptor_commitment.as_bytes());
    hasher.update(&encoded_header);
    hasher.update(&(canonical_body.len() as u64).to_le_bytes());
    hasher.update(canonical_body);
    Ok(Hash32::new(*hasher.finalize().as_bytes()))
}

fn put<const N: usize>(out: &mut [u8; N], cursor: &mut usize, bytes: &[u8]) {
    let end = *cursor + bytes.len();
    out[*cursor..end].copy_from_slice(bytes);
    *cursor = end;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GenesisDescriptorV2Error {
    Truncated,
    TrailingBytes,
    UnsupportedVersion,
    UnsupportedProfileVersion,
    ZeroNetworkId,
    ZeroInitialTarget,
    UnexpectedInitialTarget,
    ZeroBootstrapKey,
    ZeroFounderCommitment,
    InvalidMonetaryProfile,
    GenesisBodyTooLarge,
    HeaderNetworkMismatch,
    InvalidGenesisHeight,
    InvalidGenesisNonce,
    InvalidGenesisParent,
    HeaderTimestampMismatch,
    HeaderTargetMismatch,
    TransactionRootMismatch,
    StateRootMismatch,
    InvalidHeaderLength,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (GenesisDescriptorV2, BlockHeader, Vec<u8>, Hash32, Hash32) {
        let network = NetworkId::new([1; 16]);
        let tx_root = Hash32::new([2; 32]);
        let state_root = Hash32::new([3; 32]);
        let target = INITIAL_POW_TARGET;
        let descriptor = GenesisDescriptorV2::new(
            network, 1_800_000_000, target, [4; 32], Hash32::new([5; 32]),
        );
        let header = BlockHeader::new(
            network, BlockHeight::new(0), Hash32::new([0; 32]),
            1_800_000_000, tx_root, state_root, target, 0,
        );
        (descriptor, header, vec![7, 8, 9], tx_root, state_root)
    }

    #[test]
    fn v2_descriptor_round_trips_with_immediately_spendable_founder_allocation() {
        let (descriptor, _, _, _, _) = fixture();
        let bytes = descriptor.encode().unwrap();
        assert_eq!(bytes.len(), 124);
        assert_eq!(GenesisDescriptorV2::decode(&bytes), Ok(descriptor));
        assert_eq!(descriptor.founder_allocation(), crate::FOUNDER_ALLOCATION);
        assert_eq!(descriptor.descriptor_commitment(), GenesisDescriptorV2::decode(&bytes).unwrap().descriptor_commitment());
    }

    #[test]
    fn deterministic_genesis_id_binds_descriptor_header_and_body() {
        let (descriptor, header, body, tx_root, state_root) = fixture();
        let first = deterministic_genesis_id(&descriptor, &header, &body, tx_root, state_root).unwrap();
        assert_eq!(first, deterministic_genesis_id(&descriptor, &header, &body, tx_root, state_root).unwrap());
        let mut changed_body = body.clone();
        changed_body.push(10);
        assert_ne!(first, deterministic_genesis_id(&descriptor, &header, &changed_body, tx_root, state_root).unwrap());
        assert_ne!(first, deterministic_genesis_id(
            &GenesisDescriptorV2::new(
                descriptor.network_id(), descriptor.timestamp(), descriptor.initial_target(),
                *descriptor.randomx_bootstrap_key(), Hash32::new([6; 32]),
            ),
            &header, &body, tx_root, state_root,
        ).unwrap());
    }

    #[test]
    fn genesis_id_rejects_header_descriptor_and_root_mismatches() {
        let (descriptor, header, body, tx_root, state_root) = fixture();
        assert_eq!(
            deterministic_genesis_id(&descriptor, &header, &body, Hash32::new([9; 32]), state_root),
            Err(GenesisDescriptorV2Error::TransactionRootMismatch)
        );
        assert_eq!(
            deterministic_genesis_id(&descriptor, &header, &body, tx_root, Hash32::new([9; 32])),
            Err(GenesisDescriptorV2Error::StateRootMismatch)
        );
        let bad_height = BlockHeader::new(
            descriptor.network_id(), BlockHeight::new(1), Hash32::new([0; 32]),
            descriptor.timestamp(), tx_root, state_root, descriptor.initial_target(), 0,
        );
        assert_eq!(
            deterministic_genesis_id(&descriptor, &bad_height, &body, tx_root, state_root),
            Err(GenesisDescriptorV2Error::InvalidGenesisHeight)
        );
    }

    #[test]
    fn descriptor_rejects_an_initial_target_outside_the_frozen_profile() {
        let (descriptor, _, _, _, _) = fixture();
        let wrong = GenesisDescriptorV2::new(
            descriptor.network_id(),
            descriptor.timestamp(),
            PowTarget::new([0xff; 32]),
            *descriptor.randomx_bootstrap_key(),
            descriptor.founder_recipient_commitment(),
        );
        assert_eq!(wrong.validate(), Err(GenesisDescriptorV2Error::UnexpectedInitialTarget));
    }

    #[test]
    fn descriptor_rejects_trailing_truncated_and_unsupported_bytes() {
        let (descriptor, _, _, _, _) = fixture();
        let bytes = descriptor.encode().unwrap();
        assert_eq!(GenesisDescriptorV2::decode(&bytes[..123]), Err(GenesisDescriptorV2Error::Truncated));
        let mut trailing = bytes.to_vec();
        trailing.push(0);
        assert_eq!(GenesisDescriptorV2::decode(&trailing), Err(GenesisDescriptorV2Error::TrailingBytes));
        let mut unknown = bytes;
        unknown[0] = 9;
        assert_eq!(GenesisDescriptorV2::decode(&unknown), Err(GenesisDescriptorV2Error::UnsupportedVersion));
        let mut unknown_profile = bytes;
        unknown_profile[2] = 9;
        assert_eq!(GenesisDescriptorV2::decode(&unknown_profile), Err(GenesisDescriptorV2Error::UnsupportedProfileVersion));
    }
}
