#![forbid(unsafe_code)]

//! Experimental HOREN block-header boundary.
//!
//! This crate implements the header boundary, experimental LWMA difficulty,
//! cumulative chain-work arithmetic, and a canonical parameterized genesis
//! descriptor. RandomX is supplied by `horen-pow`; full genesis block assembly
//! and persistent chain selection remain separate work.

use horen_primitives::{BlockHeight, Hash32, NetworkId};
use std::cmp::Ordering;

mod chainwork;
mod difficulty;
mod genesis;
mod genesis_v2;
mod monetary;
mod profile;

pub use chainwork::{compare_fork_work, ChainWork, ForkChoice, WorkError};
pub use difficulty::{
    next_pow_target, DifficultyError, WorkSample, DIFFICULTY_WINDOW,
    FUTURE_TIME_LIMIT_SECONDS, MAX_SOLVE_TIME_SECONDS, MEDIAN_TIME_WINDOW,
    TARGET_BLOCK_SECONDS,
};
pub use genesis::{GenesisDescriptor, GenesisDescriptorError};
pub use genesis_v2::{
    deterministic_genesis_id, GenesisDescriptorV2, GenesisDescriptorV2Error,
    GENESIS_DESCRIPTOR_V2_VERSION, MAX_GENESIS_BODY_BYTES,
};
pub use profile::{
    founder_allocation_is_immediately_spendable, miner_subsidy,
    ATOMIC_UNITS_PER_HOREN, FOUNDER_ALLOCATION, FOUNDER_ALLOCATION_BASIS_POINTS,
    HALVING_INTERVAL_BLOCKS, HOREN_MONETARY_PARAMETERS, HOREN_PROFILE_VERSION,
    INITIAL_MINER_SUBSIDY, INITIAL_MINER_SUBSIDY_HOREN, MAXIMUM_SUPPLY,
    MAXIMUM_SUPPLY_HOREN, MINING_BUDGET, MINING_ISSUANCE_TERMINAL_HEIGHT,
    RANDOMX_KEY_DELAY_BLOCKS, RANDOMX_KEY_EPOCH_BLOCKS,
};
pub use monetary::{
    maximum_coinbase_claim, founder_vested_amount, FounderVestingSchedule,
    MonetaryError, MonetaryParameters,
};

pub const HEADER_VERSION: u16 = 1;
pub const HEADER_ENCODED_LEN: usize = 170;

/// Fixed-width target interpreted as an unsigned big-endian integer.
/// A candidate proof digest is valid when digest <= target.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PowTarget([u8; 32]);

impl PowTarget {
    pub const fn new(big_endian: [u8; 32]) -> Self {
        Self(big_endian)
    }

    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    pub fn is_zero(&self) -> bool {
        self.0.iter().all(|byte| *byte == 0)
    }

    pub fn accepts(&self, digest: &Hash32) -> bool {
        digest.as_bytes().iter().cmp(self.0.iter()) != Ordering::Greater
    }
}

/// Canonical prototype block header. Hash fields are opaque 32-byte values;
/// their hash functions and domain separation remain protocol decisions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BlockHeader {
    version: u16,
    network_id: NetworkId,
    height: BlockHeight,
    previous_block: Hash32,
    timestamp: u64,
    transaction_root: Hash32,
    state_root: Hash32,
    target: PowTarget,
    nonce: u64,
}

