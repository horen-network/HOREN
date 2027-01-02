#![forbid(unsafe_code)]

//! Canonical, bounded HOREN peer-to-peer wire framing.
//!
//! This crate defines bounded message framing, canonical payload codecs,
//! network/genesis handshake, and the authenticated libp2p behaviour used by
//! the HOREN node runtime. Sync requests use a separate bounded request/response
//! substream; received chain data remains untrusted until consensus validation.

use horen_primitives::{Hash32, NetworkId};

mod sync_codec;
pub use sync_codec::HorenSyncCodec;

mod messages;
pub use messages::{BlockMessage, GetBlockRequest, GetHeadersRequest, HeaderBatch, InventoryItem, InventoryKind, InventoryMessage, PingMessage, RejectMessage, TransactionMessage, WireMessageError};

pub const FRAME_HEADER_LEN: usize = 32;
pub const MAX_BLOCK_BODY_BYTES: usize = horen_validation::MAX_BLOCK_BODY_BYTES;
pub const MAX_TRANSACTION_BYTES: usize = horen_protocol::MAX_ENCODED_TRANSACTION_BYTES;
pub const MAX_HEADERS_PER_MESSAGE: usize = 2_000;
pub const MAX_INVENTORY_ITEMS: usize = 50_000;
pub const MAX_LOCATOR_ITEMS: usize = 64;
pub const MAX_REJECT_REASON_BYTES: usize = 256;
pub const MAX_FRAME_PAYLOAD_BYTES: usize = MAX_BLOCK_BODY_BYTES + 170;

const FRAME_DOMAIN: &[u8] = b"HOREN_P2P_FRAME_V1";
const VERSION_PAYLOAD_LEN: usize = 74;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NetworkConfig {
    magic: [u8; 4],
    network_id: NetworkId,
    genesis_hash: Hash32,
    protocol_version: u16,
    max_payload_bytes: usize,
}

impl NetworkConfig {
    pub fn new(
        magic: [u8; 4],
        network_id: NetworkId,
        genesis_hash: Hash32,
        protocol_version: u16,
        max_payload_bytes: usize,
    ) -> Result<Self, ConfigError> {
        if magic == [0; 4] { return Err(ConfigError::ZeroMagic); }
        if network_id.as_bytes().iter().all(|byte| *byte == 0) {
            return Err(ConfigError::ZeroNetworkId);
        }
        if genesis_hash.as_bytes() == &[0; 32] { return Err(ConfigError::ZeroGenesisHash); }
        if protocol_version == 0 { return Err(ConfigError::ZeroProtocolVersion); }
        if max_payload_bytes < VERSION_PAYLOAD_LEN || max_payload_bytes > MAX_FRAME_PAYLOAD_BYTES {
            return Err(ConfigError::InvalidPayloadLimit);
        }
        Ok(Self { magic, network_id, genesis_hash, protocol_version, max_payload_bytes })
    }

    pub const fn magic(&self) -> [u8; 4] { self.magic }
    pub const fn network_id(&self) -> NetworkId { self.network_id }
    pub const fn genesis_hash(&self) -> Hash32 { self.genesis_hash }
    pub const fn protocol_version(&self) -> u16 { self.protocol_version }
    pub const fn max_payload_bytes(&self) -> usize { self.max_payload_bytes }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConfigError {
    ZeroMagic,
    ZeroNetworkId,
    ZeroGenesisHash,
    ZeroProtocolVersion,
    InvalidPayloadLimit,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u16)]
pub enum MessageKind {
    Version = 1,
    Verack = 2,
    Ping = 3,
    Pong = 4,
    GetHeaders = 5,
    Headers = 6,
    GetBlock = 7,
    Block = 8,
    Inventory = 9,
    GetData = 10,
    Transaction = 11,
    Reject = 12,
}

impl MessageKind {
    fn from_u16(value: u16) -> Result<Self, FrameError> {
        match value {
            1 => Ok(Self::Version), 2 => Ok(Self::Verack), 3 => Ok(Self::Ping),
            4 => Ok(Self::Pong), 5 => Ok(Self::GetHeaders), 6 => Ok(Self::Headers),
            7 => Ok(Self::GetBlock), 8 => Ok(Self::Block), 9 => Ok(Self::Inventory),
            10 => Ok(Self::GetData), 11 => Ok(Self::Transaction), 12 => Ok(Self::Reject),
            _ => Err(FrameError::UnknownMessageKind),
        }
    }

