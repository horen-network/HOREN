#![forbid(unsafe_code)]

//! Canonical codecs for HOREN P2P application payloads.
//! Parsing is bounded and exact: no trailing bytes or implicit normalization.

use horen_consensus::{BlockHeader, HEADER_ENCODED_LEN};
use horen_primitives::Hash32;
use horen_protocol::ShieldedTransaction;
use horen_validation::BlockBody;
use crate::{
    MAX_HEADERS_PER_MESSAGE, MAX_INVENTORY_ITEMS, MAX_LOCATOR_ITEMS,
    MAX_BLOCK_BODY_BYTES, MAX_REJECT_REASON_BYTES, MAX_TRANSACTION_BYTES,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WireMessageError {
    Truncated,
    TrailingBytes,
    TooManyItems,
    InvalidCount,
    InvalidKind,
    InvalidUtf8,
    InvalidLength,
    InvalidHeader,
    InvalidBody,
    InvalidTransaction,
    InvalidReason,
}

struct Reader<'a> { bytes: &'a [u8], pos: usize }
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], WireMessageError> {
        let end = self.pos.checked_add(n).ok_or(WireMessageError::Truncated)?;
        let value = self.bytes.get(self.pos..end).ok_or(WireMessageError::Truncated)?;
        self.pos = end;
        Ok(value)
    }
    fn u8(&mut self) -> Result<u8, WireMessageError> { Ok(self.take(1)?[0]) }
    fn u16(&mut self) -> Result<u16, WireMessageError> { Ok(u16::from_le_bytes(self.take(2)?.try_into().map_err(|_| WireMessageError::Truncated)?)) }
    fn u32(&mut self) -> Result<u32, WireMessageError> { Ok(u32::from_le_bytes(self.take(4)?.try_into().map_err(|_| WireMessageError::Truncated)?)) }
    fn hash(&mut self) -> Result<Hash32, WireMessageError> { Ok(Hash32::new(self.take(32)?.try_into().map_err(|_| WireMessageError::Truncated)?)) }
    fn finish(self) -> Result<(), WireMessageError> { if self.pos == self.bytes.len() { Ok(()) } else { Err(WireMessageError::TrailingBytes) } }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GetHeadersRequest {
    pub locator: Vec<Hash32>,
    pub stop_hash: Hash32,
}
impl GetHeadersRequest {
    pub fn encode(&self) -> Result<Vec<u8>, WireMessageError> {
        if self.locator.is_empty() || self.locator.len() > MAX_LOCATOR_ITEMS { return Err(WireMessageError::InvalidCount); }
        let mut out = Vec::with_capacity(1 + self.locator.len() * 32 + 32);
        out.push(self.locator.len() as u8);
        for hash in &self.locator { out.extend_from_slice(hash.as_bytes()); }
        out.extend_from_slice(self.stop_hash.as_bytes());
        Ok(out)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, WireMessageError> {
        let mut r = Reader { bytes, pos: 0 };
        let count = r.u8()? as usize;
        if count == 0 || count > MAX_LOCATOR_ITEMS { return Err(WireMessageError::InvalidCount); }
        let mut locator = Vec::with_capacity(count);
        for _ in 0..count { locator.push(r.hash()?); }
        let stop_hash = r.hash()?;
        r.finish()?;
        Ok(Self { locator, stop_hash })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeaderBatch { pub headers: Vec<BlockHeader> }
impl HeaderBatch {
    pub fn encode(&self) -> Result<Vec<u8>, WireMessageError> {
        if self.headers.len() > MAX_HEADERS_PER_MESSAGE { return Err(WireMessageError::TooManyItems); }
        let mut out = Vec::with_capacity(4 + self.headers.len() * HEADER_ENCODED_LEN);
        out.extend_from_slice(&(self.headers.len() as u32).to_le_bytes());
        for header in &self.headers { out.extend_from_slice(&header.encode()); }
        Ok(out)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, WireMessageError> {
        let mut r = Reader { bytes, pos: 0 };
        let count = r.u32()? as usize;
        if count > MAX_HEADERS_PER_MESSAGE { return Err(WireMessageError::TooManyItems); }
        let expected = count.checked_mul(HEADER_ENCODED_LEN).and_then(|n| n.checked_add(4)).ok_or(WireMessageError::InvalidLength)?;
        if bytes.len() != expected { return Err(WireMessageError::InvalidLength); }
        let mut headers = Vec::with_capacity(count);
        for _ in 0..count {
            let raw = r.take(HEADER_ENCODED_LEN)?;
            headers.push(BlockHeader::decode(raw).map_err(|_| WireMessageError::InvalidHeader)?);
        }
        r.finish()?;
        Ok(Self { headers })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum InventoryKind { Block = 1, Transaction = 2 }
impl InventoryKind {
    fn decode(value: u8) -> Result<Self, WireMessageError> {
        match value { 1 => Ok(Self::Block), 2 => Ok(Self::Transaction), _ => Err(WireMessageError::InvalidKind) }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InventoryItem { pub kind: InventoryKind, pub hash: Hash32 }

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InventoryMessage { pub items: Vec<InventoryItem> }
impl InventoryMessage {
    pub fn encode(&self) -> Result<Vec<u8>, WireMessageError> {
        if self.items.len() > MAX_INVENTORY_ITEMS { return Err(WireMessageError::TooManyItems); }
        let mut out = Vec::with_capacity(4 + self.items.len() * 33);
        out.extend_from_slice(&(self.items.len() as u32).to_le_bytes());
        for item in &self.items { out.push(item.kind as u8); out.extend_from_slice(item.hash.as_bytes()); }
        Ok(out)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, WireMessageError> {
        let mut r = Reader { bytes, pos: 0 };
        let count = r.u32()? as usize;
        if count > MAX_INVENTORY_ITEMS { return Err(WireMessageError::TooManyItems); }
        let expected = count.checked_mul(33).and_then(|n| n.checked_add(4)).ok_or(WireMessageError::InvalidLength)?;
        if bytes.len() != expected { return Err(WireMessageError::InvalidLength); }
        let mut items = Vec::with_capacity(count);
        for _ in 0..count { items.push(InventoryItem { kind: InventoryKind::decode(r.u8()?)?, hash: r.hash()? }); }
        r.finish()?;
        Ok(Self { items })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GetBlockRequest { pub block_hash: Hash32 }
impl GetBlockRequest {
    pub fn encode(&self) -> [u8; 32] { *self.block_hash.as_bytes() }
    pub fn decode(bytes: &[u8]) -> Result<Self, WireMessageError> {
        if bytes.len() != 32 { return Err(WireMessageError::InvalidLength); }
        Ok(Self { block_hash: Hash32::new(bytes.try_into().map_err(|_| WireMessageError::Truncated)?) })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BlockMessage { pub header: BlockHeader, pub body: BlockBody }
impl BlockMessage {
    pub fn encode(&self) -> Result<Vec<u8>, WireMessageError> {
        let body = self.body.encode().map_err(|_| WireMessageError::InvalidBody)?;
        if body.len() > MAX_BLOCK_BODY_BYTES { return Err(WireMessageError::InvalidLength); }
        let mut out = Vec::with_capacity(HEADER_ENCODED_LEN + body.len());
        out.extend_from_slice(&self.header.encode());
        out.extend_from_slice(&body);
        Ok(out)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, WireMessageError> {
        if bytes.len() < HEADER_ENCODED_LEN { return Err(WireMessageError::Truncated); }
        if bytes.len() > HEADER_ENCODED_LEN + MAX_BLOCK_BODY_BYTES { return Err(WireMessageError::InvalidLength); }
        let header = BlockHeader::decode(&bytes[..HEADER_ENCODED_LEN]).map_err(|_| WireMessageError::InvalidHeader)?;
        let body = BlockBody::decode(&bytes[HEADER_ENCODED_LEN..]).map_err(|_| WireMessageError::InvalidBody)?;
        Ok(Self { header, body })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TransactionMessage { pub transaction: ShieldedTransaction }
impl TransactionMessage {
    pub fn encode(&self) -> Result<Vec<u8>, WireMessageError> {
        let bytes = self.transaction.encode().map_err(|_| WireMessageError::InvalidTransaction)?;
        if bytes.len() > MAX_TRANSACTION_BYTES { return Err(WireMessageError::InvalidLength); }
        Ok(bytes)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, WireMessageError> {
        if bytes.len() > MAX_TRANSACTION_BYTES { return Err(WireMessageError::InvalidLength); }
        Ok(Self { transaction: ShieldedTransaction::decode(bytes).map_err(|_| WireMessageError::InvalidTransaction)? })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PingMessage { pub nonce: u64 }
impl PingMessage {
    pub fn encode(self) -> [u8; 8] { self.nonce.to_le_bytes() }
    pub fn decode(bytes: &[u8]) -> Result<Self, WireMessageError> {
        if bytes.len() != 8 { return Err(WireMessageError::InvalidLength); }
        Ok(Self { nonce: u64::from_le_bytes(bytes.try_into().map_err(|_| WireMessageError::Truncated)?) })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RejectMessage { pub code: u16, pub reason: String }
impl RejectMessage {
    pub fn encode(&self) -> Result<Vec<u8>, WireMessageError> {
        let reason = self.reason.as_bytes();
        if reason.len() > MAX_REJECT_REASON_BYTES || self.reason.chars().any(char::is_control) { return Err(WireMessageError::InvalidReason); }
        let mut out = Vec::with_capacity(4 + reason.len());
        out.extend_from_slice(&self.code.to_le_bytes());
        out.extend_from_slice(&(reason.len() as u16).to_le_bytes());
        out.extend_from_slice(reason);
        Ok(out)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, WireMessageError> {
        let mut r = Reader { bytes, pos: 0 };
        let code = r.u16()?;
        let len = r.u16()? as usize;
        if len > MAX_REJECT_REASON_BYTES { return Err(WireMessageError::InvalidReason); }
        let reason = std::str::from_utf8(r.take(len)?).map_err(|_| WireMessageError::InvalidUtf8)?.to_owned();
        r.finish()?;
        if reason.chars().any(char::is_control) { return Err(WireMessageError::InvalidReason); }
        Ok(Self { code, reason })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use horen_consensus::PowTarget;
    use horen_primitives::{Amount, BlockHeight, NetworkId};

    fn header(n: u8) -> BlockHeader {
        BlockHeader::new(NetworkId::new([1; 16]), BlockHeight::new(n as u64),
            Hash32::new([n.saturating_sub(1); 32]), 100 + n as u64,
            Hash32::new([2; 32]), Hash32::new([3; 32]), PowTarget::new([0xff; 32]), n as u64)
    }

    #[test]
    fn header_batches_round_trip_and_reject_trailing_or_oversized_data() {
        let batch = HeaderBatch { headers: vec![header(1), header(2)] };
        assert_eq!(HeaderBatch::decode(&batch.encode().unwrap()), Ok(batch));
        let mut trailing = HeaderBatch { headers: vec![] }.encode().unwrap();
        trailing.push(0);
        assert_eq!(HeaderBatch::decode(&trailing), Err(WireMessageError::InvalidLength));
        assert_eq!(HeaderBatch::decode(&u32::MAX.to_le_bytes()), Err(WireMessageError::TooManyItems));
    }

    #[test]
    fn getheaders_and_inventory_have_exact_bounded_encodings() {
        let req = GetHeadersRequest { locator: vec![Hash32::new([4; 32]), Hash32::new([5; 32])], stop_hash: Hash32::new([6; 32]) };
        assert_eq!(GetHeadersRequest::decode(&req.encode().unwrap()), Ok(req));
        let inventory = InventoryMessage { items: vec![
            InventoryItem { kind: InventoryKind::Block, hash: Hash32::new([7; 32]) },
            InventoryItem { kind: InventoryKind::Transaction, hash: Hash32::new([8; 32]) },
        ]};
        assert_eq!(InventoryMessage::decode(&inventory.encode().unwrap()), Ok(inventory));
        assert_eq!(GetHeadersRequest::decode(&[0]), Err(WireMessageError::InvalidCount));
        assert_eq!(InventoryMessage::decode(&[1, 0, 0, 0]), Err(WireMessageError::Truncated));
    }

    #[test]
    fn block_message_round_trips_and_rejects_truncation() {
        let message = BlockMessage { header: header(1), body: BlockBody::new(vec![]).unwrap() };
        let encoded = message.encode().unwrap();
        assert_eq!(BlockMessage::decode(&encoded), Ok(message));
        assert_eq!(BlockMessage::decode(&encoded[..169]), Err(WireMessageError::Truncated));
    }

    #[test]
    fn transaction_payload_round_trips_through_the_canonical_protocol_decoder() {
        let transaction = ShieldedTransaction::new(
            NetworkId::new([5; 16]), BlockHeight::new(99), Amount::from_units(7),
            vec![Hash32::new([6; 32])], vec![Hash32::new([7; 32])], vec![8, 9, 10],
        ).unwrap();
        let message = TransactionMessage { transaction };
        let encoded = message.encode().unwrap();
        assert_eq!(TransactionMessage::decode(&encoded), Ok(message));
        assert_eq!(TransactionMessage::decode(&[0; MAX_TRANSACTION_BYTES + 1]), Err(WireMessageError::InvalidLength));
    }

    #[test]
    fn getblock_ping_and_reject_payloads_are_canonical() {
        let request = GetBlockRequest { block_hash: Hash32::new([9; 32]) };
        assert_eq!(GetBlockRequest::decode(&request.encode()), Ok(request));
        let ping = PingMessage { nonce: 1234 };
        assert_eq!(PingMessage::decode(&ping.encode()), Ok(ping));
        let reject = RejectMessage { code: 2, reason: "invalid block".to_owned() };
        assert_eq!(RejectMessage::decode(&reject.encode().unwrap()), Ok(reject));
        assert_eq!(RejectMessage { code: 1, reason: "bad\ninput".to_owned() }.encode(), Err(WireMessageError::InvalidReason));
    }
}