impl BlockHeader {
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        network_id: NetworkId,
        height: BlockHeight,
        previous_block: Hash32,
        timestamp: u64,
        transaction_root: Hash32,
        state_root: Hash32,
        target: PowTarget,
        nonce: u64,
    ) -> Self {
        Self {
            version: HEADER_VERSION,
            network_id,
            height,
            previous_block,
            timestamp,
            transaction_root,
            state_root,
            target,
            nonce,
        }
    }

    pub const fn height(&self) -> BlockHeight {
        self.height
    }

    pub const fn timestamp(&self) -> u64 {
        self.timestamp
    }

    pub const fn target(&self) -> PowTarget {
        self.target
    }

    pub const fn network_id(&self) -> NetworkId {
        self.network_id
    }

    pub const fn previous_block(&self) -> Hash32 {
        self.previous_block
    }

    pub const fn transaction_root(&self) -> Hash32 {
        self.transaction_root
    }

    pub const fn state_root(&self) -> Hash32 {
        self.state_root
    }

    pub const fn nonce(&self) -> u64 {
        self.nonce
    }

    /// Return the same canonical header with a different mining nonce.
    pub const fn with_nonce(self, nonce: u64) -> Self {
        Self { nonce, ..self }
    }

    /// Fixed 170-byte v1 encoding. Integer fields are little-endian;
    /// target and digest byte strings are compared as unsigned big-endian.
    pub fn encode(&self) -> [u8; HEADER_ENCODED_LEN] {
        let mut out = [0u8; HEADER_ENCODED_LEN];
        let mut cursor = 0usize;

        write(&mut out, &mut cursor, &self.version.to_le_bytes());
        write(&mut out, &mut cursor, self.network_id.as_bytes());
        write(&mut out, &mut cursor, &self.height.get().to_le_bytes());
        write(&mut out, &mut cursor, self.previous_block.as_bytes());
        write(&mut out, &mut cursor, &self.timestamp.to_le_bytes());
        write(&mut out, &mut cursor, self.transaction_root.as_bytes());
        write(&mut out, &mut cursor, self.state_root.as_bytes());
        write(&mut out, &mut cursor, self.target.as_bytes());
        write(&mut out, &mut cursor, &self.nonce.to_le_bytes());

        debug_assert_eq!(cursor, HEADER_ENCODED_LEN);
        out
    }

    /// Decode exactly one fixed-width header. Unknown versions and extra
    /// bytes are rejected rather than silently normalized.
    pub fn decode(bytes: &[u8]) -> Result<Self, HeaderDecodeError> {
        if bytes.len() < HEADER_ENCODED_LEN {
            return Err(HeaderDecodeError::Truncated);
        }
        if bytes.len() > HEADER_ENCODED_LEN {
            return Err(HeaderDecodeError::TrailingBytes);
        }

        let mut reader = Reader { bytes, pos: 0 };
        let version = reader.u16()?;
        if version != HEADER_VERSION {
            return Err(HeaderDecodeError::UnsupportedVersion);
        }

        let network_id = NetworkId::new(reader.array::<16>()?);
        let height = BlockHeight::new(reader.u64()?);
        let previous_block = Hash32::new(reader.array::<32>()?);
        let timestamp = reader.u64()?;
        let transaction_root = Hash32::new(reader.array::<32>()?);
        let state_root = Hash32::new(reader.array::<32>()?);
        let target = PowTarget::new(reader.array::<32>()?);
        let nonce = reader.u64()?;

        debug_assert_eq!(reader.pos, HEADER_ENCODED_LEN);
        Ok(Self {
            version,
            network_id,
            height,
            previous_block,
            timestamp,
            transaction_root,
            state_root,
            target,
            nonce,
        })
    }
}

fn write<const N: usize>(output: &mut [u8; N], cursor: &mut usize, bytes: &[u8]) {
    let end = *cursor + bytes.len();
    output[*cursor..end].copy_from_slice(bytes);
    *cursor = end;
}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, length: usize) -> Result<&'a [u8], HeaderDecodeError> {
        let end = self
            .pos
            .checked_add(length)
            .ok_or(HeaderDecodeError::Truncated)?;
        let part = self
            .bytes
            .get(self.pos..end)
            .ok_or(HeaderDecodeError::Truncated)?;
        self.pos = end;
        Ok(part)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], HeaderDecodeError> {
        self.take(N)?
            .try_into()
            .map_err(|_| HeaderDecodeError::Truncated)
    }

    fn u16(&mut self) -> Result<u16, HeaderDecodeError> {
        Ok(u16::from_le_bytes(self.array()?))
    }

    fn u64(&mut self) -> Result<u64, HeaderDecodeError> {
        Ok(u64::from_le_bytes(self.array()?))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeaderDecodeError {
    Truncated,
    TrailingBytes,
    UnsupportedVersion,
}

/// Parent-chain facts supplied by the caller. They must be derived from a
/// validated candidate parent branch, not from local relay policy.
#[derive(Clone, Copy, Debug)]
pub struct HeaderContext {
    pub expected_network: NetworkId,
    pub expected_height: BlockHeight,
    pub expected_parent: Hash32,
    pub expected_target: PowTarget,
    pub median_time_past: u64,
    pub adjusted_now: u64,
}

/// Proof-of-work implementation boundary. The `horen-pow` crate supplies the
/// pinned RandomX adapter and deterministic key schedule.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PowError {
    EngineFailure,
    InvalidDigestLength,
}

