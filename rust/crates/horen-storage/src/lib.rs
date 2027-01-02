#![forbid(unsafe_code)]

//! Persistent chain index and atomic canonical-state transitions.
//!
//! This crate is deliberately consensus-agnostic: callers MUST fully validate
//! headers, RandomX, bodies, transactions, proofs and state deltas before
//! inserting a block. It persists validated records and chooses between
//! branches only by strictly greater cumulative work. A reorganization,
//! including all state undo/redo and canonical indexes, is one ACID write
//! transaction.

use horen_primitives::Hash32;
use redb::{Database, ReadableDatabase, ReadableTable, TableDefinition};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

const BLOCKS: TableDefinition<&[u8], &[u8]> = TableDefinition::new("blocks_v1");
const DELTAS: TableDefinition<&[u8], &[u8]> = TableDefinition::new("block_deltas_v1");
const UNDO: TableDefinition<&[u8], &[u8]> = TableDefinition::new("block_undo_v1");
const CANONICAL: TableDefinition<&[u8], &[u8]> = TableDefinition::new("canonical_height_v1");
const STATE: TableDefinition<&[u8], &[u8]> = TableDefinition::new("chain_state_v1");
const META: TableDefinition<&[u8], &[u8]> = TableDefinition::new("chain_meta_v1");

const META_TIP: &[u8] = b"tip";
const META_GENESIS: &[u8] = b"genesis";
const MAX_HEADER_BYTES: usize = 256 * 1024;
const MAX_BODY_BYTES: usize = 4 * 1024 * 1024;
// A 4 MiB block can contain just over 1,000 minimal transactions, each
// carrying up to 64 nullifiers and 64 output commitments. Leave room for
// coinbase outputs and issuance metadata as well.
const MAX_CHANGES: usize = 131_072;
const MAX_KEY_BYTES: usize = 1_024;
const MAX_VALUE_BYTES: usize = 1_048_576;
// Bound the aggregate encoded delta/undo record, not only each individual
// value, so malformed callers cannot request multi-gigabyte allocations.
const MAX_DELTA_BYTES: usize = 16 * 1024 * 1024;
const MAX_REORG_BLOCKS: usize = 100_000;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BlockRecord {
    pub hash: Hash32,
    pub parent: Option<Hash32>,
    pub height: u64,
    /// Unsigned 256-bit cumulative work, big-endian.
    pub cumulative_work: [u8; 32],
    pub header: Vec<u8>,
    pub body: Vec<u8>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StateChange {
    pub key: Vec<u8>,
    /// None deletes the key; Some(value) inserts/replaces it.
    pub value: Option<Vec<u8>>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChainTip {
    pub hash: Hash32,
    pub height: u64,
    pub cumulative_work: [u8; 32],
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct StorageError(pub String);

impl std::fmt::Display for StorageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for StorageError {}

fn fail<E: std::fmt::Display>(error: E) -> StorageError {
    StorageError(error.to_string())
}

fn encode_block(block: &BlockRecord) -> Result<Vec<u8>, StorageError> {
    if block.header.len() > MAX_HEADER_BYTES || block.body.len() > MAX_BODY_BYTES {
        return Err(StorageError("block header or body exceeds storage bound".into()));
    }
    let header_len = u32::try_from(block.header.len()).map_err(fail)?;
    let body_len = u32::try_from(block.body.len()).map_err(fail)?;
    let mut out = Vec::with_capacity(1 + 8 + 1 + 32 + 32 + 8 + block.header.len() + block.body.len());
    out.push(1);
    out.extend_from_slice(&block.height.to_be_bytes());
    match block.parent {
        Some(parent) => { out.push(1); out.extend_from_slice(parent.as_bytes()); }
        None => out.push(0),
    }
    out.extend_from_slice(&block.cumulative_work);
    out.extend_from_slice(&header_len.to_be_bytes());
    out.extend_from_slice(&body_len.to_be_bytes());
    out.extend_from_slice(&block.header);
    out.extend_from_slice(&block.body);
    Ok(out)
}

fn decode_block(bytes: &[u8], hash: Hash32) -> Result<BlockRecord, StorageError> {
    let mut c = Cursor { bytes, pos: 0 };
    if c.u8()? != 1 { return Err(StorageError("unsupported stored block version".into())); }
    let height = c.u64()?;
    let parent = match c.u8()? {
        0 => None,
        1 => Some(Hash32::new(c.array::<32>()?)),
        _ => return Err(StorageError("invalid stored parent marker".into())),
    };
    let cumulative_work = c.array::<32>()?;
    let header_len = c.u32()? as usize;
    let body_len = c.u32()? as usize;
    if header_len > MAX_HEADER_BYTES || body_len > MAX_BODY_BYTES {
        return Err(StorageError("stored block exceeds configured bound".into()));
    }
    let header = c.take(header_len)?.to_vec();
    let body = c.take(body_len)?.to_vec();
    if c.pos != bytes.len() { return Err(StorageError("trailing bytes in stored block".into())); }
    Ok(BlockRecord { hash, parent, height, cumulative_work, header, body })
}

fn encode_changes(changes: &[StateChange]) -> Result<Vec<u8>, StorageError> {
    if changes.len() > MAX_CHANGES { return Err(StorageError("too many state changes".into())); }
    let mut seen = HashSet::with_capacity(changes.len());
    let mut out = Vec::with_capacity(4);
    out.extend_from_slice(&(changes.len() as u32).to_be_bytes());
    let mut encoded_len = 4usize;
    for change in changes {
        if change.key.is_empty() || change.key.len() > MAX_KEY_BYTES || !seen.insert(change.key.as_slice()) {
            return Err(StorageError("empty, oversized, or duplicate state key in block delta".into()));
        }
        let change_len = 4usize
            .checked_add(change.key.len())
            .and_then(|length| length.checked_add(1))
            .and_then(|length| match &change.value {
                None => Some(length),
                Some(value) if value.len() <= MAX_VALUE_BYTES => {
                    length.checked_add(4)?.checked_add(value.len())
                }
                Some(_) => None,
            })
            .ok_or_else(|| StorageError("state delta entry exceeds configured bound".into()))?;
        encoded_len = encoded_len.checked_add(change_len)
            .filter(|length| *length <= MAX_DELTA_BYTES)
            .ok_or_else(|| StorageError("aggregate state delta exceeds configured bound".into()))?;

        out.extend_from_slice(&(change.key.len() as u32).to_be_bytes());
        out.extend_from_slice(&change.key);
        match &change.value {
            None => out.push(0),
            Some(value) => {
                out.push(1);
                out.extend_from_slice(&(value.len() as u32).to_be_bytes());
                out.extend_from_slice(value);
            }
        }
    }
    Ok(out)
}

fn decode_changes(bytes: &[u8]) -> Result<Vec<StateChange>, StorageError> {
    if bytes.len() > MAX_DELTA_BYTES {
        return Err(StorageError("stored state delta exceeds aggregate bound".into()));
    }
    let mut c = Cursor { bytes, pos: 0 };
    let count = c.u32()? as usize;
    if count > MAX_CHANGES { return Err(StorageError("stored state delta exceeds bound".into())); }
    let mut changes = Vec::with_capacity(count);
    let mut seen = HashSet::with_capacity(count);
    for _ in 0..count {
        let key_len = c.u32()? as usize;
        if key_len == 0 || key_len > MAX_KEY_BYTES { return Err(StorageError("invalid stored state key length".into())); }
        let key = c.take(key_len)?.to_vec();
        if !seen.insert(key.clone()) { return Err(StorageError("duplicate stored state key".into())); }
        let value = match c.u8()? {
            0 => None,
            1 => {
                let len = c.u32()? as usize;
                if len > MAX_VALUE_BYTES { return Err(StorageError("stored state value exceeds bound".into())); }
                Some(c.take(len)?.to_vec())
            }
            _ => return Err(StorageError("invalid stored state value marker".into())),
        };
        changes.push(StateChange { key, value });
    }
    if c.pos != bytes.len() { return Err(StorageError("trailing bytes in stored state delta".into())); }
    Ok(changes)
}

struct Cursor<'a> { bytes: &'a [u8], pos: usize }
impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], StorageError> {
        let end = self.pos.checked_add(n).ok_or_else(|| StorageError("length overflow".into()))?;
        let part = self.bytes.get(self.pos..end).ok_or_else(|| StorageError("truncated stored record".into()))?;
        self.pos = end;
        Ok(part)
    }
    fn array<const N: usize>(&mut self) -> Result<[u8; N], StorageError> {
        self.take(N)?.try_into().map_err(|_| StorageError("truncated fixed-width field".into()))
    }
    fn u8(&mut self) -> Result<u8, StorageError> { Ok(self.array::<1>()?[0]) }
    fn u32(&mut self) -> Result<u32, StorageError> { Ok(u32::from_be_bytes(self.array()?)) }
    fn u64(&mut self) -> Result<u64, StorageError> { Ok(u64::from_be_bytes(self.array()?)) }
}

