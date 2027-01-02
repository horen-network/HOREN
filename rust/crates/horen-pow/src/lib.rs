#![forbid(unsafe_code)]

//! Upstream RandomX adapter for HOREN's consensus proof-of-work boundary.

use horen_consensus::{\n    BlockHeader, PowError, ProofOfWork, RANDOMX_KEY_DELAY_BLOCKS, RANDOMX_KEY_EPOCH_BLOCKS,\n};
use horen_primitives::Hash32;
use randomx_rs::{RandomXCache, RandomXFlag, RandomXVM};

pub const RANDOMX_KEY_EPOCH_BLOCKS: u64 = 2_048;
pub const RANDOMX_KEY_DELAY_BLOCKS: u64 = 64;
pub use horen_consensus::{RANDOMX_KEY_DELAY_BLOCKS as RANDOMX_KEY_DELAY_BLOCKS_PROFILE, RANDOMX_KEY_EPOCH_BLOCKS as RANDOMX_KEY_EPOCH_BLOCKS_PROFILE};\npub const RANDOMX_KEY_MAX_BYTES: usize = 60;

/// Return the ancestor height whose block hash seeds this block's RandomX VM.
/// Heights below 64 use the network-specific bootstrap key from genesis.
pub fn randomx_key_block_height(height: u64) -> Option<u64> {
    if height < RANDOMX_KEY_DELAY_BLOCKS {
        None
    } else {
        Some(
            ((height - RANDOMX_KEY_DELAY_BLOCKS) / RANDOMX_KEY_EPOCH_BLOCKS)
                * RANDOMX_KEY_EPOCH_BLOCKS,
        )
    }
}