pub trait ProofOfWork {
    fn digest(&self, canonical_header: &[u8]) -> Result<Hash32, PowError>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeaderError {
    WrongNetwork,
    WrongHeight,
    WrongParent,
    ZeroTarget,
    UnexpectedTarget,
    TimestampNotAfterMedian,
    TimestampTooFarInFuture,
    InvalidProofOfWork,
    InvalidProofOfWorkDigestLength,
    ProofOfWorkFailure,
}

/// Validate contextual fields and PoW without mutating chain state.
/// Difficulty calculation and parent-branch selection are supplied by the
/// caller from the candidate branch's validated ancestry.
pub fn validate_header<P: ProofOfWork>(
    header: &BlockHeader,
    context: HeaderContext,
    future_drift_seconds: u64,
    pow: &P,
) -> Result<(), HeaderError> {
    validate_header_hash(header, context, future_drift_seconds, pow).map(|_| ())
}

/// Validate the header and return its consensus PoW digest as the block ID.
pub fn validate_header_hash<P: ProofOfWork>(
    header: &BlockHeader,
    context: HeaderContext,
    future_drift_seconds: u64,
    pow: &P,
) -> Result<Hash32, HeaderError> {
    if header.network_id != context.expected_network {
        return Err(HeaderError::WrongNetwork);
    }
    if header.height != context.expected_height {
        return Err(HeaderError::WrongHeight);
    }
    if header.previous_block != context.expected_parent {
        return Err(HeaderError::WrongParent);
    }
    if header.target.is_zero() {
        return Err(HeaderError::ZeroTarget);
    }
    if header.target != context.expected_target {
        return Err(HeaderError::UnexpectedTarget);
    }
    if header.timestamp <= context.median_time_past {
        return Err(HeaderError::TimestampNotAfterMedian);
    }

    let latest_allowed = context
        .adjusted_now
        .checked_add(future_drift_seconds)
        .unwrap_or(u64::MAX);
    if header.timestamp > latest_allowed {
        return Err(HeaderError::TimestampTooFarInFuture);
    }

    let encoded = header.encode();
    let digest = match pow.digest(&encoded) {
        Ok(digest) => digest,
        Err(PowError::EngineFailure) => return Err(HeaderError::ProofOfWorkFailure),
        Err(PowError::InvalidDigestLength) => {
            return Err(HeaderError::InvalidProofOfWorkDigestLength);
        }
    };
    if !header.target.accepts(&digest) {
        return Err(HeaderError::InvalidProofOfWork);
    }

    Ok(digest)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FixedDigest(Hash32);

    struct FailingPow;

    struct InvalidDigestPow;

    impl ProofOfWork for InvalidDigestPow {
        fn digest(&self, _: &[u8]) -> Result<Hash32, PowError> {
            Err(PowError::InvalidDigestLength)
        }
    }

    impl ProofOfWork for FailingPow {
        fn digest(&self, _: &[u8]) -> Result<Hash32, PowError> {
            Err(PowError::EngineFailure)
        }
    }

    impl ProofOfWork for FixedDigest {
        fn digest(&self, _: &[u8]) -> Result<Hash32, PowError> {
            Ok(self.0)
        }
    }

    fn fixture() -> (BlockHeader, HeaderContext) {
        let network = NetworkId::new([1; 16]);
        let parent = Hash32::new([2; 32]);
        let target = PowTarget::new([0xff; 32]);
        let header = BlockHeader::new(
            network,
            BlockHeight::new(8),
            parent,
            1_100,
            Hash32::new([3; 32]),
            Hash32::new([4; 32]),
            target,
            9,
        );
        let context = HeaderContext {
            expected_network: network,
            expected_height: BlockHeight::new(8),
            expected_parent: parent,
            expected_target: target,
            median_time_past: 1_000,
            adjusted_now: 1_100,
        };
        (header, context)
    }

    #[test]
    fn header_encoding_is_fixed_width_and_round_trips() {
        let (header, _) = fixture();
        let encoded = header.encode();

        assert_eq!(encoded.len(), HEADER_ENCODED_LEN);
        assert_eq!(&encoded[0..2], &HEADER_VERSION.to_le_bytes());
        assert_eq!(&encoded[2..18], &[1; 16]);
        assert_eq!(&encoded[18..26], &8u64.to_le_bytes());
        assert_eq!(&encoded[26..58], &[2; 32]);
        assert_eq!(&encoded[58..66], &1_100u64.to_le_bytes());
        assert_eq!(&encoded[130..162], &[0xff; 32]);
        assert_eq!(&encoded[162..170], &9u64.to_le_bytes());
        assert_eq!(BlockHeader::decode(&encoded), Ok(header));
    }

    #[test]
    fn decoder_rejects_truncated_trailing_and_unknown_version() {
        let (header, _) = fixture();
        let encoded = header.encode();

        assert_eq!(
            BlockHeader::decode(&encoded[..HEADER_ENCODED_LEN - 1]),
            Err(HeaderDecodeError::Truncated)
        );

        let mut trailing = encoded.to_vec();
        trailing.push(0);
        assert_eq!(
            BlockHeader::decode(&trailing),
            Err(HeaderDecodeError::TrailingBytes)
        );

        let mut unknown = encoded;
        unknown[0] = 2;
        assert_eq!(
            BlockHeader::decode(&unknown),
            Err(HeaderDecodeError::UnsupportedVersion)
        );
    }

    #[test]
    fn target_uses_unsigned_big_endian_comparison() {
        let target = PowTarget::new([0x80; 32]);
        assert!(target.accepts(&Hash32::new([0x7f; 32])));
        assert!(target.accepts(&Hash32::new([0x80; 32])));
        assert!(!target.accepts(&Hash32::new([0x81; 32])));
        assert!(PowTarget::new([0; 32]).is_zero());
    }

    #[test]
    fn valid_header_passes_context_and_pow_checks() {
        let (header, context) = fixture();
        let pow = FixedDigest(Hash32::new([0; 32]));
        assert_eq!(validate_header(&header, context, 720, &pow), Ok(()));
    }

    #[test]
    fn pow_engine_failure_is_not_misclassified_as_invalid_proof() {
        let (header, context) = fixture();
        assert_eq!(
            validate_header(&header, context, 720, &FailingPow),
            Err(HeaderError::ProofOfWorkFailure)
        );
    }

    #[test]
    fn malformed_pow_digest_length_has_a_distinct_consensus_error() {
        let (header, context) = fixture();
        assert_eq!(
            validate_header(&header, context, 720, &InvalidDigestPow),
            Err(HeaderError::InvalidProofOfWorkDigestLength)
        );
    }

    #[test]
    fn wrong_network_parent_height_and_target_fail_closed() {
        let (header, mut context) = fixture();
        let pow = FixedDigest(Hash32::new([0; 32]));

        context.expected_network = NetworkId::new([7; 16]);
        assert_eq!(
            validate_header(&header, context, 720, &pow),
            Err(HeaderError::WrongNetwork)
        );

        let (_, mut context) = fixture();
        context.expected_parent = Hash32::new([8; 32]);
        assert_eq!(
            validate_header(&header, context, 720, &pow),
            Err(HeaderError::WrongParent)
        );

        let (_, mut context) = fixture();
        context.expected_height = BlockHeight::new(9);
        assert_eq!(
            validate_header(&header, context, 720, &pow),
            Err(HeaderError::WrongHeight)
        );

        let (_, mut context) = fixture();
        context.expected_target = PowTarget::new([0x7f; 32]);
        assert_eq!(
            validate_header(&header, context, 720, &pow),
            Err(HeaderError::UnexpectedTarget)
        );
    }

    #[test]
    fn zero_target_timestamp_and_invalid_pow_fail_closed() {
        let (header, mut context) = fixture();
        let pow = FixedDigest(Hash32::new([0; 32]));

        context.expected_target = PowTarget::new([0; 32]);
        let zero_target_header = BlockHeader::new(
            NetworkId::new([1; 16]),
            BlockHeight::new(8),
            Hash32::new([2; 32]),
            1_100,
            Hash32::new([3; 32]),
            Hash32::new([4; 32]),
            PowTarget::new([0; 32]),
            9,
        );
        assert_eq!(
            validate_header(&zero_target_header, context, 720, &pow),
            Err(HeaderError::ZeroTarget)
        );

        let (_, mut context) = fixture();
        context.median_time_past = 1_100;
        assert_eq!(
            validate_header(&header, context, 720, &pow),
            Err(HeaderError::TimestampNotAfterMedian)
        );

        let (_, mut context) = fixture();
        context.adjusted_now = 100;
        assert_eq!(
            validate_header(&header, context, 720, &pow),
            Err(HeaderError::TimestampTooFarInFuture)
        );

        let (_, context) = fixture();
        let bad_pow = FixedDigest(Hash32::new([0xff; 32]));
        let strict_target_header = BlockHeader::new(
            NetworkId::new([1; 16]),
            BlockHeight::new(8),
            Hash32::new([2; 32]),
            1_100,
            Hash32::new([3; 32]),
            Hash32::new([4; 32]),
            PowTarget::new([0x7f; 32]),
            9,
        );
        let mut strict_context = context;
        strict_context.expected_target = PowTarget::new([0x7f; 32]);
        assert_eq!(
            validate_header(&strict_target_header, strict_context, 720, &bad_pow),
            Err(HeaderError::InvalidProofOfWork)
        );
    }
}