    pub const fn max_payload_len(self) -> usize {
        match self {
            Self::Version => VERSION_PAYLOAD_LEN,
            Self::Verack => 0,
            Self::Ping | Self::Pong => 8,
            Self::GetHeaders => 1 + MAX_LOCATOR_ITEMS * 32 + 32,
            Self::Headers => 4 + MAX_HEADERS_PER_MESSAGE * 170,
            Self::GetBlock => 32,
            Self::Block => 170 + MAX_BLOCK_BODY_BYTES,
            Self::Inventory | Self::GetData => 4 + MAX_INVENTORY_ITEMS * 33,
            Self::Transaction => MAX_TRANSACTION_BYTES,
            Self::Reject => 4 + MAX_REJECT_REASON_BYTES,
        }
    }

    fn validate_payload_len(self, len: usize) -> Result<(), FrameError> {
        let valid = match self {
            Self::Version => len == VERSION_PAYLOAD_LEN,
            Self::Verack => len == 0,
            Self::Ping | Self::Pong => len == 8,
            Self::GetBlock => len == 32,
            _ => len <= self.max_payload_len(),
        };
        if valid { Ok(()) } else { Err(FrameError::InvalidPayloadLength) }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Frame {
    kind: MessageKind,
    payload: Vec<u8>,
}

impl Frame {
    pub fn new(kind: MessageKind, payload: Vec<u8>) -> Result<Self, FrameError> {
        kind.validate_payload_len(payload.len())?;
        Ok(Self { kind, payload })
    }

    pub const fn kind(&self) -> MessageKind { self.kind }
    pub fn payload(&self) -> &[u8] { &self.payload }

    /// Encode exactly one canonical frame. The checksum is the first four
    /// bytes of BLAKE3(domain || fixed header fields || payload).
    pub fn encode(&self, config: &NetworkConfig) -> Result<Vec<u8>, FrameError> {
        self.kind.validate_payload_len(self.payload.len())?;
        if self.payload.len() > config.max_payload_bytes { return Err(FrameError::PayloadTooLarge); }
        let payload_len = u32::try_from(self.payload.len()).map_err(|_| FrameError::PayloadTooLarge)?;
        let mut out = Vec::with_capacity(FRAME_HEADER_LEN + self.payload.len());
        out.extend_from_slice(&config.magic);
        out.extend_from_slice(&config.protocol_version.to_le_bytes());
        out.extend_from_slice(config.network_id.as_bytes());
        out.extend_from_slice(&(self.kind as u16).to_le_bytes());
        out.extend_from_slice(&payload_len.to_le_bytes());
        let sum = checksum(&config.magic, config.protocol_version, config.network_id, self.kind, payload_len, &self.payload);
        out.extend_from_slice(&sum);
        out.extend_from_slice(&self.payload);
        Ok(out)
    }

    /// Decode one complete frame. Stream transports must read the fixed
    /// header first, enforce its length, then read exactly that payload.
    pub fn decode(config: &NetworkConfig, bytes: &[u8]) -> Result<Self, FrameError> {
        if bytes.len() < FRAME_HEADER_LEN { return Err(FrameError::Truncated); }
        if bytes[0..4] != config.magic[..] { return Err(FrameError::WrongMagic); }
        let version = u16::from_le_bytes([bytes[4], bytes[5]]);
        if version != config.protocol_version { return Err(FrameError::WrongProtocolVersion); }
        if bytes[6..22] != config.network_id.as_bytes()[..] { return Err(FrameError::WrongNetwork); }
        let kind = MessageKind::from_u16(u16::from_le_bytes([bytes[22], bytes[23]]))?;
        let payload_len = u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]) as usize;
        if payload_len > config.max_payload_bytes { return Err(FrameError::PayloadTooLarge); }
        kind.validate_payload_len(payload_len)?;
        let expected_len = FRAME_HEADER_LEN.checked_add(payload_len).ok_or(FrameError::PayloadTooLarge)?;
        if bytes.len() < expected_len { return Err(FrameError::Truncated); }
        if bytes.len() > expected_len { return Err(FrameError::TrailingBytes); }
        let payload = &bytes[FRAME_HEADER_LEN..];
        let expected = checksum(&config.magic, version, config.network_id, kind, payload_len as u32, payload);
        if bytes[28..32] != expected[..] { return Err(FrameError::ChecksumMismatch); }
        Ok(Self { kind, payload: payload.to_vec() })
    }
}