/// Resolve the key against the candidate branch. The closure must return the
/// ancestor hash on that branch, not the local active-chain hash.
pub fn resolve_randomx_key<F>(
    height: u64,
    genesis_bootstrap_key: &[u8; 32],
    block_hash_at: F,
) -> Result<[u8; 32], KeyScheduleError>
where
    F: FnOnce(u64) -> Option<Hash32>,
{
    if genesis_bootstrap_key.iter().all(|byte| *byte == 0) {
        return Err(KeyScheduleError::ZeroBootstrapKey);
    }

    let Some(key_height) = randomx_key_block_height(height) else {
        return Ok(*genesis_bootstrap_key);
    };

    let key_block = block_hash_at(key_height).ok_or(KeyScheduleError::MissingKeyBlock)?;
    Ok(*key_block.as_bytes())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeyScheduleError {
    ZeroBootstrapKey,
    MissingKeyBlock,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RandomXEngineError {
    InvalidKeyLength,
    CacheInitializationFailed,
    VmInitializationFailed,
}

/// A light-mode verifier. RandomX VMs are not Send/Sync; use one VM per worker.
pub struct RandomXEngine {
    vm: RandomXVM,
}

impl RandomXEngine {
    /// Create a verifier for one deterministic key. RandomX keys are 1–60 bytes.
    pub fn new(key: &[u8]) -> Result<Self, RandomXEngineError> {
        if key.is_empty() || key.len() > RANDOMX_KEY_MAX_BYTES {
            return Err(RandomXEngineError::InvalidKeyLength);
        }

        let flags = RandomXFlag::FLAG_DEFAULT;
        let cache = RandomXCache::new(flags, key)
            .map_err(|_| RandomXEngineError::CacheInitializationFailed)?;
        let vm = RandomXVM::new(flags, Some(cache), None)
            .map_err(|_| RandomXEngineError::VmInitializationFailed)?;

        Ok(Self { vm })
    }

    pub fn from_key_block_hash(hash: Hash32) -> Result<Self, RandomXEngineError> {
        Self::new(hash.as_bytes())
    }
}

impl ProofOfWork for RandomXEngine {
    fn digest(&self, canonical_header: &[u8]) -> Result<Hash32, PowError> {
        if canonical_header.is_empty() {
            return Err(PowError::EngineFailure);
        }

        let result = self
            .vm
            .calculate_hash(canonical_header)
            .map_err(|_| PowError::EngineFailure)?;
        let digest: [u8; 32] = result
            .try_into()
            .map_err(|_| PowError::InvalidDigestLength)?;
        Ok(Hash32::new(digest))
    }
}


/// Result of a successful local nonce search.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MinedHeader {
    pub header: BlockHeader,
    pub digest: Hash32,
    pub attempts: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MiningError {
    ZeroAttemptLimit,
    NonceSpaceExhausted,
    ProofOfWork(PowError),
}

/// Search a bounded nonce range using the same ProofOfWork interface used by
/// consensus verification. Returns Ok(None) when the budget is spent.
pub fn mine_header_with<P: ProofOfWork>(
    header: BlockHeader,
    pow: &P,
    max_attempts: u64,
) -> Result<Option<MinedHeader>, MiningError> {
    if max_attempts == 0 {
        return Err(MiningError::ZeroAttemptLimit);
    }

    let mut nonce = header.nonce();
    for attempt in 1..=max_attempts {
        let candidate = header.with_nonce(nonce);
        let digest = pow.digest(&candidate.encode()).map_err(MiningError::ProofOfWork)?;
        if candidate.target().accepts(&digest) {
            return Ok(Some(MinedHeader { header: candidate, digest, attempts: attempt }));
        }
        if attempt != max_attempts {
            nonce = nonce.checked_add(1).ok_or(MiningError::NonceSpaceExhausted)?;
        }
    }
    Ok(None)
}

/// Local RandomX mining entry point. The caller must resolve the key from the
/// candidate branch using resolve_randomx_key; this function never consults
/// the active chain or a remote service.
pub fn mine_header(
    header: BlockHeader,
    randomx_key: &[u8],
    max_attempts: u64,
) -> Result<Option<MinedHeader>, MiningError> {
    let engine = RandomXEngine::new(randomx_key)
        .map_err(|_| MiningError::ProofOfWork(PowError::EngineFailure))?;
    mine_header_with(header, &engine, max_attempts)
}

/// Resolve the RandomX key from the candidate branch and mine without
/// accidentally consulting the active-chain tip.
pub fn mine_header_for_branch<F>(
    header: BlockHeader,
    genesis_bootstrap_key: &[u8; 32],
    block_hash_at: F,
    max_attempts: u64,
) -> Result<Option<MinedHeader>, KeyScheduleErrorOrMining>
where
    F: FnOnce(u64) -> Option<Hash32>,
{
    let key = resolve_randomx_key(header.height().get(), genesis_bootstrap_key, block_hash_at)
        .map_err(KeyScheduleErrorOrMining::KeySchedule)?;
    mine_header(header, &key, max_attempts)
        .map_err(KeyScheduleErrorOrMining::Mining)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeyScheduleErrorOrMining {
    KeySchedule(KeyScheduleError),
    Mining(MiningError),
}

#[cfg(test)]
mod tests {
    use super::*;


    struct AlwaysZero;

    impl ProofOfWork for AlwaysZero {
        fn digest(&self, _: &[u8]) -> Result<Hash32, PowError> {
            Ok(Hash32::new([0; 32]))
        }
    }

    #[test]
    fn local_nonce_search_uses_the_consensus_pow_interface() {
        use horen_consensus::{BlockHeight, PowTarget};
        use horen_primitives::NetworkId;

        let header = BlockHeader::new(
            NetworkId::new([1; 16]),
            BlockHeight::new(1),
            Hash32::new([2; 32]),
            120,
            Hash32::new([3; 32]),
            Hash32::new([4; 32]),
            PowTarget::new([0xff; 32]),
            17,
        );
        let mined = mine_header_with(header, &AlwaysZero, 10).unwrap().unwrap();
        assert_eq!(mined.header.nonce(), 17);
        assert_eq!(mined.attempts, 1);
        assert_eq!(mined.digest, Hash32::new([0; 32]));
        assert_eq!(mine_header_with(header, &AlwaysZero, 0), Err(MiningError::ZeroAttemptLimit));
    }

    #[test]
    fn delayed_key_schedule_boundaries() {
        assert_eq!(randomx_key_block_height(0), None);
        assert_eq!(randomx_key_block_height(63), None);
        assert_eq!(randomx_key_block_height(64), Some(0));
        assert_eq!(randomx_key_block_height(2_111), Some(0));
        assert_eq!(randomx_key_block_height(2_112), Some(2_048));
        assert_eq!(randomx_key_block_height(4_160), Some(4_096));
    }

    #[test]
    fn key_resolution_is_candidate_branch_relative() {
        let bootstrap = [9u8; 32];
        assert_eq!(
            resolve_randomx_key(63, &bootstrap, |_| None),
            Ok(bootstrap)
        );
        assert_eq!(
            resolve_randomx_key(64, &bootstrap, |height| {
                assert_eq!(height, 0);
                Some(Hash32::new([1; 32]))
            }),
            Ok([1; 32])
        );
        assert_eq!(
            resolve_randomx_key(2_112, &bootstrap, |height| {
                assert_eq!(height, 2_048);
                Some(Hash32::new([2; 32]))
            }),
            Ok([2; 32])
        );
        assert_eq!(
            resolve_randomx_key(64, &bootstrap, |_| None),
            Err(KeyScheduleError::MissingKeyBlock)
        );
    }

    #[test]
    fn zero_bootstrap_key_is_rejected() {
        assert_eq!(
            resolve_randomx_key(0, &[0; 32], |_| None),
            Err(KeyScheduleError::ZeroBootstrapKey)
        );
    }

    #[test]
    fn official_upstream_randomx_known_answer_vector() {
        // tevador/RandomX src/tests/tests.cpp, "Hash test 1a":
        // key="test key 000", input="This is a test".
        let engine = RandomXEngine::new(b"test key 000").unwrap();
        let digest = engine.digest(b"This is a test").unwrap();
        assert_eq!(
            digest.as_bytes(),
            &[
                0x63, 0x91, 0x83, 0xaa, 0xe1, 0xbf, 0x4c, 0x9a, 0x35, 0x88, 0x4c, 0xb4, 0x6b,
                0x09, 0xca, 0xd9, 0x17, 0x5f, 0x04, 0xef, 0xd7, 0x68, 0x4e, 0x72, 0x62, 0xa0,
                0xac, 0x1c, 0x2f, 0x0b, 0x4e, 0x3f,
            ]
        );
    }
}
