#![forbid(unsafe_code)]

//! Experimental transaction/state boundary. No cryptographic proof system is
//! implemented here; production acceptance requires a reviewed verifier.

use std::collections::HashSet;
use horen_primitives::{Amount, BlockHeight, Hash32, NetworkId};

pub const TRANSACTION_VERSION: u16 = 1;
pub const MAX_NULLIFIERS: usize = 64;
pub const MAX_OUTPUT_COMMITMENTS: usize = 64;
pub const MAX_PROOF_BYTES: usize = 65_536;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShieldedTransaction {
    version: u16,
    network_id: NetworkId,
    expiry_height: BlockHeight,
    fee: Amount,
    nullifiers: Vec<Hash32>,
    output_commitments: Vec<Hash32>,
    proof: Vec<u8>,
}

impl ShieldedTransaction {
    pub fn new(network_id: NetworkId, expiry_height: BlockHeight, fee: Amount,
        nullifiers: Vec<Hash32>, output_commitments: Vec<Hash32>, proof: Vec<u8>)
        -> Result<Self, TransactionError> {
        let tx = Self { version: TRANSACTION_VERSION, network_id, expiry_height, fee,
            nullifiers, output_commitments, proof };
        tx.validate_structure()?;
        Ok(tx)
    }

    pub const fn version(&self) -> u16 { self.version }
    pub const fn network_id(&self) -> NetworkId { self.network_id }
    pub const fn expiry_height(&self) -> BlockHeight { self.expiry_height }
    pub const fn fee(&self) -> Amount { self.fee }
    pub fn nullifiers(&self) -> &[Hash32] { &self.nullifiers }
    pub fn output_commitments(&self) -> &[Hash32] { &self.output_commitments }
    pub fn proof(&self) -> &[u8] { &self.proof }

    pub fn validate_structure(&self) -> Result<(), TransactionError> {
        if self.version != TRANSACTION_VERSION { return Err(TransactionError::UnsupportedVersion); }
        if self.nullifiers.is_empty() { return Err(TransactionError::NoInputs); }
        if self.output_commitments.is_empty() { return Err(TransactionError::NoOutputs); }
        if self.nullifiers.len() > MAX_NULLIFIERS { return Err(TransactionError::TooManyNullifiers); }
        if self.output_commitments.len() > MAX_OUTPUT_COMMITMENTS { return Err(TransactionError::TooManyOutputs); }
        if self.proof.is_empty() { return Err(TransactionError::EmptyProof); }
        if self.proof.len() > MAX_PROOF_BYTES { return Err(TransactionError::ProofTooLarge); }
        let mut ns = HashSet::new();
        if self.nullifiers.iter().any(|x| !ns.insert(*x)) { return Err(TransactionError::DuplicateNullifier); }
        let mut os = HashSet::new();
        if self.output_commitments.iter().any(|x| !os.insert(*x)) {
            return Err(TransactionError::DuplicateOutputCommitment);
        }
        Ok(())
    }