fn checksum(magic: &[u8; 4], version: u16, network_id: NetworkId, kind: MessageKind, len: u32, payload: &[u8]) -> [u8; 4] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(FRAME_DOMAIN);
    hasher.update(magic);
    hasher.update(&version.to_le_bytes());
    hasher.update(network_id.as_bytes());
    hasher.update(&(kind as u16).to_le_bytes());
    hasher.update(&len.to_le_bytes());
    hasher.update(payload);
    let mut result = [0u8; 4];
    result.copy_from_slice(&hasher.finalize().as_bytes()[..4]);
    result
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VersionMessage {
    pub protocol_version: u16,
    pub network_id: NetworkId,
    pub genesis_hash: Hash32,
    pub nonce: u64,
    pub services: u64,
    pub start_height: u64,
}

impl VersionMessage {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(VERSION_PAYLOAD_LEN);
        out.extend_from_slice(&self.protocol_version.to_le_bytes());
        out.extend_from_slice(self.network_id.as_bytes());
        out.extend_from_slice(self.genesis_hash.as_bytes());
        out.extend_from_slice(&self.nonce.to_le_bytes());
        out.extend_from_slice(&self.services.to_le_bytes());
        out.extend_from_slice(&self.start_height.to_le_bytes());
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, HandshakeError> {
        if bytes.len() != VERSION_PAYLOAD_LEN { return Err(HandshakeError::MalformedVersion); }
        let mut cursor = 0usize;
        let protocol_version = take_u16(bytes, &mut cursor)?;
        let network_id = NetworkId::new(take_array::<16>(bytes, &mut cursor)?);
        let genesis_hash = Hash32::new(take_array::<32>(bytes, &mut cursor)?);
        let nonce = take_u64(bytes, &mut cursor)?;
        let services = take_u64(bytes, &mut cursor)?;
        let start_height = take_u64(bytes, &mut cursor)?;
        Ok(Self { protocol_version, network_id, genesis_hash, nonce, services, start_height })
    }
}

