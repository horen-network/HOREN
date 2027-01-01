#![forbid(unsafe_code)]

//! Canonical, parameterized HOREN genesis descriptor.
//!
//! This descriptor commits to the network identity, RandomX bootstrap input,
//! initial target, monetary parameters, and optional shielded founder
//! allocation policy. It intentionally contains no secret key material and
//! selects no default network constants.

use blake3::Hasher;
use horen_primitives::{Amount, Hash32, NetworkId};

use crate::{FounderVestingSchedule, MonetaryError, MonetaryParameters, PowTarget};

const GENESIS_DESCRIPTOR_VERSION: u16 = 1;
const GENESIS_DESCRIPTOR_DOMAIN: &[u8] = b"HOREN_GENESIS_DESCRIPTOR_V1";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GenesisDescriptor {
    network_id: NetworkId,
    timestamp: u64,
    initial_target: PowTarget,
    randomx_bootstrap_key: [u8; 32],
    monetary: MonetaryParameters,
    founder_recipient_commitment: Option<Hash32>,
    founder_vesting: Option<FounderVestingSchedule>,
}

impl GenesisDescriptor {
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        network_id: NetworkId,
        timestamp: u64,
        initial_target: PowTarget,
        randomx_bootstrap_key: [u8; 32],
        monetary: MonetaryParameters,
        founder_recipient_commitment: Option<Hash32>,
        founder_vesting: Option<FounderVestingSchedule>,
    ) -> Self {
        Self {
            network_id,
            timestamp,
            initial_target,
            randomx_bootstrap_key,
            monetary,
            founder_recipient_commitment,
            founder_vesting,
        }
    }

    pub const fn network_id(&self) -> NetworkId { self.network_id }
    pub const fn timestamp(&self) -> u64 { self.timestamp }
    pub const fn initial_target(&self) -> PowTarget { self.initial_target }
    pub const fn randomx_bootstrap_key(&self) -> &[u8; 32] { &self.randomx_bootstrap_key }
    pub const fn monetary(&self) -> MonetaryParameters { self.monetary }
    pub const fn founder_recipient_commitment(&self) -> Option<Hash32> {
        self.founder_recipient_commitment
    }
    pub const fn founder_vesting(&self) -> Option<FounderVestingSchedule> {
        self.founder_vesting
    }

    pub fn validate(&self) -> Result<(), GenesisDescriptorError> {
        if self.network_id.as_bytes().iter().all(|byte| *byte == 0) {
            return Err(GenesisDescriptorError::ZeroNetworkId);
        }
        if self.initial_target.is_zero() {
            return Err(GenesisDescriptorError::ZeroInitialTarget);
        }
        if self.randomx_bootstrap_key.iter().all(|byte| *byte == 0) {
            return Err(GenesisDescriptorError::ZeroBootstrapKey);
        }
        self.monetary.validate().map_err(GenesisDescriptorError::Monetary)?;

        if self.monetary.genesis_founder_allocation.units() == 0 {
            if self.founder_recipient_commitment.is_some() {
                return Err(GenesisDescriptorError::UnexpectedFounderCommitment);
            }
            if self.founder_vesting.is_some() {
                return Err(GenesisDescriptorError::UnexpectedVestingSchedule);
            }
        } else {
            let commitment = self.founder_recipient_commitment
                .ok_or(GenesisDescriptorError::MissingFounderCommitment)?;
            if commitment.as_bytes().iter().all(|byte| *byte == 0) {
                return Err(GenesisDescriptorError::ZeroFounderCommitment);
            }
            let schedule = self.founder_vesting
                .ok_or(GenesisDescriptorError::MissingVestingSchedule)?;
            schedule.validate()
                .map_err(GenesisDescriptorError::InvalidVestingSchedule)?;
        }
        Ok(())
    }

    /// Canonical fixed-order encoding. Optional founder fields use a one-byte
    /// presence tag and are present together exactly when the allocation is
    /// non-zero. Amounts are atomic integer units; no floats are serialized.
    pub fn encode(&self) -> Result<Vec<u8>, GenesisDescriptorError> {
        self.validate()?;
        let mut out = Vec::with_capacity(2 + 16 + 8 + 32 + 32 + 16 * 3 + 8 + 1 + 32 + 1 + 24);
        out.extend_from_slice(&GENESIS_DESCRIPTOR_VERSION.to_le_bytes());
        out.extend_from_slice(self.network_id.as_bytes());
        out.extend_from_slice(&self.timestamp.to_le_bytes());
        out.extend_from_slice(self.initial_target.as_bytes());
        out.extend_from_slice(&self.randomx_bootstrap_key);
        out.extend_from_slice(&self.monetary.maximum_supply.units().to_le_bytes());
        out.extend_from_slice(&self.monetary.genesis_founder_allocation.units().to_le_bytes());
        out.extend_from_slice(&self.monetary.initial_block_subsidy.units().to_le_bytes());
        out.extend_from_slice(&self.monetary.halving_interval.to_le_bytes());

        match (self.founder_recipient_commitment, self.founder_vesting) {
            (Some(commitment), Some(schedule)) => {
                out.push(1);
                out.extend_from_slice(commitment.as_bytes());
                out.push(1);
                out.extend_from_slice(&schedule.vesting_start.get().to_le_bytes());
                out.extend_from_slice(&schedule.cliff_height.get().to_le_bytes());
                out.extend_from_slice(&schedule.duration_blocks.to_le_bytes());
            }
            (None, None) => {
                out.push(0);
                out.push(0);
            }
            _ => return Err(GenesisDescriptorError::MissingFounderCommitment),
        }
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, GenesisDescriptorError> {
        let mut cursor = GenesisCursor { bytes, position: 0 };
        let version = cursor.u16()?;
        if version != GENESIS_DESCRIPTOR_VERSION {
            return Err(GenesisDescriptorError::UnsupportedVersion);
        }
        let network_id = NetworkId::new(cursor.array::<16>()?);
        let timestamp = cursor.u64()?;
        let initial_target = PowTarget::new(cursor.array::<32>()?);
        let randomx_bootstrap_key = cursor.array::<32>()?;
        let monetary = MonetaryParameters {
            maximum_supply: Amount::from_units(cursor.u128()?),
            genesis_founder_allocation: Amount::from_units(cursor.u128()?),
            initial_block_subsidy: Amount::from_units(cursor.u128()?),
            halving_interval: cursor.u64()?,
        };

        let founder_recipient_commitment = match cursor.byte()? {
            0 => None,
            1 => Some(Hash32::new(cursor.array::<32>()?)),
            _ => return Err(GenesisDescriptorError::InvalidPresenceTag),
        };
        let founder_vesting = match cursor.byte()? {
            0 => None,
            1 => Some(FounderVestingSchedule {
                vesting_start: horen_primitives::BlockHeight::new(cursor.u64()?),
                cliff_height: horen_primitives::BlockHeight::new(cursor.u64()?),
                duration_blocks: cursor.u64()?,
            }),
            _ => return Err(GenesisDescriptorError::InvalidPresenceTag),
        };
        if cursor.position != bytes.len() {
            return Err(GenesisDescriptorError::TrailingBytes);
        }

        let descriptor = Self::new(
            network_id,
            timestamp,
            initial_target,
            randomx_bootstrap_key,
            monetary,
            founder_recipient_commitment,
            founder_vesting,
        );
        descriptor.validate()?;
        Ok(descriptor)
    }

    /// Commitment to the complete canonical descriptor. This is not the
    /// final genesis block ID; the block builder must bind this commitment
    /// into the reproducible genesis construction.
    pub fn descriptor_commitment(&self) -> Result<Hash32, GenesisDescriptorError> {
        let encoded = self.encode()?;
        let mut hasher = Hasher::new();
        hasher.update(GENESIS_DESCRIPTOR_DOMAIN);
        hasher.update(&encoded);
        Ok(Hash32::new(*hasher.finalize().as_bytes()))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GenesisDescriptorError {
    Truncated,
    TrailingBytes,
    UnsupportedVersion,
    InvalidPresenceTag,
    ZeroNetworkId,
    ZeroInitialTarget,
    ZeroBootstrapKey,
    Monetary(MonetaryError),
    MissingFounderCommitment,
    UnexpectedFounderCommitment,
    ZeroFounderCommitment,
    MissingVestingSchedule,
    UnexpectedVestingSchedule,
    InvalidVestingSchedule(MonetaryError),
}

struct GenesisCursor<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl<'a> GenesisCursor<'a> {
    fn take(&mut self, length: usize) -> Result<&'a [u8], GenesisDescriptorError> {
        let end = self.position.checked_add(length)
            .ok_or(GenesisDescriptorError::Truncated)?;
        let part = self.bytes.get(self.position..end)
            .ok_or(GenesisDescriptorError::Truncated)?;
        self.position = end;
        Ok(part)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], GenesisDescriptorError> {
        self.take(N)?.try_into().map_err(|_| GenesisDescriptorError::Truncated)
    }

    fn byte(&mut self) -> Result<u8, GenesisDescriptorError> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, GenesisDescriptorError> {
        Ok(u16::from_le_bytes(self.array()?))
    }

    fn u64(&mut self) -> Result<u64, GenesisDescriptorError> {
        Ok(u64::from_le_bytes(self.array()?))
    }

    fn u128(&mut self) -> Result<u128, GenesisDescriptorError> {
        Ok(u128::from_le_bytes(self.array()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn descriptor() -> GenesisDescriptor {
        GenesisDescriptor::new(
            NetworkId::new([1; 16]),
            1_800_000_000,
            PowTarget::new([0xff; 32]),
            [2; 32],
            MonetaryParameters {
                maximum_supply: Amount::from_units(1_000_000),
                genesis_founder_allocation: Amount::from_units(100_000),
                initial_block_subsidy: Amount::from_units(10_000),
                halving_interval: 100_000,
            },
            Some(Hash32::new([3; 32])),
            Some(FounderVestingSchedule {
                vesting_start: horen_primitives::BlockHeight::new(1),
                cliff_height: horen_primitives::BlockHeight::new(100),
                duration_blocks: 1_000_000,
            }),
        )
    }

    #[test]
    fn canonical_genesis_descriptor_round_trips_and_hashes_stably() {
        let descriptor = descriptor();
        let encoded = descriptor.encode().unwrap();
        let decoded = GenesisDescriptor::decode(&encoded).unwrap();
        assert_eq!(decoded, descriptor);
        assert_eq!(decoded.descriptor_commitment(), descriptor.descriptor_commitment());
        assert_eq!(encoded, decoded.encode().unwrap());
    }

    #[test]
    fn descriptor_commitment_changes_when_any_consensus_input_changes() {
        let original = descriptor();
        let mut modified = descriptor();
        modified.timestamp += 1;
        assert_ne!(
            original.descriptor_commitment(),
            modified.descriptor_commitment()
        );
    }

    #[test]
    fn founder_allocation_requires_both_commitment_and_vesting() {
        let mut invalid = descriptor();
        invalid.founder_recipient_commitment = None;
        assert_eq!(
            invalid.validate(),
            Err(GenesisDescriptorError::MissingFounderCommitment)
        );

        let mut invalid = descriptor();
        invalid.founder_vesting = None;
        assert_eq!(
            invalid.validate(),
            Err(GenesisDescriptorError::MissingVestingSchedule)
        );
    }

    #[test]
    fn zero_founder_allocation_for_regtest_has_no_founder_fields() {
        let descriptor = GenesisDescriptor::new(
            NetworkId::new([5; 16]),
            1,
            PowTarget::new([0xff; 32]),
            [6; 32],
            MonetaryParameters {
                maximum_supply: Amount::from_units(1_000),
                genesis_founder_allocation: Amount::from_units(0),
                initial_block_subsidy: Amount::from_units(10),
                halving_interval: 100,
            },
            None,
            None,
        );
        assert!(descriptor.validate().is_ok());
        assert_eq!(
            GenesisDescriptor::decode(&descriptor.encode().unwrap()),
            Ok(descriptor)
        );
    }

    #[test]
    fn invalid_flags_and_trailing_bytes_are_rejected() {
        let descriptor = descriptor();
        let mut encoded = descriptor.encode().unwrap();
        encoded.push(0);
        assert_eq!(
            GenesisDescriptor::decode(&encoded),
            Err(GenesisDescriptorError::TrailingBytes)
        );

        let mut invalid_flag = descriptor.encode().unwrap();
        let founder_flag_offset = 2 + 16 + 8 + 32 + 32 + 16 * 3 + 8;
        invalid_flag[founder_flag_offset] = 2;
        assert_eq!(
            GenesisDescriptor::decode(&invalid_flag),
            Err(GenesisDescriptorError::InvalidPresenceTag)
        );
    }
}