fn encode_undo(entries: &[(Vec<u8>, Option<Vec<u8>>)]) -> Result<Vec<u8>, StorageError> {
    let changes: Vec<StateChange> = entries.iter().map(|(key, value)| StateChange { key: key.clone(), value: value.clone() }).collect();
    encode_changes(&changes)
}
fn decode_undo(bytes: &[u8]) -> Result<Vec<StateChange>, StorageError> { decode_changes(bytes) }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StorageAudit {
    pub blocks: usize,
    pub canonical_blocks: usize,
    pub state_entries: usize,
    pub undo_records: usize,
}

pub struct ChainStore { db: Database }

impl ChainStore {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        let path = path.as_ref();
        let db = if path.exists() { Database::open(path).map_err(fail)? } else { Database::create(path).map_err(fail)? };
        Ok(Self { db })
    }

    /// Audit every stored block/delta, the canonical ancestry, undo records
    /// and the materialized state. This is a corruption detector, not a
    /// consensus verifier; callers still validate block consensus separately.
    pub fn audit_storage_integrity(&self) -> Result<StorageAudit, StorageError> {
        let read = self.db.begin_read().map_err(fail)?;
        let mut blocks_by_hash = HashMap::<Hash32, BlockRecord>::new();
        {
            let table = read.open_table(BLOCKS).map_err(fail)?;
            for entry in table.iter().map_err(fail)? {
                let (key, value) = entry.map_err(fail)?;
                let hash: [u8; 32] = key.value().try_into()
                    .map_err(|_| StorageError("stored block key is not 32 bytes".into()))?;
                let hash = Hash32::new(hash);
                let block = decode_block(value.value(), hash)?;
                if blocks_by_hash.insert(hash, block).is_some() {
                    return Err(StorageError("duplicate stored block hash".into()));
                }
            }
        }

        let mut deltas_by_hash = HashMap::<Hash32, Vec<StateChange>>::new();
        {
            let table = read.open_table(DELTAS).map_err(fail)?;
            for entry in table.iter().map_err(fail)? {
                let (key, value) = entry.map_err(fail)?;
                let hash: [u8; 32] = key.value().try_into()
                    .map_err(|_| StorageError("stored delta key is not 32 bytes".into()))?;
                let hash = Hash32::new(hash);
                if !blocks_by_hash.contains_key(&hash) {
                    return Err(StorageError("state delta references an unknown block".into()));
                }
                let changes = decode_changes(value.value())?;
                if deltas_by_hash.insert(hash, changes).is_some() {
                    return Err(StorageError("duplicate stored state delta".into()));
                }
            }
        }

        let mut undo_by_hash = HashMap::<Hash32, Vec<StateChange>>::new();
        {
            let table = read.open_table(UNDO).map_err(fail)?;
            for entry in table.iter().map_err(fail)? {
                let (key, value) = entry.map_err(fail)?;
                let hash: [u8; 32] = key.value().try_into()
                    .map_err(|_| StorageError("stored undo key is not 32 bytes".into()))?;
                let hash = Hash32::new(hash);
                let block = blocks_by_hash.get(&hash)
                    .ok_or_else(|| StorageError("undo record references an unknown block".into()))?;
                if block.height == 0 {
                    return Err(StorageError("genesis must not have an undo record".into()));
                }
                let changes = decode_undo(value.value())?;
                if undo_by_hash.insert(hash, changes).is_some() {
                    return Err(StorageError("duplicate stored undo record".into()));
                }
            }
        }

        let mut canonical_by_height = BTreeMap::<u64, Hash32>::new();
        {
            let table = read.open_table(CANONICAL).map_err(fail)?;
            for entry in table.iter().map_err(fail)? {
                let (key, value) = entry.map_err(fail)?;
                let height_bytes: [u8; 8] = key.value().try_into()
                    .map_err(|_| StorageError("canonical height key is not 8 bytes".into()))?;
                let hash_bytes: [u8; 32] = value.value().try_into()
                    .map_err(|_| StorageError("canonical block hash is not 32 bytes".into()))?;
                if canonical_by_height.insert(u64::from_be_bytes(height_bytes), Hash32::new(hash_bytes)).is_some() {
                    return Err(StorageError("duplicate canonical height".into()));
                }
            }
        }

        let (meta_tip, meta_genesis) = {
            let table = read.open_table(META).map_err(fail)?;
            let tip = table.get(META_TIP).map_err(fail)?
                .map(|value| value.value().try_into().map(Hash32::new)
                    .map_err(|_| StorageError("corrupt canonical tip metadata".into())))
                .transpose()?;
            let genesis = table.get(META_GENESIS).map_err(fail)?
                .map(|value| value.value().try_into().map(Hash32::new)
                    .map_err(|_| StorageError("corrupt genesis metadata".into())))
                .transpose()?;
            (tip, genesis)
        };

        let mut materialized_state = BTreeMap::<Vec<u8>, Vec<u8>>::new();
        {
            let table = read.open_table(STATE).map_err(fail)?;
            for entry in table.iter().map_err(fail)? {
                let (key, value) = entry.map_err(fail)?;
                let key = key.value();
                let value = value.value();
                if key.is_empty() || key.len() > MAX_KEY_BYTES || value.len() > MAX_VALUE_BYTES {
                    return Err(StorageError("materialized state entry exceeds storage bounds".into()));
                }
                materialized_state.insert(key.to_vec(), value.to_vec());
            }
        }
        drop(read);

        let genesis_blocks = blocks_by_hash.values()
            .filter(|block| block.parent.is_none() && block.height == 0)
            .count();
        if !blocks_by_hash.is_empty() && genesis_blocks != 1 {
            return Err(StorageError("database must contain exactly one Genesis block".into()));
        }

        for (hash, block) in &blocks_by_hash {
            if !deltas_by_hash.contains_key(hash) {
                return Err(StorageError("stored block has no state delta".into()));
            }
            match block.parent {
                None if block.height == 0 => {}
                None => return Err(StorageError("non-genesis block has no parent".into())),
                Some(parent_hash) => {
                    let parent = blocks_by_hash.get(&parent_hash)
                        .ok_or_else(|| StorageError("stored block parent is missing".into()))?;
                    if parent.height.checked_add(1) != Some(block.height)
                        || block.cumulative_work <= parent.cumulative_work
                    {
                        return Err(StorageError("stored block ancestry or cumulative work is inconsistent".into()));
                    }
                }
            }
        }

        let mut replayed_state = BTreeMap::<Vec<u8>, Vec<u8>>::new();
        let mut previous_hash = None;
        for (expected_height, (height, hash)) in canonical_by_height.iter().enumerate() {
            if *height != expected_height as u64 {
                return Err(StorageError("canonical height index contains a gap".into()));
            }
            let block = blocks_by_hash.get(hash)
                .ok_or_else(|| StorageError("canonical index references a missing block".into()))?;
            if block.height != *height || block.parent != previous_hash {
                return Err(StorageError("canonical ancestry does not match height index".into()));
            }
            let delta = deltas_by_hash.get(hash)
                .ok_or_else(|| StorageError("canonical delta missing".into()))?;
            if *height > 0 {
                let undo = undo_by_hash.get(hash)
                    .ok_or_else(|| StorageError("canonical block is missing its undo record".into()))?;
                let delta_keys: HashSet<&[u8]> = delta.iter().map(|change| change.key.as_slice()).collect();
                let undo_keys: HashSet<&[u8]> = undo.iter().map(|change| change.key.as_slice()).collect();
                if delta_keys != undo_keys {
                    return Err(StorageError("canonical undo keys do not match its state delta".into()));
                }
                for change in undo {
                    match (replayed_state.get(&change.key), &change.value) {
                        (Some(current), Some(previous)) if current == previous => {}
                        (None, None) => {}
                        _ => return Err(StorageError("canonical undo record does not match pre-block state".into())),
                    }
                }
            }
            for change in delta {
                match &change.value {
                    Some(value) => { replayed_state.insert(change.key.clone(), value.clone()); }
                    None => { replayed_state.remove(&change.key); }
                }
            }
            previous_hash = Some(*hash);
        }

        match (canonical_by_height.first_key_value(), canonical_by_height.last_key_value(), meta_genesis, meta_tip) {
            (None, None, None, None) if blocks_by_hash.is_empty() => {}
            (Some((zero, genesis)), Some((last_height, tip)), Some(meta_genesis), Some(meta_tip))
                if *zero == 0 && *genesis == meta_genesis && *tip == meta_tip
                    && previous_hash == Some(meta_tip)
                    && last_height.checked_add(1) == Some(canonical_by_height.len() as u64) => {}
            _ => return Err(StorageError("canonical indexes and chain metadata disagree".into())),
        }

        if replayed_state != materialized_state {
            return Err(StorageError("materialized chain state differs from replayed canonical deltas".into()));
        }

        Ok(StorageAudit {
            blocks: blocks_by_hash.len(),
            canonical_blocks: canonical_by_height.len(),
            state_entries: materialized_state.len(),
            undo_records: undo_by_hash.len(),
        })
    }

    /// Persist a fully validated block and its deterministic state delta.
    /// The block is not made canonical until activate_tip selects it by work.
    pub fn insert_block(&self, block: &BlockRecord, changes: &[StateChange]) -> Result<(), StorageError> {
        let encoded = encode_block(block)?;
        let delta = encode_changes(changes)?;
        let hash = block.hash.as_bytes();
        let txn = self.db.begin_write().map_err(fail)?;
        {
            let mut blocks = txn.open_table(BLOCKS).map_err(fail)?;
            if blocks.get(hash.as_slice()).map_err(fail)?.is_some() {
                return Err(StorageError("block already exists".into()));
            }
            match block.parent {
                None => {
                    if block.height != 0 {
                        return Err(StorageError("genesis must be height zero".into()));
                    }
                    let meta = txn.open_table(META).map_err(fail)?;
                    if meta.get(META_GENESIS).map_err(fail)?.is_some() {
                        return Err(StorageError("a genesis block is already stored".into()));
                    }
                    drop(meta);
                }
                Some(parent_hash) => {
                    let parent_raw = blocks.get(parent_hash.as_bytes().as_slice()).map_err(fail)?
                        .ok_or_else(|| StorageError("parent block is unknown".into()))?;
                    let parent = decode_block(parent_raw.value(), parent_hash)?;
                    if parent.height.checked_add(1) != Some(block.height) {
                        return Err(StorageError("block height does not follow its parent".into()));
                    }
                    if block.cumulative_work <= parent.cumulative_work {
                        return Err(StorageError("cumulative work must strictly increase".into()));
                    }
                }
            }
            blocks.insert(hash.as_slice(), encoded.as_slice()).map_err(fail)?;
        }
        {
            let mut deltas = txn.open_table(DELTAS).map_err(fail)?;
            deltas.insert(hash.as_slice(), delta.as_slice()).map_err(fail)?;
        }
        if block.parent.is_none() {
            let mut meta = txn.open_table(META).map_err(fail)?;
            meta.insert(META_GENESIS, hash.as_slice()).map_err(fail)?;
        }
        txn.commit().map_err(fail)?;
        Ok(())
    }

    /// Initialize a completely empty database with its already-validated
    /// genesis block and deterministic initial state in one ACID transaction.
    ///
    /// This method performs storage-shape checks only. Consensus, genesis ID,
    /// PoW, descriptor, body and state-root validation remain the caller's
    /// responsibility. It refuses to modify any database containing records.
    pub fn initialize_genesis(
        &self,
        block: &BlockRecord,
        changes: &[StateChange],
    ) -> Result<(), StorageError> {
        if block.parent.is_some() || block.height != 0 {
            return Err(StorageError(
                "genesis must be parentless and height zero".into(),
            ));
        }

        let encoded_block = encode_block(block)?;
        let encoded_delta = encode_changes(changes)?;
        let prior: Vec<(Vec<u8>, Option<Vec<u8>>)> = changes
            .iter()
            .map(|change| (change.key.clone(), None))
            .collect();
        let encoded_undo = encode_undo(&prior)?;
        let hash = block.hash.as_bytes();

        let txn = self.db.begin_write().map_err(fail)?;
        let mut blocks = txn.open_table(BLOCKS).map_err(fail)?;
        let mut deltas = txn.open_table(DELTAS).map_err(fail)?;
        let mut undo = txn.open_table(UNDO).map_err(fail)?;
        let mut canonical = txn.open_table(CANONICAL).map_err(fail)?;
        let mut state = txn.open_table(STATE).map_err(fail)?;
        let mut meta = txn.open_table(META).map_err(fail)?;

        // Treat any pre-existing record as a non-empty or partially
        // initialized database. Never attempt an implicit repair/reset here.
        let has_existing_records =
            blocks.iter().map_err(fail)?.next().transpose().map_err(fail)?.is_some()
            || deltas.iter().map_err(fail)?.next().transpose().map_err(fail)?.is_some()
            || undo.iter().map_err(fail)?.next().transpose().map_err(fail)?.is_some()
            || canonical.iter().map_err(fail)?.next().transpose().map_err(fail)?.is_some()
            || state.iter().map_err(fail)?.next().transpose().map_err(fail)?.is_some()
            || meta.iter().map_err(fail)?.next().transpose().map_err(fail)?.is_some();
        if has_existing_records {
            return Err(StorageError(
                "cannot initialize genesis: database is not completely empty".into(),
            ));
        }

        blocks.insert(hash.as_slice(), encoded_block.as_slice()).map_err(fail)?;
        deltas.insert(hash.as_slice(), encoded_delta.as_slice()).map_err(fail)?;
        undo.insert(hash.as_slice(), encoded_undo.as_slice()).map_err(fail)?;
        canonical
            .insert(&0u64.to_be_bytes(), hash.as_slice())
            .map_err(fail)?;

        for change in changes {
            match &change.value {
                Some(value) => {
                    state.insert(change.key.as_slice(), value.as_slice()).map_err(fail)?;
                }
                None => {
                    state.remove(change.key.as_slice()).map_err(fail)?;
                }
            }
        }

        meta.insert(META_GENESIS, hash.as_slice()).map_err(fail)?;
        meta.insert(META_TIP, hash.as_slice()).map_err(fail)?;

        drop(meta);
        drop(state);
        drop(canonical);
        drop(undo);
        drop(deltas);
        drop(blocks);
        txn.commit().map_err(fail)?;
        Ok(())
    }

    /// Activate a stored candidate only if its cumulative work strictly
    /// exceeds the current tip. Detach/attach, undo records, state and height
    /// indexes are committed atomically.
    pub fn activate_tip(&self, candidate: Hash32) -> Result<bool, StorageError> {
        let txn = self.db.begin_write().map_err(fail)?;
        let mut blocks = txn.open_table(BLOCKS).map_err(fail)?;
        let mut deltas = txn.open_table(DELTAS).map_err(fail)?;
        let mut undo = txn.open_table(UNDO).map_err(fail)?;
        let mut canonical = txn.open_table(CANONICAL).map_err(fail)?;
        let mut state = txn.open_table(STATE).map_err(fail)?;
        let mut meta = txn.open_table(META).map_err(fail)?;

        let candidate_raw = blocks.get(candidate.as_bytes().as_slice()).map_err(fail)?
            .ok_or_else(|| StorageError("candidate block is unknown".into()))?;
        let candidate_record = decode_block(candidate_raw.value(), candidate)?;
        let current_tip = match meta.get(META_TIP).map_err(fail)? {
            Some(value) => Some(Hash32::new(value.value().try_into().map_err(|_| StorageError("corrupt tip hash".into()))?)),
            None => None,
        };
        if current_tip == Some(candidate) { return Ok(false); }

        let mut attach = Vec::<BlockRecord>::new();
        let mut detach = Vec::<BlockRecord>::new();
        let mut candidate_cursor = candidate_record.clone();
        let mut active_cursor = match current_tip {
            Some(hash) => {
                let raw = blocks.get(hash.as_bytes().as_slice()).map_err(fail)?
                    .ok_or_else(|| StorageError("canonical tip record missing".into()))?;
                Some(decode_block(raw.value(), hash)?)
            }
            None => None,
        };

        // Align heights, then walk both branches to their common ancestor.
        while let Some(active) = active_cursor.as_ref() {
            if candidate_cursor.height > active.height {
                attach.push(candidate_cursor.clone());
                candidate_cursor = load_parent(&blocks, &candidate_cursor)?;
            } else if active.height > candidate_cursor.height {
                detach.push(active.clone());
                active_cursor = Some(load_parent(&blocks, active)?);
            } else if candidate_cursor.hash != active.hash {
                attach.push(candidate_cursor.clone());
                candidate_cursor = load_parent(&blocks, &candidate_cursor)?;
                detach.push(active.clone());
                active_cursor = Some(load_parent(&blocks, active)?);
            } else { break; }
            if attach.len() + detach.len() > MAX_REORG_BLOCKS {
                return Err(StorageError("candidate reorganization exceeds local safety bound".into()));
            }
        }
        if current_tip.is_some() && active_cursor.is_none() && candidate_cursor.parent.is_some() {
            return Err(StorageError("candidate branch does not connect to canonical genesis".into()));
        }
        // If there is no active tip, attach the complete candidate ancestry.
        if current_tip.is_none() {
            loop {
                attach.push(candidate_cursor.clone());
                match candidate_cursor.parent {
                    Some(_) => candidate_cursor = load_parent(&blocks, &candidate_cursor)?,
                    None => break,
                }
                if attach.len() > MAX_REORG_BLOCKS { return Err(StorageError("candidate chain exceeds activation bound".into())); }
            }
        } else if active_cursor.is_none() && candidate_cursor.parent.is_none() {
            // The two paths met at genesis only after the last loop iteration.
            // A different genesis is rejected below by the genesis hash check.
        }

        let active_work = match current_tip {
            Some(hash) => {
                let raw = blocks.get(hash.as_bytes().as_slice()).map_err(fail)?.ok_or_else(|| StorageError("canonical tip missing".into()))?;
                decode_block(raw.value(), hash)?.cumulative_work
            }
            None => [0; 32],
        };
        if candidate_record.cumulative_work <= active_work { return Ok(false); }

        // Require the paths to share the stored genesis.
        let stored_genesis = meta.get(META_GENESIS).map_err(fail)?
            .ok_or_else(|| StorageError("genesis metadata missing".into()))?;
        let genesis_hash = Hash32::new(stored_genesis.value().try_into().map_err(|_| StorageError("corrupt genesis hash".into()))?);
        let candidate_root = attach.last().map_or(candidate_record.hash, |root| root.hash);
        if candidate_root != genesis_hash && current_tip.is_none() {
            return Err(StorageError("candidate does not descend from configured genesis".into()));
        }
        if current_tip.is_some() {
            let fork_hash = candidate_cursor.hash;
            if candidate_cursor.parent.is_none() && fork_hash != genesis_hash {
                return Err(StorageError("candidate fork belongs to a different genesis".into()));
            }
        }

        // Undo old canonical blocks, tip down to (but excluding) fork point.
        for block in &detach {
            let raw = undo.get(block.hash.as_bytes().as_slice()).map_err(fail)?
                .ok_or_else(|| StorageError("missing undo record for canonical block".into()))?;
            let prior = decode_undo(raw.value())?;
            for change in prior {
                match change.value {
                    Some(value) => { state.insert(change.key.as_slice(), value.as_slice()).map_err(fail)?; }
                    None => { state.remove(change.key.as_slice()).map_err(fail)?; }
                }
            }
            canonical.remove(&block.height.to_be_bytes()).map_err(fail)?;
        }

        // Attach in ancestor-to-tip order; capture the previous value for each
        // key so any later detach restores the exact pre-block state.
        for block in attach.iter().rev() {
            let raw = deltas.get(block.hash.as_bytes().as_slice()).map_err(fail)?
                .ok_or_else(|| StorageError("missing state delta for candidate block".into()))?;
            let changes = decode_changes(raw.value())?;
            let mut prior = Vec::with_capacity(changes.len());
            for change in changes {
                let old = state.get(change.key.as_slice()).map_err(fail)?.map(|v| v.value().to_vec());
                prior.push((change.key.clone(), old));
                match change.value {
                    Some(value) => { state.insert(change.key.as_slice(), value.as_slice()).map_err(fail)?; }
                    None => { state.remove(change.key.as_slice()).map_err(fail)?; }
                }
            }
            let encoded_undo = encode_undo(&prior)?;
            undo.insert(block.hash.as_bytes().as_slice(), encoded_undo.as_slice()).map_err(fail)?;
            canonical.insert(&block.height.to_be_bytes(), block.hash.as_bytes().as_slice()).map_err(fail)?;
        }
        meta.insert(META_TIP, candidate.as_bytes().as_slice()).map_err(fail)?;
        drop(meta);
        drop(state);
        drop(canonical);
        drop(undo);
        drop(deltas);
        drop(blocks);
        txn.commit().map_err(fail)?;
        Ok(true)
    }

    pub fn tip(&self) -> Result<Option<ChainTip>, StorageError> {
        let txn = self.db.begin_read().map_err(fail)?;
        let meta = txn.open_table(META).map_err(fail)?;
        let hash = match meta.get(META_TIP).map_err(fail)? {
            Some(value) => Hash32::new(value.value().try_into().map_err(|_| StorageError("corrupt tip hash".into()))?),
            None => return Ok(None),
        };
        drop(meta);
        let blocks = txn.open_table(BLOCKS).map_err(fail)?;
        let raw = blocks.get(hash.as_bytes().as_slice()).map_err(fail)?.ok_or_else(|| StorageError("tip block missing".into()))?;
        let block = decode_block(raw.value(), hash)?;
        Ok(Some(ChainTip { hash, height: block.height, cumulative_work: block.cumulative_work }))
    }

    /// Reconstruct the deterministic state at any stored block by replaying
    /// its already-validated ancestor deltas from genesis. This is required
    /// for validating side branches without accidentally using active-tip state.
    pub fn state_entries_at(&self, block_hash: Hash32) -> Result<Vec<(Vec<u8>, Vec<u8>)>, StorageError> {
        let txn = self.db.begin_read().map_err(fail)?;
        let blocks = txn.open_table(BLOCKS).map_err(fail)?;
        let deltas = txn.open_table(DELTAS).map_err(fail)?;
        let meta = txn.open_table(META).map_err(fail)?;
        let configured_genesis = meta.get(META_GENESIS).map_err(fail)?
            .ok_or_else(|| StorageError("configured genesis metadata is missing".into()))?;
        let configured_genesis = Hash32::new(
            configured_genesis.value().try_into()
                .map_err(|_| StorageError("corrupt configured genesis hash".into()))?,
        );

        let raw = blocks.get(block_hash.as_bytes().as_slice()).map_err(fail)?
            .ok_or_else(|| StorageError("state snapshot block is unknown".into()))?;
        let mut cursor = decode_block(raw.value(), block_hash)?;
        let mut ancestry = Vec::new();

        loop {
            ancestry.push(cursor.clone());
            if ancestry.len() > MAX_REORG_BLOCKS {
                return Err(StorageError("state reconstruction exceeds ancestry bound".into()));
            }
            match cursor.parent {
                Some(parent_hash) => {
                    let parent_raw = blocks.get(parent_hash.as_bytes().as_slice()).map_err(fail)?
                        .ok_or_else(|| StorageError("state reconstruction parent is missing".into()))?;
                    let parent = decode_block(parent_raw.value(), parent_hash)?;
                    if parent.height.checked_add(1) != Some(cursor.height) {
                        return Err(StorageError("state reconstruction ancestry has invalid heights".into()));
                    }
                    cursor = parent;
                }
                None => {
                    if cursor.height != 0 || cursor.hash != configured_genesis {
                        return Err(StorageError(
                            "state reconstruction root does not match configured genesis".into(),
                        ));
                    }
                    break;
                }
            }
        }

        ancestry.reverse();
        let mut state = BTreeMap::<Vec<u8>, Vec<u8>>::new();
        for block in ancestry {
            let raw = deltas.get(block.hash.as_bytes().as_slice()).map_err(fail)?
                .ok_or_else(|| StorageError("state reconstruction delta is missing".into()))?;
            for change in decode_changes(raw.value())? {
                match change.value {
                    Some(value) => { state.insert(change.key, value); }
                    None => { state.remove(&change.key); }
                }
            }
        }
        Ok(state.into_iter().collect())
    }

    /// Return a deterministic snapshot of the currently active state.
    /// This is suitable for rebuilding the prototype ChainState only when
    /// the caller has established that its parent is the active chain tip.
    pub fn state_entries(&self) -> Result<Vec<(Vec<u8>, Vec<u8>)>, StorageError> {
        let txn = self.db.begin_read().map_err(fail)?;
        let table = txn.open_table(STATE).map_err(fail)?;
        let mut entries = Vec::new();
        for item in table.iter().map_err(fail)? {
            let (key, value) = item.map_err(fail)?;
            entries.push((key.value().to_vec(), value.value().to_vec()));
        }
        entries.sort_unstable_by(|left, right| left.0.cmp(&right.0));
        Ok(entries)
    }

    pub fn get_state(&self, key: &[u8]) -> Result<Option<Vec<u8>>, StorageError> {
        let txn = self.db.begin_read().map_err(fail)?;
        let table = txn.open_table(STATE).map_err(fail)?;
        Ok(table.get(key).map_err(fail)?.map(|value| value.value().to_vec()))
    }

    pub fn get_block(&self, hash: Hash32) -> Result<Option<BlockRecord>, StorageError> {
        let txn = self.db.begin_read().map_err(fail)?;
        let table = txn.open_table(BLOCKS).map_err(fail)?;
        table.get(hash.as_bytes().as_slice()).map_err(fail)?
            .map(|value| decode_block(value.value(), hash)).transpose()
    }

    pub fn canonical_hash(&self, height: u64) -> Result<Option<Hash32>, StorageError> {
        let txn = self.db.begin_read().map_err(fail)?;
        let table = txn.open_table(CANONICAL).map_err(fail)?;
        table.get(&height.to_be_bytes()).map_err(fail)?
            .map(|value| value.value().try_into().map(Hash32::new).map_err(|_| StorageError("corrupt canonical hash".into())))
            .transpose()
    }
}