fn take_array<const N: usize>(bytes: &[u8], cursor: &mut usize) -> Result<[u8; N], HandshakeError> {
    let end = cursor.checked_add(N).ok_or(HandshakeError::MalformedVersion)?;
    let value = bytes.get(*cursor..end).ok_or(HandshakeError::MalformedVersion)?
        .try_into().map_err(|_| HandshakeError::MalformedVersion)?;
    *cursor = end;
    Ok(value)
}
fn take_u16(bytes: &[u8], cursor: &mut usize) -> Result<u16, HandshakeError> {
    Ok(u16::from_le_bytes(take_array(bytes, cursor)?))
}
fn take_u64(bytes: &[u8], cursor: &mut usize) -> Result<u64, HandshakeError> {
    Ok(u64::from_le_bytes(take_array(bytes, cursor)?))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HandshakeState { AwaitingVersion, AwaitingVerack, Established }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HandshakeError {
    MalformedVersion, WrongProtocolVersion, WrongNetwork, WrongGenesis,
    ZeroNonce, SelfConnection, UnexpectedVersion, UnexpectedVerack, VerackBeforeSent, DuplicateLocalVerack,
}

pub struct Handshake {
    config: NetworkConfig,
    local_nonce: u64,
    state: HandshakeState,
    remote_version: Option<VersionMessage>,
    local_verack_sent: bool,
}

impl Handshake {
    pub fn new(config: NetworkConfig, local_nonce: u64) -> Result<Self, HandshakeError> {
        if local_nonce == 0 { return Err(HandshakeError::ZeroNonce); }
        Ok(Self { config, local_nonce, state: HandshakeState::AwaitingVersion, remote_version: None, local_verack_sent: false })
    }

    pub const fn state(&self) -> HandshakeState { self.state }
    pub const fn remote_version(&self) -> Option<VersionMessage> { self.remote_version }

    /// The transport must already authenticate the remote peer. Version is
    /// network negotiation, not identity proof.
    pub fn accept_version(&mut self, remote: VersionMessage) -> Result<(), HandshakeError> {
        if self.state != HandshakeState::AwaitingVersion { return Err(HandshakeError::UnexpectedVersion); }
        if remote.protocol_version != self.config.protocol_version { return Err(HandshakeError::WrongProtocolVersion); }
        if remote.network_id != self.config.network_id { return Err(HandshakeError::WrongNetwork); }
        if remote.genesis_hash != self.config.genesis_hash { return Err(HandshakeError::WrongGenesis); }
        if remote.nonce == 0 { return Err(HandshakeError::ZeroNonce); }
        if remote.nonce == self.local_nonce { return Err(HandshakeError::SelfConnection); }
        self.remote_version = Some(remote);
        self.state = HandshakeState::AwaitingVerack;
        Ok(())
    }

    /// Record that the local Verack frame has actually been sent. The caller
    /// must invoke this only after the transport confirms the write.
    pub fn mark_local_verack_sent(&mut self) -> Result<(), HandshakeError> {
        if self.state != HandshakeState::AwaitingVerack { return Err(HandshakeError::UnexpectedVerack); }
        if self.local_verack_sent { return Err(HandshakeError::DuplicateLocalVerack); }
        self.local_verack_sent = true;
        Ok(())
    }

    /// A remote acknowledgement cannot establish a session until our own
    /// acknowledgement has been sent successfully.
    pub fn accept_verack(&mut self) -> Result<(), HandshakeError> {
        if self.state != HandshakeState::AwaitingVerack { return Err(HandshakeError::UnexpectedVerack); }
        if !self.local_verack_sent { return Err(HandshakeError::VerackBeforeSent); }
        self.state = HandshakeState::Established;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FrameError {
    Truncated, WrongMagic, WrongProtocolVersion, WrongNetwork, UnknownMessageKind,
    PayloadTooLarge, InvalidPayloadLength, TrailingBytes, ChecksumMismatch,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> NetworkConfig {
        NetworkConfig::new(*b"HRN1", NetworkId::new([7; 16]), Hash32::new([9; 32]), 1, MAX_FRAME_PAYLOAD_BYTES).unwrap()
    }

    #[test]
    fn network_config_rejects_zero_network_identity() {
        assert_eq!(
            NetworkConfig::new(
                *b"HRN1",
                NetworkId::new([0; 16]),
                Hash32::new([9; 32]),
                1,
                MAX_FRAME_PAYLOAD_BYTES,
            ),
            Err(ConfigError::ZeroNetworkId)
        );
    }

    #[test]
    fn ping_frame_round_trips() {
        let config = config();
        let frame = Frame::new(MessageKind::Ping, 42u64.to_le_bytes().to_vec()).unwrap();
        let encoded = frame.encode(&config).unwrap();
        assert_eq!(encoded.len(), FRAME_HEADER_LEN + 8);
        assert_eq!(Frame::decode(&config, &encoded), Ok(frame));
    }

    #[test]
    fn verack_is_empty_and_canonical() {
        let config = config();
        let frame = Frame::new(MessageKind::Verack, vec![]).unwrap();
        assert_eq!(Frame::decode(&config, &frame.encode(&config).unwrap()), Ok(frame));
    }

    #[test]
    fn wrong_network_magic_version_and_checksum_fail_closed() {
        let config = config();
        let frame = Frame::new(MessageKind::Ping, vec![0; 8]).unwrap();
        let encoded = frame.encode(&config).unwrap();
        let other = NetworkConfig::new(*b"HRN2", NetworkId::new([8; 16]), Hash32::new([10; 32]), 1, MAX_FRAME_PAYLOAD_BYTES).unwrap();
        assert_eq!(Frame::decode(&other, &encoded), Err(FrameError::WrongMagic));
        let mut bad_checksum = encoded.clone();
        bad_checksum[FRAME_HEADER_LEN] ^= 1;
        assert_eq!(Frame::decode(&config, &bad_checksum), Err(FrameError::ChecksumMismatch));
        let mut wrong_version = encoded;
        wrong_version[4] = 2;
        assert_eq!(Frame::decode(&config, &wrong_version), Err(FrameError::WrongProtocolVersion));
    }

    #[test]
    fn oversized_truncated_and_trailing_frames_are_rejected() {
        let config = config();
        let mut oversized = vec![0; FRAME_HEADER_LEN];
        oversized[..4].copy_from_slice(b"HRN1");
        oversized[4..6].copy_from_slice(&1u16.to_le_bytes());
        oversized[6..22].copy_from_slice(&[7; 16]);
        oversized[22..24].copy_from_slice(&(MessageKind::Block as u16).to_le_bytes());
        oversized[24..28].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(Frame::decode(&config, &oversized), Err(FrameError::PayloadTooLarge));
        let frame = Frame::new(MessageKind::Ping, vec![0; 8]).unwrap();
        let mut truncated = frame.encode(&config).unwrap();
        truncated.pop();
        assert_eq!(Frame::decode(&config, &truncated), Err(FrameError::Truncated));
        let mut trailing = frame.encode(&config).unwrap();
        trailing.push(0);
        assert_eq!(Frame::decode(&config, &trailing), Err(FrameError::TrailingBytes));
    }

    #[test]
    fn version_payload_and_handshake_round_trip() {
        let config = config();
        let version = VersionMessage {
            protocol_version: 1, network_id: config.network_id(),
            genesis_hash: config.genesis_hash(), nonce: 100, services: 1, start_height: 0,
        };
        assert_eq!(VersionMessage::decode(&version.encode()), Ok(version));
        let mut handshake = Handshake::new(config, 200).unwrap();
        assert_eq!(handshake.state(), HandshakeState::AwaitingVersion);
        handshake.accept_version(version).unwrap();
        assert_eq!(handshake.state(), HandshakeState::AwaitingVerack);
        assert_eq!(handshake.accept_verack(), Err(HandshakeError::VerackBeforeSent));
        handshake.mark_local_verack_sent().unwrap();
        handshake.accept_verack().unwrap();
        assert_eq!(handshake.state(), HandshakeState::Established);
    }

    #[test]
    fn handshake_rejects_wrong_genesis_and_self_connection() {
        let config = config();
        let mut handshake = Handshake::new(config, 200).unwrap();
        let wrong_genesis = VersionMessage {
            protocol_version: 1, network_id: config.network_id(),
            genesis_hash: Hash32::new([3; 32]), nonce: 300, services: 0, start_height: 0,
        };
        assert_eq!(handshake.accept_version(wrong_genesis), Err(HandshakeError::WrongGenesis));
        let self_peer = VersionMessage { genesis_hash: config.genesis_hash(), nonce: 200, ..wrong_genesis };
        assert_eq!(handshake.accept_version(self_peer), Err(HandshakeError::SelfConnection));
    }

    #[test]
    fn invalid_message_specific_lengths_are_rejected() {
        assert_eq!(Frame::new(MessageKind::Ping, vec![0; 7]), Err(FrameError::InvalidPayloadLength));
        assert_eq!(Frame::new(MessageKind::Verack, vec![0]), Err(FrameError::InvalidPayloadLength));
        assert_eq!(Frame::new(MessageKind::Version, vec![0; 73]), Err(FrameError::InvalidPayloadLength));
    }
}


// ---- Authenticated transport foundation (rust-libp2p) --------------------

use libp2p::{
    gossipsub, identify, kad, noise, ping, request_response, tcp, yamux,
    swarm::{NetworkBehaviour, StreamProtocol, Swarm},
};

/// Combined peer behaviour. Every incoming application frame remains
/// untrusted and must pass HOREN's network, framing and consensus validation.
#[derive(NetworkBehaviour)]
pub struct HorenBehaviour {
    pub gossip: gossipsub::Behaviour,
    pub identify: identify::Behaviour,
    pub ping: ping::Behaviour,
    pub discovery: kad::Behaviour<kad::store::MemoryStore>,
    pub sync: request_response::Behaviour<HorenSyncCodec>,
}

/// Construct a libp2p swarm with authenticated encrypted TCP (Noise/Yamux)
/// and QUIC transport. The caller must run a Tokio executor and continuously
/// poll the returned Swarm; this function does not start a node task.
pub fn build_swarm(
    identity: libp2p::identity::Keypair,
    network_id: NetworkId,
    genesis_hash: Hash32,
) -> Result<Swarm<HorenBehaviour>, Box<dyn std::error::Error + Send + Sync>> {
    let swarm = libp2p::SwarmBuilder::with_existing_identity(identity)
        .with_tokio()
        .with_tcp(
            tcp::Config::default(),
            noise::Config::new,
            yamux::Config::default,
        )?
        .with_quic()
        .with_behaviour(|key| {
            let peer_id = key.public().to_peer_id();
            let gossip_config = gossipsub::ConfigBuilder::default()
                .validation_mode(gossipsub::ValidationMode::Strict)
                .validate_messages()
                .max_transmit_size(MAX_FRAME_PAYLOAD_BYTES + FRAME_HEADER_LEN)
                .build()
                .map_err(|error| std::io::Error::other(error.to_string()))?;
            let mut gossip = gossipsub::Behaviour::new(
                gossipsub::MessageAuthenticity::Signed(key.clone()),
                gossip_config,
            )
            .map_err(|error| std::io::Error::other(error.to_string()))?;
            let network_suffix: String = network_id.as_bytes().iter()
                .map(|byte| format!("{byte:02x}"))
                .collect();
            let block_topic = gossipsub::IdentTopic::new(format!("horen/{network_suffix}/blocks/v1"));
            let transaction_topic = gossipsub::IdentTopic::new(format!("horen/{network_suffix}/transactions/v1"));
            let mut score_params = gossipsub::PeerScoreParams::default();
            // Penalize peer concentration while allowing a small number of
            // independently operated nodes behind the same NAT.
            score_params.ip_colocation_factor_threshold = 4.0;
            gossip.with_peer_score(score_params, gossipsub::PeerScoreThresholds::default())
                .map_err(|error| std::io::Error::other(error.to_string()))?;
            gossip.set_topic_params(block_topic, gossipsub::TopicScoreParams::default())
                .map_err(|error| std::io::Error::other(error))?;
            gossip.set_topic_params(transaction_topic, gossipsub::TopicScoreParams::default())
                .map_err(|error| std::io::Error::other(error))?;
            let identify = identify::Behaviour::new(identify::Config::new(
                format!("/horen/{network_suffix}/1.0.0"),
                key.public(),
            ));
            let ping = ping::Behaviour::default();
            let kad_protocol = StreamProtocol::try_from_owned(
                format!("/horen/{network_suffix}/kad/1.0.0"),
            ).map_err(|error| std::io::Error::other(error.to_string()))?;
            let mut kad_config = kad::Config::new(kad_protocol);
            // Do not admit arbitrary advertised peer IDs into the routing
            // table. Runtime explicitly adds addresses only after an
            // authenticated connection has been established.
            kad_config.set_kbucket_inserts(kad::BucketInserts::Manual);
            kad_config.set_query_timeout(std::time::Duration::from_secs(10));
            let discovery = kad::Behaviour::with_config(
                peer_id,
                kad::store::MemoryStore::new(peer_id),
                kad_config,
            );
            let genesis_suffix: String = genesis_hash.as_bytes().iter()
                .map(|byte| format!("{byte:02x}"))
                .collect();
            let sync_protocol = StreamProtocol::try_from_owned(
                format!("/horen/{network_suffix}/{genesis_suffix}/sync/1.0.0"),
            ).map_err(|error| std::io::Error::other(error.to_string()))?;
            let sync = request_response::Behaviour::with_codec(
                HorenSyncCodec,
                [(sync_protocol, request_response::ProtocolSupport::Full)],
                request_response::Config::default().with_max_concurrent_streams(16),
            );
            Ok(HorenBehaviour { gossip, identify, ping, discovery, sync })
        })?
        .build();
    Ok(swarm)
}

/// Network-scoped topics prevent accidental cross-network gossip. Topic
/// names include the full 128-bit network ID, not a display ticker.
#[derive(Clone)]
pub struct HorenTopics {
    pub blocks: gossipsub::IdentTopic,
    pub transactions: gossipsub::IdentTopic,
}

impl HorenTopics {
    pub fn new(network_id: NetworkId) -> Self {
        let suffix: String = network_id.as_bytes().iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        Self {
            blocks: gossipsub::IdentTopic::new(format!("horen/{suffix}/blocks/v1")),
            transactions: gossipsub::IdentTopic::new(format!("horen/{suffix}/transactions/v1")),
        }
    }

    pub fn subscribe(&self, swarm: &mut Swarm<HorenBehaviour>) -> Result<(), gossipsub::SubscriptionError> {
        swarm.behaviour_mut().gossip.subscribe(&self.blocks)?;
        swarm.behaviour_mut().gossip.subscribe(&self.transactions)?;
        Ok(())
    }
}

/// Publish a fully encoded HOREN frame to the supplied network-scoped topic.
/// Publishing is relay only: recipients must decode and fully validate it.
pub fn publish_frame(
    swarm: &mut Swarm<HorenBehaviour>,
    topic: &gossipsub::IdentTopic,
    frame: &Frame,
    config: &NetworkConfig,
) -> Result<gossipsub::MessageId, PublishFrameError> {
    let bytes = frame.encode(config).map_err(PublishFrameError::Frame)?;
    swarm.behaviour_mut().gossip
        .publish(topic.clone(), bytes)
        .map_err(PublishFrameError::Publish)
}

#[derive(Debug)]
pub enum PublishFrameError {
    Frame(FrameError),
    Publish(gossipsub::PublishError),
}