    /// Canonical v1 encoding: all integers little-endian; no trailing data.
    pub fn encode(&self) -> Result<Vec<u8>, TransactionError> {
        self.validate_structure()?;
        let mut out = Vec::with_capacity(50 + (self.nullifiers.len() + self.output_commitments.len()) * 32 + self.proof.len());
        out.extend_from_slice(&self.version.to_le_bytes());
        out.extend_from_slice(self.network_id.as_bytes());
        out.extend_from_slice(&self.expiry_height.get().to_le_bytes());
        out.extend_from_slice(&self.fee.units().to_le_bytes());
        out.extend_from_slice(&(self.nullifiers.len() as u16).to_le_bytes());
        out.extend_from_slice(&(self.output_commitments.len() as u16).to_le_bytes());
        out.extend_from_slice(&(self.proof.len() as u32).to_le_bytes());
        for x in &self.nullifiers { out.extend_from_slice(x.as_bytes()); }
        for x in &self.output_commitments { out.extend_from_slice(x.as_bytes()); }
        out.extend_from_slice(&self.proof);
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let mut c = Cursor { bytes, pos: 0 };
        let version = c.u16()?;
        if version != TRANSACTION_VERSION { return Err(DecodeError::UnsupportedVersion); }
        let network_id = NetworkId::new(c.array::<16>()?);
        let expiry_height = BlockHeight::new(c.u64()?);
        let fee = Amount::from_units(c.u128()?);
        let ni = c.u16()? as usize;
        let no = c.u16()? as usize;
        let np = c.u32()? as usize;
        if ni == 0 || ni > MAX_NULLIFIERS { return Err(DecodeError::InvalidNullifierCount); }
        if no == 0 || no > MAX_OUTPUT_COMMITMENTS { return Err(DecodeError::InvalidOutputCount); }
        if np == 0 || np > MAX_PROOF_BYTES { return Err(DecodeError::InvalidProofLength); }
        let mut nullifiers = Vec::with_capacity(ni);
        for _ in 0..ni { nullifiers.push(Hash32::new(c.array::<32>()?)); }
        let mut output_commitments = Vec::with_capacity(no);
        for _ in 0..no { output_commitments.push(Hash32::new(c.array::<32>()?)); }
        let proof = c.take(np)?.to_vec();
        if c.pos != bytes.len() { return Err(DecodeError::TrailingBytes); }
        let tx = Self { version, network_id, expiry_height, fee, nullifiers, output_commitments, proof };
        tx.validate_structure().map_err(DecodeError::InvalidTransaction)?;
        Ok(tx)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TransactionError {
    UnsupportedVersion, NoInputs, NoOutputs, TooManyNullifiers, TooManyOutputs,
    EmptyProof, ProofTooLarge, DuplicateNullifier, DuplicateOutputCommitment,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DecodeError {
    Truncated, UnsupportedVersion, InvalidNullifierCount, InvalidOutputCount,
    InvalidProofLength, TrailingBytes, InvalidTransaction(TransactionError),
}
struct Cursor<'a> { bytes: &'a [u8], pos: usize }
impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], DecodeError> {
        let end = self.pos.checked_add(n).ok_or(DecodeError::Truncated)?;
        let part = self.bytes.get(self.pos..end).ok_or(DecodeError::Truncated)?;
        self.pos = end; Ok(part)
    }
    fn array<const N: usize>(&mut self) -> Result<[u8; N], DecodeError> {
        self.take(N)?.try_into().map_err(|_| DecodeError::Truncated)
    }
    fn u16(&mut self) -> Result<u16, DecodeError> { Ok(u16::from_le_bytes(self.array()?)) }
    fn u32(&mut self) -> Result<u32, DecodeError> { Ok(u32::from_le_bytes(self.array()?)) }
    fn u64(&mut self) -> Result<u64, DecodeError> { Ok(u64::from_le_bytes(self.array()?)) }
    fn u128(&mut self) -> Result<u128, DecodeError> { Ok(u128::from_le_bytes(self.array()?)) }
}

/// Must be implemented by the reviewed HOREN proof verifier. A test-only
/// permissive verifier is not suitable for a node or public testnet.
pub trait ProofVerifier { fn verify(&self, transaction: &ShieldedTransaction) -> bool; }

#[derive(Clone, Debug, Default)]
pub struct ChainState {
    spent_nullifiers: HashSet<Hash32>,
    output_commitments: HashSet<Hash32>,
    accumulated_fees: Amount,
}
impl ChainState {
    pub const fn accumulated_fees(&self) -> Amount { self.accumulated_fees }
    pub fn contains_nullifier(&self, n: &Hash32) -> bool { self.spent_nullifiers.contains(n) }
    pub fn contains_output_commitment(&self, c: &Hash32) -> bool { self.output_commitments.contains(c) }