fn load_parent(
    blocks: &redb::Table<'_, &[u8], &[u8]>,
    child: &BlockRecord,
) -> Result<BlockRecord, StorageError> {
    let parent = child.parent.ok_or_else(|| StorageError("chain path ended before common genesis".into()))?;
    let raw = blocks.get(parent.as_bytes().as_slice()).map_err(fail)?
        .ok_or_else(|| StorageError("block ancestry is incomplete".into()))?;
    decode_block(raw.value(), parent)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn block(id: u8, parent: Option<Hash32>, height: u64, work: u8) -> BlockRecord {
        BlockRecord {
            hash: Hash32::new([id; 32]), parent, height,
            cumulative_work: [work; 32], header: vec![id, height as u8],
            body: vec![id, 1, 2, 3],
        }
    }
    fn change(key: &[u8], value: Option<&[u8]>) -> StateChange {
        StateChange { key: key.to_vec(), value: value.map(ToOwned::to_owned) }
    }

    #[test]
    fn storage_audit_checks_reopened_database_and_state_replay() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("audit.redb");
        let genesis = block(41, None, 0, 0);
        let one = block(42, Some(genesis.hash), 1, 1);
        {
            let store = ChainStore::open(&path).unwrap();
            store.initialize_genesis(&genesis, &[change(b"balance", Some(b"10"))]).unwrap();
            store.insert_block(&one, &[change(b"balance", Some(b"9"))]).unwrap();
            assert!(store.activate_tip(one.hash).unwrap());
            assert_eq!(store.audit_storage_integrity().unwrap().canonical_blocks, 2);
        }
        let reopened = ChainStore::open(&path).unwrap();
        let audit = reopened.audit_storage_integrity().unwrap();
        assert_eq!(audit.blocks, 2);
        assert_eq!(audit.canonical_blocks, 2);
        assert_eq!(audit.state_entries, 1);
        assert_eq!(audit.undo_records, 1);
    }

    #[test]
    fn storage_audit_fails_closed_when_materialized_state_is_corrupted() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("corrupt.redb");
        let genesis = block(51, None, 0, 0);
        {
            let store = ChainStore::open(&path).unwrap();
            store.initialize_genesis(&genesis, &[change(b"balance", Some(b"10"))]).unwrap();
        }
        {
            let db = Database::open(&path).unwrap();
            let write = db.begin_write().unwrap();
            {
                let mut state = write.open_table(STATE).unwrap();
                state.insert(b"balance".as_slice(), b"999".as_slice()).unwrap();
            }
            write.commit().unwrap();
        }
        let reopened = ChainStore::open(&path).unwrap();
        assert!(reopened.audit_storage_integrity().is_err());
    }

    #[test]
    fn genesis_initialization_commits_block_state_and_indexes_together() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("chain.redb");
        let genesis = block(41, None, 0, 0);

        {
            let store = ChainStore::open(&path).unwrap();
            store
                .initialize_genesis(
                    &genesis,
                    &[
                        change(b"monetary/issued", Some(b"0")),
                        change(b"genesis/initialized", Some(b"yes")),
                    ],
                )
                .unwrap();

            assert_eq!(store.tip().unwrap().unwrap().hash, genesis.hash);
            assert_eq!(store.canonical_hash(0).unwrap(), Some(genesis.hash));
            assert_eq!(store.get_block(genesis.hash).unwrap(), Some(genesis.clone()));
            assert_eq!(store.get_state(b"monetary/issued").unwrap(), Some(b"0".to_vec()));
            assert_eq!(store.get_state(b"genesis/initialized").unwrap(), Some(b"yes".to_vec()));
        }

        // Reopening observes a complete initialized chain, not a half-written
        // genesis record or missing canonical metadata.
        let reopened = ChainStore::open(&path).unwrap();
        assert_eq!(reopened.tip().unwrap().unwrap().hash, genesis.hash);
        assert_eq!(reopened.canonical_hash(0).unwrap(), Some(genesis.hash));
        assert_eq!(
            reopened.state_entries().unwrap(),
            vec![
                (b"genesis/initialized".to_vec(), b"yes".to_vec()),
                (b"monetary/issued".to_vec(), b"0".to_vec()),
            ]
        );
    }

    #[test]
    fn deterministic_unmined_genesis_can_start_with_zero_cumulative_work() {
        let dir = tempdir().unwrap();
        let store = ChainStore::open(dir.path().join("chain.redb")).unwrap();
        let genesis = block(61, None, 0, 0);
        store.initialize_genesis(&genesis, &[]).unwrap();
        assert_eq!(store.tip().unwrap().unwrap().cumulative_work, [0; 32]);
        assert_eq!(store.canonical_hash(0).unwrap(), Some(genesis.hash));
    }

    #[test]
    fn genesis_initialization_rejects_invalid_or_nonempty_databases() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("chain.redb");
        let store = ChainStore::open(&path).unwrap();

        let child_shaped = block(51, Some(Hash32::new([50; 32])), 0, 1);
        assert!(store.initialize_genesis(&child_shaped, &[]).is_err());
        assert!(store.tip().unwrap().is_none());

        let genesis = block(52, None, 0, 1);
        store.initialize_genesis(&genesis, &[change(b"root", Some(b"first"))]).unwrap();

        let replacement = block(53, None, 0, 2);
        assert!(store.initialize_genesis(&replacement, &[change(b"root", Some(b"second"))]).is_err());
        assert_eq!(store.tip().unwrap().unwrap().hash, genesis.hash);
        assert_eq!(store.canonical_hash(0).unwrap(), Some(genesis.hash));
        assert_eq!(store.get_state(b"root").unwrap(), Some(b"first".to_vec()));
    }

    #[test]
    fn state_reconstruction_rejects_a_root_that_differs_from_genesis_metadata() {
        let dir = tempdir().unwrap();
        let store = ChainStore::open(dir.path().join("chain.redb")).unwrap();
        let genesis = block(31, None, 0, 1);
        let child = block(32, Some(genesis.hash), 1, 2);
        store.insert_block(&genesis, &[change(b"root", Some(b"valid"))]).unwrap();
        store.insert_block(&child, &[change(b"child", Some(b"valid"))]).unwrap();

        let txn = store.db.begin_write().unwrap();
        {
            let mut meta = txn.open_table(META).unwrap();
            meta.insert(META_GENESIS, Hash32::new([99; 32]).as_bytes().as_slice()).unwrap();
        }
        txn.commit().unwrap();

        assert!(store.state_entries_at(child.hash).is_err());
    }

    #[test]
    fn persists_blocks_and_state_across_reopen() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("chain.redb");
        let genesis = block(1, None, 0, 1);
        {
            let store = ChainStore::open(&path).unwrap();
            store.insert_block(&genesis, &[change(b"balance", Some(b"10"))]).unwrap();
            assert!(store.activate_tip(genesis.hash).unwrap());
            assert_eq!(store.get_state(b"balance").unwrap(), Some(b"10".to_vec()));
        }
        let reopened = ChainStore::open(&path).unwrap();
        assert_eq!(reopened.tip().unwrap().unwrap().hash, genesis.hash);
        assert_eq!(reopened.get_state(b"balance").unwrap(), Some(b"10".to_vec()));
    }

    #[test]
    fn first_activation_from_a_tip_materializes_its_full_ancestry() {
        let dir = tempdir().unwrap();
        let store = ChainStore::open(dir.path().join("chain.redb")).unwrap();
        let g = block(11, None, 0, 1);
        let a = block(12, Some(g.hash), 1, 2);
        let b = block(13, Some(a.hash), 2, 3);
        store.insert_block(&g, &[change(b"root", Some(b"yes"))]).unwrap();
        store.insert_block(&a, &[change(b"middle", Some(b"yes"))]).unwrap();
        store.insert_block(&b, &[change(b"tip", Some(b"yes"))]).unwrap();

        assert!(store.activate_tip(b.hash).unwrap());
        assert_eq!(store.tip().unwrap().unwrap().hash, b.hash);
        assert_eq!(store.canonical_hash(0).unwrap(), Some(g.hash));
        assert_eq!(store.canonical_hash(1).unwrap(), Some(a.hash));
        assert_eq!(store.canonical_hash(2).unwrap(), Some(b.hash));
        assert_eq!(store.get_state(b"root").unwrap(), Some(b"yes".to_vec()));
        assert_eq!(store.get_state(b"middle").unwrap(), Some(b"yes".to_vec()));
        assert_eq!(store.get_state(b"tip").unwrap(), Some(b"yes".to_vec()));
    }

    #[test]
    fn higher_work_fork_reorg_restores_and_reapplies_state_atomically() {
        let dir = tempdir().unwrap();
        let store = ChainStore::open(dir.path().join("chain.redb")).unwrap();
        let g = block(1, None, 0, 1);
        let a = block(2, Some(g.hash), 1, 2);
        let b = block(3, Some(g.hash), 1, 3);
        let b2 = block(4, Some(b.hash), 2, 4);
        store.insert_block(&g, &[change(b"owner", Some(b"genesis"))]).unwrap();
        store.insert_block(&a, &[change(b"owner", Some(b"branch-a")), change(b"a-only", Some(b"must-be-rolled-back"))]).unwrap();
        store.insert_block(&b, &[change(b"owner", Some(b"branch-b"))]).unwrap();
        store.insert_block(&b2, &[change(b"extra", Some(b"branch-b-tip"))]).unwrap();
        assert!(store.activate_tip(g.hash).unwrap());
        assert!(store.activate_tip(a.hash).unwrap());
        assert_eq!(store.get_state(b"owner").unwrap(), Some(b"branch-a".to_vec()));
        assert!(store.activate_tip(b2.hash).unwrap());
        assert_eq!(store.tip().unwrap().unwrap().hash, b2.hash);
        assert_eq!(store.canonical_hash(1).unwrap(), Some(b.hash));
        assert_eq!(store.get_state(b"owner").unwrap(), Some(b"branch-b".to_vec()));
        assert_eq!(store.get_state(b"a-only").unwrap(), None);
        assert_eq!(store.get_state(b"extra").unwrap(), Some(b"branch-b-tip".to_vec()));
        assert_eq!(store.canonical_hash(2).unwrap(), Some(b2.hash));
    }

    #[test]
    fn failed_reorg_does_not_partially_mutate_state() {
        let dir = tempdir().unwrap();
        let store = ChainStore::open(dir.path().join("chain.redb")).unwrap();
        let g = block(1, None, 0, 1);
        let a = block(2, Some(g.hash), 1, 2);
        let b = block(3, Some(g.hash), 1, 3);
        store.insert_block(&g, &[change(b"k", Some(b"base"))]).unwrap();
        store.insert_block(&a, &[change(b"k", Some(b"active"))]).unwrap();
        store.insert_block(&b, &[change(b"k", Some(b"candidate"))]).unwrap();
        store.activate_tip(g.hash).unwrap();
        store.activate_tip(a.hash).unwrap();
        // A deliberately corrupt delta exercises rollback by the database transaction.
        let tx = store.db.begin_write().unwrap();
        { let mut t = tx.open_table(DELTAS).unwrap(); t.insert(b.hash.as_bytes().as_slice(), b"broken").unwrap(); }
        tx.commit().unwrap();
        assert!(store.activate_tip(b.hash).is_err());
        assert_eq!(store.tip().unwrap().unwrap().hash, a.hash);
        assert_eq!(store.get_state(b"k").unwrap(), Some(b"active".to_vec()));
    }

    #[test]
    fn state_delta_bounds_match_block_fanout_and_aggregate_size() {
        // More than the old 100,000-entry limit is reachable from a valid
        // 4 MiB body containing transactions with many nullifiers/outputs.
        let changes: Vec<StateChange> = (0..100_001usize)
            .map(|index| StateChange {
                key: index.to_be_bytes().to_vec(),
                value: Some(vec![1]),
            })
            .collect();
        let encoded = encode_changes(&changes).unwrap();
        assert_eq!(u32::from_be_bytes(encoded[..4].try_into().unwrap()) as usize, changes.len());
        assert_eq!(decode_changes(&encoded).unwrap(), changes);

        let empty = encode_changes(&[]).unwrap();
        assert_eq!(empty, 0u32.to_be_bytes());
        assert!(decode_changes(&empty).unwrap().is_empty());

        let too_many: Vec<StateChange> = (0..=MAX_CHANGES)
            .map(|index| StateChange {
                key: index.to_be_bytes().to_vec(),
                value: None,
            })
            .collect();
        assert!(encode_changes(&too_many).is_err());

        let large_values: Vec<StateChange> = (0..17u8)
            .map(|index| StateChange {
                key: vec![index],
                value: Some(vec![0; MAX_VALUE_BYTES]),
            })
            .collect();
        assert!(encode_changes(&large_values).is_err());
        assert!(decode_changes(&vec![0; MAX_DELTA_BYTES + 1]).is_err());
    }

    #[test]
    fn rejects_duplicate_state_keys_and_non_increasing_work() {
        let dir = tempdir().unwrap();
        let store = ChainStore::open(dir.path().join("chain.redb")).unwrap();
        let g = block(1, None, 0, 1);
        assert!(store.insert_block(&g, &[change(b"x", Some(b"1")), change(b"x", Some(b"2"))]).is_err());
        store.insert_block(&g, &[]).unwrap();
        let bad = block(2, Some(g.hash), 1, 1);
        assert!(store.insert_block(&bad, &[]).is_err());
    }
}