    /// No state mutation occurs until every check and fee calculation succeeds.
    pub fn apply_transaction<V: ProofVerifier>(&mut self, tx: &ShieldedTransaction,
        network: NetworkId, height: BlockHeight, verifier: &V) -> Result<(), ApplyError> {
        tx.validate_structure().map_err(ApplyError::Malformed)?;
        if tx.network_id != network { return Err(ApplyError::WrongNetwork); }
        if tx.expiry_height < height { return Err(ApplyError::Expired); }
        if tx.nullifiers.iter().any(|n| self.spent_nullifiers.contains(n)) {
            return Err(ApplyError::AlreadySpent);
        }
        if tx.output_commitments.iter().any(|c| self.output_commitments.contains(c)) {
            return Err(ApplyError::DuplicateOutput);
        }
        let fees = self.accumulated_fees.checked_add(tx.fee).ok_or(ApplyError::FeeOverflow)?;
        if !verifier.verify(tx) { return Err(ApplyError::InvalidProof); }
        self.spent_nullifiers.extend(tx.nullifiers.iter().copied());
        self.output_commitments.extend(tx.output_commitments.iter().copied());
        self.accumulated_fees = fees;
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ApplyError {
    Malformed(TransactionError), WrongNetwork, Expired, AlreadySpent,
    DuplicateOutput, FeeOverflow, InvalidProof,
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Accept;
    impl ProofVerifier for Accept { fn verify(&self, _: &ShieldedTransaction) -> bool { true } }
    struct Reject;
    impl ProofVerifier for Reject { fn verify(&self, _: &ShieldedTransaction) -> bool { false } }

    fn tx(net: NetworkId, n: u8, o: u8) -> ShieldedTransaction {
        ShieldedTransaction::new(net, BlockHeight::new(100), Amount::from_units(3),
            vec![Hash32::new([n; 32])], vec![Hash32::new([o; 32])], vec![1,2,3])
            .expect("valid test envelope")
    }

    #[test] fn canonical_round_trip() {
        let t = tx(NetworkId::new([8;16]), 1, 2);
        assert_eq!(ShieldedTransaction::decode(&t.encode().unwrap()), Ok(t));
    }
    #[test] fn reject_trailing_and_truncated() {
        let b = tx(NetworkId::new([8;16]), 1, 2).encode().unwrap();
        let mut extra = b.clone(); extra.push(0);
        assert_eq!(ShieldedTransaction::decode(&extra), Err(DecodeError::TrailingBytes));
        assert_eq!(ShieldedTransaction::decode(&b[..b.len()-1]), Err(DecodeError::Truncated));
    }
    #[test] fn replay_is_rejected_without_partial_mutation() {
        let net = NetworkId::new([8;16]);
        let mut s = ChainState::default();
        s.apply_transaction(&tx(net,1,2), net, BlockHeight::new(10), &Accept).unwrap();
        assert_eq!(s.accumulated_fees(), Amount::from_units(3));
        assert_eq!(s.apply_transaction(&tx(net,1,3), net, BlockHeight::new(10), &Accept), Err(ApplyError::AlreadySpent));
        assert!(!s.contains_output_commitment(&Hash32::new([3;32])));
    }
    #[test] fn wrong_network_expiry_and_invalid_proof_fail_closed() {
        let net = NetworkId::new([8;16]); let other = NetworkId::new([9;16]);
        let mut s = ChainState::default();
        assert_eq!(s.apply_transaction(&tx(net,1,2), other, BlockHeight::new(1), &Accept), Err(ApplyError::WrongNetwork));
        assert_eq!(s.apply_transaction(&tx(net,1,2), net, BlockHeight::new(101), &Accept), Err(ApplyError::Expired));
        assert_eq!(s.apply_transaction(&tx(net,1,2), net, BlockHeight::new(1), &Reject), Err(ApplyError::InvalidProof));
        assert!(s.spent_nullifiers.is_empty());
    }
    #[test] fn fee_overflow_is_atomic() {
        let net = NetworkId::new([8;16]);
        let mut s = ChainState { accumulated_fees: Amount::from_units(u128::MAX), ..Default::default() };
        assert_eq!(s.apply_transaction(&tx(net,1,2), net, BlockHeight::new(1), &Accept), Err(ApplyError::FeeOverflow));
        assert!(s.spent_nullifiers.is_empty());
    }
}
