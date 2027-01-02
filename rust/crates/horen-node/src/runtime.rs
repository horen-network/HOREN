#![forbid(unsafe_code)]

use crate::{config::NodeConfig, identity};
use anyhow::{Context, Result, bail};
use futures::StreamExt;
use horen_consensus::{
    validate_header_hash, BlockHeader, ChainWork, GenesisDescriptorV2, FUTURE_TIME_LIMIT_SECONDS,
};
use horen_pow::{randomx_key_block_height, resolve_randomx_key, RandomXEngine};
use horen_validation::{
    build_genesis_v2, derive_header_context_v2, validate_and_store_block_with_derived_context_v2,
    validate_block_with_genesis_v2, BlockBody, IronwoodConsensusVerifier,
};
use horen_protocol::ChainState;
use horen_network::{
    BlockMessage, Frame, GetBlockRequest, GetHeadersRequest, HeaderBatch, HorenTopics,
    HorenBehaviour, MessageKind, NetworkConfig, RejectMessage, TransactionMessage,
    MAX_HEADERS_PER_MESSAGE, MAX_LOCATOR_ITEMS, build_swarm, publish_frame,
};
use horen_primitives::Hash32;
use horen_mempool::{AdmissionContext, Mempool, MempoolConfig};
use horen_rpc::{RpcCommand, RpcMempool, RpcStatus};
use horen_storage::ChainStore;
use libp2p::{
    gossipsub, identify,
    request_response::{self, Message as RequestResponseMessage},
    swarm::{Swarm, SwarmEvent},
    Multiaddr, PeerId,
};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    net::SocketAddr,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tracing::{debug, info, warn};

fn bootstrap_retry_delay(attempt: u32) -> Duration {
    let multiplier = 1u64.checked_shl(attempt.min(6)).unwrap_or(u64::MAX);
    Duration::from_secs(5u64.saturating_mul(multiplier).min(300))
}

fn bootstrap_netgroup(address: &Multiaddr) -> Option<String> {
    let components: Vec<&str> = address.to_string().split('/').collect();
    for pair in components.windows(2) {
        match pair[0] {
            "ip4" => {
                let ip: std::net::Ipv4Addr = pair[1].parse().ok()?;
                let octets = ip.octets();
                return Some(format!("v4:{:03}.{:03}", octets[0], octets[1]));
            }
            "ip6" => {
                let ip: std::net::Ipv6Addr = pair[1].parse().ok()?;
                let octets = ip.octets();
                return Some(format!("v6:{:02x}{:02x}:{:02x}{:02x}", octets[0], octets[1], octets[2], octets[3]));
            }
            "dns" | "dns4" | "dns6" => {
                return Some(format!("dns:{}", pair[1].to_ascii_lowercase()));
            }
            _ => {}
        }
    }
    None
}

pub async fn run(config: NodeConfig) -> Result<()> {
    let network: NetworkConfig = config.validate()?;
    let descriptor_bytes = hex::decode(&config.genesis_descriptor)
        .context("configured Genesis descriptor is not hexadecimal")?;
    let genesis = GenesisDescriptorV2::decode(&descriptor_bytes)
        .map_err(|error| anyhow::anyhow!("configured Genesis descriptor is invalid: {error:?}"))?;
    let shielded_verifier = IronwoodConsensusVerifier::new(&genesis)
        .map_err(|error| anyhow::anyhow!("cannot initialize Ironwood consensus verifier: {error:?}"))?;
    let identity = identity::load_or_create(&config.data_dir)?;
    let peer_id = identity.public().to_peer_id();
    let chain_path = config.data_dir.join("chain.redb");
    let chain_store = ChainStore::open(&chain_path)
        .with_context(|| format!("cannot open chain database {}", chain_path.display()))?;
    let storage_audit = chain_store.audit_storage_integrity()
        .context("chain database integrity audit failed; refusing to start on inconsistent storage")?;
    info!(
        blocks = storage_audit.blocks,
        canonical_blocks = storage_audit.canonical_blocks,
        state_entries = storage_audit.state_entries,
        undo_records = storage_audit.undo_records,
        "chain database integrity audit passed"
    );

    let mut swarm = build_swarm(identity, network.network_id(), network.genesis_hash())
        .context("cannot construct authenticated libp2p swarm")?;
    let topics = HorenTopics::new(network.network_id());
    topics
        .subscribe(&mut swarm)
        .context("cannot subscribe to HOREN network topics")?;

    for raw in &config.listen_on {
        let address: Multiaddr = raw
            .parse()
            .with_context(|| format!("invalid listen address {raw}"))?;
        swarm
            .listen_on(address.clone())
            .with_context(|| format!("cannot listen on {address}"))?;
        info!(%address, "listener requested");
    }

    let mut bootstrap_retry = HashMap::<String, (u32, Instant)>::new();
    let mut connected_bootstrap = HashSet::<String>::new();
    let mut peer_addresses = HashMap::<PeerId, String>::new();
    let mut selected_netgroups = HashSet::new();
    for raw in &config.bootstrap_peers {
        let address: Multiaddr = raw
            .parse()
            .with_context(|| format!("invalid bootstrap address {address}", address = raw))?;
        if let Some(netgroup) = bootstrap_netgroup(&address) {
            if !selected_netgroups.insert(netgroup.clone()) {
                warn!(%netgroup, %raw, "bootstrap peer skipped because its network group is already represented");
                continue;
            }
        }
        let key = address.to_string().split("/p2p/").next().unwrap_or_default().to_owned();
        bootstrap_retry.insert(key, (1, Instant::now()));
        match swarm.dial(address.clone()) {
            Ok(()) => info!(%address, "dialing bootstrap peer"),
            Err(error) => warn!(%address, %error, "bootstrap dial could not be started"),
        }
    }
    if selected_netgroups.len() < 3 {
        warn!(distinct_netgroups = selected_netgroups.len(), "fewer than three distinct bootstrap network groups; Eclipse resistance is reduced");
    }
    let mut reconnect = tokio::time::interval_at(
        tokio::time::Instant::now() + Duration::from_secs(5),
        Duration::from_secs(5),
    );
    reconnect.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    match chain_store.tip()? {
        Some(tip) => {
            if chain_store.canonical_hash(tip.height)? != Some(tip.hash) {
                bail!("stored tip does not match the canonical height index");
            }
            let local_genesis = chain_store.canonical_hash(0)?
                .context("local chain has a tip but no canonical genesis index")?;
            if local_genesis != network.genesis_hash() {
                bail!("local chain database genesis does not match configured genesis_hash");
            }
            let stored_genesis = chain_store.get_block(local_genesis)?
                .context("canonical genesis block is missing from storage")?;
            let configured_header = hex::decode(&config.genesis_header)
                .context("configured genesis_header is invalid hexadecimal")?;
            let configured_body = hex::decode(&config.genesis_body)
                .context("configured genesis_body is invalid hexadecimal")?;
            if stored_genesis.header != configured_header
                || stored_genesis.body != configured_body
                || stored_genesis.cumulative_work != [0; 32]
            {
                bail!("stored Genesis record does not match the configured v2 anchor");
            }
            let genesis_body = BlockBody::decode(&configured_body)
                .map_err(|error| anyhow::anyhow!("configured Genesis body is invalid: {error:?}"))?;
            let founder_coinbase = genesis_body.coinbase()
                .context("configured Genesis body has no founder coinbase")?
                .to_owned();
            let expected_genesis = build_genesis_v2(&genesis, founder_coinbase, &shielded_verifier)
                .map_err(|error| anyhow::anyhow!("configured Genesis proof verification failed: {error:?}"))?;
            let stored_genesis_state = ChainState::from_storage_entries(
                chain_store.state_entries_at(local_genesis)?,
            ).map_err(|error| anyhow::anyhow!("stored Genesis state is invalid: {error:?}"))?;
            if stored_genesis_state != expected_genesis.state {
                bail!("stored Genesis state does not match the proof-verified descriptor and founder output");
            }
            let tip_record = chain_store.get_block(tip.hash)?
                .context("canonical tip block record is missing")?;
            let tip_header = BlockHeader::decode(&tip_record.header)
                .map_err(|error| anyhow::anyhow!("canonical tip header is invalid: {error:?}"))?;
            let tip_state = ChainState::from_storage_entries(chain_store.state_entries_at(tip.hash)?)
                .map_err(|error| anyhow::anyhow!("canonical tip state is invalid: {error:?}"))?;
            if tip_state.state_commitment() != tip_header.state_root() {
                bail!("canonical tip state does not match its committed state root");
            }
            info!(height = tip.height, hash = %hex::encode(tip.hash.as_bytes()), "local canonical chain loaded and state roots verified");
        }
        None => bail!("chain database is empty; a proof-verified Genesis v2 record must be initialized before the node can start"),
    }

    info!(%peer_id, "HOREN node runtime started");
    info!(
        network_id = %hex::encode(network.network_id().as_bytes()),
        genesis_hash = %hex::encode(network.genesis_hash().as_bytes()),
        protocol_version = network.protocol_version(),
        "network identity loaded"
    );

    let mut peers_requested = HashSet::<PeerId>::new();
    let mut pending_headers = HashMap::<PeerId, VecDeque<BlockHeader>>::new();
    let mut inflight_blocks = HashMap::<PeerId, Hash32>::new();
    let mut more_headers = HashSet::<PeerId>::new();
    let mut last_sync_hash = HashMap::<PeerId, Hash32>::new();
    let mut randomx_engines = HashMap::<[u8; 32], RandomXEngine>::new();
    let mut mempool = Mempool::new(MempoolConfig::default())
        .map_err(|error| anyhow::anyhow!("invalid local mempool configuration: {error:?}"))?;
    let (rpc_sender, mut rpc_receiver) = tokio::sync::mpsc::channel(64);
    let rpc_bind: SocketAddr = std::env::var("HOREN_RPC_BIND")
        .unwrap_or_else(|_| "127.0.0.1:30332".to_owned())
        .parse()
        .context("HOREN_RPC_BIND must be a socket address")?;
    let rpc_token = std::env::var("HOREN_RPC_TOKEN").ok();
    let mut rpc_task = tokio::spawn(horen_rpc::serve(rpc_bind, rpc_token, rpc_sender));
    info!(%rpc_bind, "HOREN HTTP RPC listener starting");

    loop {
        tokio::select! {
            event = swarm.select_next_some() => {
                match event {
                    SwarmEvent::NewListenAddr { address, .. } => {
                        info!(%address, "listening");
                    }
                    SwarmEvent::ConnectionEstablished { peer_id, endpoint, .. } => {
                        let remote_multiaddr = endpoint.get_remote_address().clone();
                        let remote_address = remote_multiaddr.to_string().split("/p2p/").next().unwrap_or_default().to_owned();
                        swarm.behaviour_mut().discovery.add_address(&peer_id, remote_multiaddr);
                        connected_bootstrap.insert(remote_address.clone());
                        peer_addresses.insert(peer_id.clone(), remote_multiaddr.to_string());
                        info!(%peer_id, ?endpoint, "peer connection established");
                        if peers_requested.insert(peer_id.clone()) {
                            if let Err(error) = send_headers_request(
                                &mut swarm, &chain_store, &network, &peer_id, None,
                            ) {
                                warn!(%peer_id, %error, "could not request initial headers");
                            }
                        }
                    }
                    SwarmEvent::ConnectionClosed { peer_id, cause, num_established, .. } => {
                        debug!(%peer_id, ?cause, "peer connection closed");
                        if num_established == 0 {
                            if let Some(address) = peer_addresses.remove(&peer_id) {
                                connected_bootstrap.remove(address.split("/p2p/").next().unwrap_or_default());
                                if let Ok(multiaddr) = address.parse() {
                                    swarm.behaviour_mut().discovery.remove_address(&peer_id, &multiaddr);
                                }
                            }
                            peers_requested.remove(&peer_id);
                            pending_headers.remove(&peer_id);
                            inflight_blocks.remove(&peer_id);
                            more_headers.remove(&peer_id);
                            last_sync_hash.remove(&peer_id);
                        }
                    }
                    SwarmEvent::OutgoingConnectionError { peer_id, error, .. } => {
                        warn!(?peer_id, %error, "outgoing connection failed");
                    }
                    SwarmEvent::ListenerError { listener_id, error } => {
                        warn!(%listener_id, %error, "listener error");
                    }
                    SwarmEvent::Behaviour(HorenBehaviourEvent::Identify(
                        identify::Event::Received { peer_id, info, .. }
                    )) => {
                        let address_count = info.listen_addrs.len();
                        for address in info.listen_addrs {
                            swarm.behaviour_mut().discovery.add_address(&peer_id, address);
                        }
                        if address_count > 0 {
                            let _ = swarm.behaviour_mut().discovery.bootstrap();
                        }
                        debug!(%peer_id, address_count, "identify addresses added to Kademlia");
                    }
                    SwarmEvent::Behaviour(HorenBehaviourEvent::Gossip(
                        gossipsub::Event::Message { propagation_source, message_id, message }
                    )) => {
                        let acceptance = if message.topic == topics.transactions.hash() {
                            match Frame::decode(&network, &message.data) {
                                Ok(frame) if frame.kind() == MessageKind::Transaction => {
                                    match TransactionMessage::decode(frame.payload()) {
                                        Ok(incoming) => {
                                            let tip = chain_store.tip()?.context("canonical tip disappeared during transaction admission")?;
                                            let next_height = tip.height.checked_add(1)
                                                .context("canonical height overflow during transaction admission")?;
                                            let tip_state = ChainState::from_storage_entries(
                                                chain_store.state_entries_at(tip.hash)?,
                                            ).map_err(|error| anyhow::anyhow!("canonical state decode failed during mempool admission: {error:?}"))?;
                                            let context = AdmissionContext::from_chain_state(
                                                network.network_id(), next_height, &tip_state,
                                            );
                                            let peer_tag = Hash32::new(*blake3::hash(&propagation_source.to_bytes()).as_bytes());
                                            match mempool.admit(incoming.transaction, peer_tag, context, &shielded_verifier) {
                                                Ok(txid) => {
                                                    debug!(%propagation_source, txid = %hex::encode(txid.as_bytes()), "accepted verified transaction into bounded mempool");
                                                    gossipsub::MessageAcceptance::Accept
                                                }
                                                Err(error) => {
                                                    warn!(%propagation_source, ?error, "rejected transaction during mempool admission");
                                                    gossipsub::MessageAcceptance::Reject
                                                }
                                            }
                                        }
                                        Err(error) => {
                                            warn!(%propagation_source, ?error, "rejected malformed transaction gossip payload");
                                            gossipsub::MessageAcceptance::Reject
                                        }
                                    }
                                }
                                Ok(frame) => {
                                    warn!(%propagation_source, kind = ?frame.kind(), "rejected non-transaction payload on transaction topic");
                                    gossipsub::MessageAcceptance::Reject
                                }
                                Err(error) => {
                                    warn!(%propagation_source, ?error, "rejected malformed or wrong-network transaction gossip frame");
                                    gossipsub::MessageAcceptance::Reject
                                }
                            }
                        } else {
                            warn!(%propagation_source, "rejected gossip on unsupported topic pending block-gossip validation");
                            gossipsub::MessageAcceptance::Reject
                        };
                        let reported = swarm.behaviour_mut().gossip.report_message_validation_result(
                            &message_id, &propagation_source, acceptance,
                        );
                        if !reported {
                            debug!(%propagation_source, "gossip validation result arrived after message cache expiry");
                        }
                    }
                    SwarmEvent::Behaviour(HorenBehaviourEvent::Sync(
                        request_response::Event::Message { peer, message, .. }
                    )) => {
                        match message {
                            RequestResponseMessage::Request { request, channel } => {
                                let response = match serve_sync_request(&chain_store, &network, &request) {
                                    Ok(response) => response,
                                    Err(error) => {
                                        warn!(%peer, %error, "rejected invalid HOREN sync request");
                                        reject_frame(&network, 3, "invalid request")?
                                    }
                                };
                                if let Err(error) = swarm.behaviour_mut().sync.send_response(channel, response) {
                                    warn!(%peer, ?error, "could not send HOREN sync response");
                                }
                            }
                            RequestResponseMessage::Response { response } => {
                                match Frame::decode(&network, &response) {
                                    Ok(frame) if frame.kind() == MessageKind::Headers => {
                                        match HeaderBatch::decode(frame.payload()) {
                                            Ok(batch) => {
                                                if pending_headers.contains_key(&peer) || inflight_blocks.contains_key(&peer) {
                                                    warn!(%peer, "peer sent overlapping header batches; dropping its sync session");
                                                    pending_headers.remove(&peer);
                                                    inflight_blocks.remove(&peer);
                                                    more_headers.remove(&peer);
                                                } else if batch.headers.is_empty() {
                                                    info!(%peer, "peer is synchronized with the local chain");
                                                } else {
                                                    let count = batch.headers.len();
                                                    pending_headers.insert(peer.clone(), batch.headers.into());
                                                    if count == MAX_HEADERS_PER_MESSAGE {
                                                        more_headers.insert(peer.clone());
                                                    }
                                                    if let Err(error) = request_next_block(
                                                        &mut swarm, &chain_store, &network, &genesis,
                                                        &peer, &pending_headers, &mut inflight_blocks,
                                                        &mut randomx_engines,
                                                    ) {
                                                        warn!(%peer, %error, "could not validate/request next sync block");
                                                        pending_headers.remove(&peer);
                                                        inflight_blocks.remove(&peer);
                                                        more_headers.remove(&peer);
                                                    }
                                                }
                                            }
                                            Err(error) => warn!(%peer, ?error, "rejected malformed header batch"),
                                        }
                                    }
                                    Ok(frame) if frame.kind() == MessageKind::Block => {
                                        let expected_hash = inflight_blocks.remove(&peer);
                                        let expected_header = pending_headers
                                            .get(&peer)
                                            .and_then(|headers| headers.front())
                                            .copied();
                                        match (expected_hash, expected_header, BlockMessage::decode(frame.payload())) {
                                            (Some(expected_hash), Some(expected_header), Ok(block)) if block.header == expected_header => {
                                                let now = unix_time_seconds()?;
                                                match accept_remote_block(
                                                    &chain_store, &genesis, &shielded_verifier,
                                                    &block, expected_hash, now, &mut randomx_engines,
                                                ) {
                                                    Ok(outcome) => {
                                                        if outcome.activated {
                                                            let confirmed: Vec<Hash32> = block.body.transactions()
                                                                .iter()
                                                                .filter_map(|transaction| Mempool::transaction_id(transaction).ok())
                                                                .collect();
                                                            let removed = mempool.remove_confirmed(&confirmed);
                                                            let canonical_tip = chain_store.tip()?.context("canonical tip missing after block activation")?;
                                                            let canonical_height = canonical_tip.height.checked_add(1)
                                                                .context("canonical height overflow after block activation")?;
                                                            let canonical_state = ChainState::from_storage_entries(
                                                                chain_store.state_entries_at(canonical_tip.hash)?,
                                                            ).map_err(|error| anyhow::anyhow!("canonical state decode failed after block activation: {error:?}"))?;
                                                            let context = AdmissionContext::from_chain_state(
                                                                network.network_id(), canonical_height, &canonical_state,
                                                            );
                                                            let summary = mempool.revalidate_after_reorg(context, &shielded_verifier);
                                                            info!(removed_confirmed = removed, retained = summary.retained, dropped = summary.dropped,
                                                                "reconciled mempool against newly activated canonical branch");
                                                        }
                                                        pending_headers.get_mut(&peer).expect("pending header queue exists").pop_front();
                                                        last_sync_hash.insert(peer.clone(), outcome.hash);
                                                        info!(
                                                            %peer,
                                                            height = block.header.height().get(),
                                                            hash = %hex::encode(outcome.hash.as_bytes()),
                                                            activated = outcome.activated,
                                                            "validated and stored synchronized HOREN block"
                                                        );
                                                        if pending_headers.get(&peer).is_some_and(|headers| !headers.is_empty()) {
                                                            if let Err(error) = request_next_block(
                                                                &mut swarm, &chain_store, &network, &genesis,
                                                                &peer, &pending_headers, &mut inflight_blocks,
                                                                &mut randomx_engines,
                                                            ) {
                                                                warn!(%peer, %error, "could not request next block in sync batch");
                                                                pending_headers.remove(&peer);
                                                                inflight_blocks.remove(&peer);
                                                                more_headers.remove(&peer);
                                                            }
                                                        } else {
                                                            pending_headers.remove(&peer);
                                                            if more_headers.remove(&peer) {
                                                                let locator = last_sync_hash.get(&peer).copied()
                                                                    .map(|hash| vec![hash, network.genesis_hash()]);
                                                                if let Err(error) = send_headers_request(
                                                                    &mut swarm, &chain_store, &network, &peer, locator,
                                                                ) {
                                                                    warn!(%peer, %error, "could not request next headers page");
                                                                }
                                                            } else {
                                                                info!(%peer, "peer chain synchronization batch completed");
                                                            }
                                                        }
                                                    }
                                                    Err(error) => {
                                                        warn!(%peer, %error, "rejected synchronized block during consensus validation");
                                                        pending_headers.remove(&peer);
                                                        more_headers.remove(&peer);
                                                    }
                                                }
                                            }
                                            (None, _, _) => warn!(%peer, "unsolicited block response rejected"),
                                            (_, None, _) => warn!(%peer, "block response has no pending header"),
                                            (_, _, Err(error)) => {
                                                warn!(%peer, ?error, "rejected malformed block response");
                                                pending_headers.remove(&peer);
                                                more_headers.remove(&peer);
                                            }
                                            _ => {
                                                warn!(%peer, "block response header differs from requested header");
                                                pending_headers.remove(&peer);
                                                more_headers.remove(&peer);
                                            }
                                        }
                                    }
                                    Ok(frame) if frame.kind() == MessageKind::Reject => {
                                        match RejectMessage::decode(frame.payload()) {
                                            Ok(reject) => {
                                                warn!(%peer, code = reject.code, reason = %reject.reason, "peer rejected HOREN sync request");
                                                pending_headers.remove(&peer);
                                                inflight_blocks.remove(&peer);
                                                more_headers.remove(&peer);
                                            }
                                            Err(error) => warn!(%peer, ?error, "received malformed reject response"),
                                        }
                                    }
                                    Ok(frame) => warn!(%peer, kind = ?frame.kind(), "unexpected HOREN sync response kind"),
                                    Err(error) => warn!(%peer, ?error, "rejected malformed or wrong-network sync response"),
                                }
                            }
                        }
                    }
                    SwarmEvent::Behaviour(HorenBehaviourEvent::Sync(
                        request_response::Event::OutboundFailure { peer, error, .. }
                    )) => {
                        warn!(%peer, ?error, "HOREN sync request failed");
                        pending_headers.remove(&peer);
                        inflight_blocks.remove(&peer);
                        more_headers.remove(&peer);
                    }
                    SwarmEvent::Behaviour(HorenBehaviourEvent::Sync(
                        request_response::Event::InboundFailure { peer, error, .. }
                    )) => {
                        warn!(%peer, ?error, "HOREN sync request handling failed");
                    }
                    SwarmEvent::Behaviour(event) => {
                        debug!(?event, "libp2p behaviour event");
                    }
                    _ => {}
                }
            }
            _ = reconnect.tick() => {
                let now = Instant::now();
                for raw in &config.bootstrap_peers {
                    let address: Multiaddr = raw.parse()
                        .with_context(|| format!("invalid bootstrap address {raw}"))?;
                    let key = address.to_string();
                    if connected_bootstrap.contains(&key) {
                        continue;
                    }
                    let (attempt, due) = match bootstrap_retry.get(&key).copied() {
                        Some((attempt, last_attempt)) => {
                            let backoff_seconds = (5u64.saturating_mul(1u64 << attempt.min(6))).min(300);
                            (attempt, now.duration_since(last_attempt) >= Duration::from_secs(backoff_seconds))
                        }
                        None => (0, true),
                    };
                    if !due {
                        continue;
                    }
                    match swarm.dial(address.clone()) {
                        Ok(()) => debug!(%address, attempt, backoff_seconds, "retrying bootstrap peer connection"),
                        Err(error) => warn!(%address, %error, attempt, "bootstrap reconnect attempt failed"),
                    }
                    bootstrap_retry.insert(key, (attempt.saturating_add(1), now));
                }
            }
            Some(command) = rpc_receiver.recv() => {
                match command {
                    RpcCommand::Submit { transaction, reply } => {
                        let relay_transaction = transaction.clone();
                        let result = (|| -> Result<Hash32> {
                            let tip = chain_store.tip()?.context("canonical chain has no tip")?;
                            let next_height = tip.height.checked_add(1)
                                .context("canonical height overflow during RPC submission")?;
                            let state = ChainState::from_storage_entries(chain_store.state_entries_at(tip.hash)?)
                                .map_err(|error| anyhow::anyhow!("canonical state decode failed: {error:?}"))?;
                            let context = AdmissionContext::from_chain_state(network.network_id(), next_height, &state);
                            let local_peer = Hash32::new(*blake3::hash(b"HOREN_LOCAL_RPC_PEER_V1").as_bytes());
                            mempool.admit(transaction, local_peer, context, &shielded_verifier)
                                .map_err(|error| anyhow::anyhow!("transaction admission rejected: {error:?}"))
                        })();
                        match result {
                            Ok(txid) => {
                                let relay_message = TransactionMessage { transaction: relay_transaction };
                                match relay_message.encode() {
                                    Ok(payload) => match Frame::new(MessageKind::Transaction, payload) {
                                        Ok(frame) => {
                                            if let Err(error) = publish_frame(&mut swarm, &topics.transactions, &frame, &network) {
                                                warn!(?error, txid = %hex::encode(txid.as_bytes()), "transaction accepted locally but gossip publication failed");
                                            }
                                        }
                                        Err(error) => warn!(?error, "could not frame accepted RPC transaction for relay"),
                                    },
                                    Err(error) => warn!(?error, "could not encode accepted RPC transaction for relay"),
                                }
                                let _ = reply.send(Ok(hex::encode(txid.as_bytes())));
                            }
                            Err(error) => {
                                let _ = reply.send(Err(format!("{error:#}")));
                            }
                        }
                    }
                    RpcCommand::Status { reply } => {
                        let result = (|| -> Result<RpcStatus> {
                            let tip = chain_store.tip()?.context("canonical chain has no tip")?;
                            Ok(RpcStatus {
                                network_id: hex::encode(network.network_id().as_bytes()),
                                genesis_hash: hex::encode(network.genesis_hash().as_bytes()),
                                height: tip.height,
                                tip_hash: hex::encode(tip.hash.as_bytes()),
                                mempool_transactions: mempool.len(),
                                mempool_bytes: mempool.total_bytes(),
                            })
                        })().map_err(|error| format!("{error:#}"));
                        let _ = reply.send(result);
                    }
                    RpcCommand::Mempool { reply } => {
                        let mut ids: Vec<String> = mempool.transaction_ids().into_iter()
                            .map(|id| hex::encode(id.as_bytes())).collect();
                        ids.sort();
                        let _ = reply.send(Ok(RpcMempool {
                            count: mempool.len(),
                            bytes: mempool.total_bytes(),
                            transaction_ids: ids,
                        }));
                    }
                }
            }
            rpc_result = &mut rpc_task => {
                match rpc_result {
                    Ok(Ok(())) => bail!("HOREN RPC server exited unexpectedly"),
                    Ok(Err(error)) => return Err(error.into()),
                    Err(error) => return Err(error.into()),
                }
            }
            signal = tokio::signal::ctrl_c() => {
                signal.context("failed to listen for Ctrl-C")?;
                info!("shutdown requested; stopping node runtime");
                break;
            }
        }
    }

    rpc_task.abort();
    info!("node runtime stopped");
    Ok(())
}

pub fn verify_chain(config: NodeConfig) -> Result<()> {
    let network = config.validate()?;
    let descriptor_bytes = hex::decode(&config.genesis_descriptor)
        .context("configured Genesis descriptor is not hexadecimal")?;
    let genesis = GenesisDescriptorV2::decode(&descriptor_bytes)
        .map_err(|error| anyhow::anyhow!("configured Genesis descriptor is invalid: {error:?}"))?;
    let verifier = IronwoodConsensusVerifier::new(&genesis)
        .map_err(|error| anyhow::anyhow!("cannot initialize Ironwood verifier: {error:?}"))?;
    let store = ChainStore::open(config.data_dir.join("chain.redb"))?;
    let tip = store.tip()?.context("chain database has no initialized Genesis")?;
    if store.canonical_hash(tip.height)? != Some(tip.hash) {
        bail!("stored tip does not match the canonical height index");
    }
    let stored_genesis_hash = store.canonical_hash(0)?
        .context("canonical chain has no Genesis index")?;
    if stored_genesis_hash != network.genesis_hash() {
        bail!("local chain Genesis does not match configured network Genesis");
    }
    let stored_genesis = store.get_block(stored_genesis_hash)?
        .context("stored Genesis record is missing")?;
    if stored_genesis.header != hex::decode(&config.genesis_header)?
        || stored_genesis.body != hex::decode(&config.genesis_body)?
        || stored_genesis.cumulative_work != [0; 32]
    {
        bail!("stored Genesis record differs from the proof-verified configured Genesis");
    }
    let genesis_body = BlockBody::decode(&stored_genesis.body)
        .map_err(|error| anyhow::anyhow!("stored Genesis body is invalid: {error:?}"))?;
    let founder_coinbase = genesis_body.coinbase()
        .context("stored Genesis body has no founder coinbase")?
        .to_owned();
    let expected_genesis = build_genesis_v2(&genesis, founder_coinbase, &verifier)
        .map_err(|error| anyhow::anyhow!("stored Genesis proof verification failed: {error:?}"))?;
    let stored_genesis_state = ChainState::from_storage_entries(
        store.state_entries_at(stored_genesis_hash)?,
    ).map_err(|error| anyhow::anyhow!("stored Genesis state is invalid: {error:?}"))?;
    if stored_genesis_state != expected_genesis.state {
        bail!("stored Genesis state differs from the proof-verified Genesis state");
    }

    let adjusted_now = unix_time_seconds()?;
    let mut engines = HashMap::<[u8; 32], RandomXEngine>::new();
    for height in 1..=tip.height {
        let hash = store.canonical_hash(height)?
            .with_context(|| format!("canonical block index missing at height {height}"))?;
        let record = store.get_block(hash)?
            .with_context(|| format!("canonical block record missing at height {height}"))?;
        let parent_hash = record.parent
            .with_context(|| format!("non-genesis block at height {height} has no parent"))?;
        if store.canonical_hash(height - 1)? != Some(parent_hash) {
            bail!("canonical parent index mismatch at height {height}");
        }
        let header = BlockHeader::decode(&record.header)
            .map_err(|error| anyhow::anyhow!("invalid stored header at height {height}: {error:?}"))?;
        let parent_record = store.get_block(parent_hash)?
            .with_context(|| format!("canonical parent record missing at height {height}"))?;
        let parent_work = ChainWork::from_be_bytes(parent_record.cumulative_work);
        let block_work = ChainWork::from_block_target(header.target())
            .map_err(|error| anyhow::anyhow!("invalid block target at height {height}: {error:?}"))?;
        let expected_work = parent_work.checked_add(block_work)
            .map_err(|error| anyhow::anyhow!("cumulative work overflow at height {height}: {error:?}"))?;
        if expected_work.to_big_endian() != record.cumulative_work {
            bail!("stored cumulative work mismatch at height {height}");
        }
        let body = BlockBody::decode(&record.body)
            .map_err(|error| anyhow::anyhow!("invalid stored body at height {height}: {error:?}"))?;
        let parent_state = ChainState::from_storage_entries(store.state_entries_at(parent_hash)?)
            .map_err(|error| anyhow::anyhow!("invalid parent state at height {height}: {error:?}"))?;
        let context = derive_header_context_v2(&store, &header, &genesis, adjusted_now)
            .map_err(|error| anyhow::anyhow!("invalid branch context at height {height}: {error:?}"))?;
        let key = randomx_key_for_header(&store, &genesis, &header)?;
        ensure_randomx_engine(&mut engines, key)?;
        let engine = engines.get(&key).context("RandomX VM cache insertion failed")?;
        let validated = validate_block_with_genesis_v2(
            &header, &body, context, FUTURE_TIME_LIMIT_SECONDS, &parent_state,
            &genesis, engine, &verifier, &verifier,
        ).map_err(|error| anyhow::anyhow!("block at height {height} failed consensus validation: {error:?}"))?;
        if validated.hash != hash {
            bail!("stored block ID mismatch at height {height}");
        }
        let stored_state = ChainState::from_storage_entries(store.state_entries_at(hash)?)
            .map_err(|error| anyhow::anyhow!("invalid stored state at height {height}: {error:?}"))?;
        if validated.resulting_state != stored_state {
            bail!("stored state delta mismatch at height {height}");
        }
    }

    info!(
        height = tip.height,
        hash = %hex::encode(tip.hash.as_bytes()),
        "canonical HOREN chain passed full Genesis, RandomX, shielded-proof, issuance and state-root verification"
    );
    Ok(())
}

fn unix_time_seconds() -> Result<u64> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .context("system clock is before Unix epoch")?
        .as_secs())
}

fn send_headers_request(
    swarm: &mut Swarm<HorenBehaviour>,
    store: &ChainStore,
    network: &NetworkConfig,
    peer: &PeerId,
    locator_override: Option<Vec<Hash32>>,
) -> Result<()> {
    let locator = match locator_override {
        Some(locator) if !locator.is_empty() => locator,
        _ => build_locator(store, network.genesis_hash())?,
    };
    let request = GetHeadersRequest {
        locator,
        stop_hash: Hash32::new([0; 32]),
    };
    let payload = request.encode()
        .map_err(|error| anyhow::anyhow!("cannot encode get-headers request: {error:?}"))?;
    let frame = Frame::new(MessageKind::GetHeaders, payload)
        .map_err(|error| anyhow::anyhow!("cannot construct get-headers frame: {error:?}"))?;
    let bytes = frame.encode(network)
        .map_err(|error| anyhow::anyhow!("cannot encode get-headers frame: {error:?}"))?;
    swarm.behaviour_mut().sync.send_request(peer, bytes);
    Ok(())
}

fn request_next_block(
    swarm: &mut Swarm<HorenBehaviour>,
    store: &ChainStore,
    network: &NetworkConfig,
    genesis: &GenesisDescriptorV2,
    peer: &PeerId,
    pending: &HashMap<PeerId, VecDeque<BlockHeader>>,
    inflight: &mut HashMap<PeerId, Hash32>,
    engines: &mut HashMap<[u8; 32], RandomXEngine>,
) -> Result<()> {
    if inflight.contains_key(peer) {
        return Ok(());
    }
    let Some(header) = pending.get(peer).and_then(|headers| headers.front()).copied() else {
        return Ok(());
    };
    let block_hash = validate_sync_header(store, genesis, &header, unix_time_seconds()?, engines)?;
    let payload = GetBlockRequest { block_hash }.encode().to_vec();
    let frame = Frame::new(MessageKind::GetBlock, payload)
        .map_err(|error| anyhow::anyhow!("cannot construct get-block frame: {error:?}"))?;
    let bytes = frame.encode(network)
        .map_err(|error| anyhow::anyhow!("cannot encode get-block frame: {error:?}"))?;
    swarm.behaviour_mut().sync.send_request(peer, bytes);
    inflight.insert(peer.clone(), block_hash);
    Ok(())
}

fn ensure_randomx_engine(
    engines: &mut HashMap<[u8; 32], RandomXEngine>,
    key: [u8; 32],
) -> Result<()> {
    if !engines.contains_key(&key) {
        // RandomX VMs are memory-heavy. Keep only the active branch key to
        // bound memory even when peers advertise many historical epochs.
        engines.clear();
        let engine = RandomXEngine::new(&key)
            .map_err(|error| anyhow::anyhow!("cannot initialize branch RandomX VM: {error:?}"))?;
        engines.insert(key, engine);
    }
    Ok(())
}

fn validate_sync_header(
    store: &ChainStore,
    genesis: &GenesisDescriptorV2,
    header: &BlockHeader,
    adjusted_now: u64,
    engines: &mut HashMap<[u8; 32], RandomXEngine>,
) -> Result<Hash32> {
    let context = derive_header_context_v2(store, header, genesis, adjusted_now)
        .map_err(|error| anyhow::anyhow!("header ancestry/difficulty validation failed: {error:?}"))?;
    let key = randomx_key_for_header(store, genesis, header)?;
    ensure_randomx_engine(engines, key)?;
    let engine = engines.get(&key).context("RandomX VM cache insertion failed")?;
    validate_header_hash(header, context, FUTURE_TIME_LIMIT_SECONDS, engine)
        .map_err(|error| anyhow::anyhow!("remote header failed RandomX/context validation: {error:?}"))
}

fn randomx_key_for_header(
    store: &ChainStore,
    genesis: &GenesisDescriptorV2,
    header: &BlockHeader,
) -> Result<[u8; 32]> {
    let key_block_hash = match randomx_key_block_height(header.height().get()) {
        None => None,
        Some(key_height) => {
            let mut cursor = store.get_block(header.previous_block())?
                .context("candidate parent missing while resolving RandomX key")?;
            while cursor.height > key_height {
                let parent_hash = cursor.parent
                    .context("candidate branch ended before its RandomX key ancestor")?;
                cursor = store.get_block(parent_hash)?
                    .context("RandomX key ancestor missing from candidate branch")?;
            }
            if cursor.height != key_height {
                bail!("RandomX key ancestor height does not match the candidate branch schedule");
            }
            Some(cursor.hash)
        }
    };
    resolve_randomx_key(
        header.height().get(),
        genesis.randomx_bootstrap_key(),
        |_| key_block_hash,
    )
    .map_err(|error| anyhow::anyhow!("candidate-branch RandomX key resolution failed: {error:?}"))
}

fn accept_remote_block(
    store: &ChainStore,
    genesis: &GenesisDescriptorV2,
    verifier: &IronwoodConsensusVerifier,
    block: &BlockMessage,
    expected_hash: Hash32,
    adjusted_now: u64,
    engines: &mut HashMap<[u8; 32], RandomXEngine>,
) -> Result<horen_validation::ChainApplyOutcome> {
    let key = randomx_key_for_header(store, genesis, &block.header)?;
    ensure_randomx_engine(engines, key)?;
    let engine = engines.get(&key).context("RandomX VM cache insertion failed")?;
    let outcome = validate_and_store_block_with_derived_context_v2(
        store,
        &block.header,
        &block.body,
        adjusted_now,
        genesis,
        engine,
        verifier,
        verifier,
    )
    .map_err(|error| anyhow::anyhow!("full block consensus validation failed: {error:?}"))?;
    if outcome.hash != expected_hash {
        bail!("validated block ID differs from the requested header ID");
    }
    Ok(outcome)
}

fn build_locator(store: &ChainStore, genesis_hash: Hash32) -> Result<Vec<Hash32>> {
    let Some(tip) = store.tip()? else {
        return Ok(vec![genesis_hash]);
    };

    let mut locator = Vec::with_capacity(MAX_LOCATOR_ITEMS);
    let mut height = tip.height;
    let mut step = 1u64;

    loop {
        if let Some(hash) = store.canonical_hash(height)? {
            if locator.last().copied() != Some(hash) {
                locator.push(hash);
            }
        }
        if height == 0 || locator.len() >= MAX_LOCATOR_ITEMS - 1 {
            break;
        }
        let decrement = if locator.len() > 10 {
            step = step.saturating_mul(2);
            step
        } else {
            1
        };
        height = height.saturating_sub(decrement);
    }

    if locator.last().copied() != Some(genesis_hash) {
        locator.push(genesis_hash);
    }
    Ok(locator)
}

fn serve_sync_request(
    store: &ChainStore,
    network: &NetworkConfig,
    bytes: &[u8],
) -> Result<Vec<u8>> {
    let frame = Frame::decode(network, bytes).map_err(|error| anyhow::anyhow!("invalid HOREN frame: {error:?}"))?;
    let response = match frame.kind() {
        MessageKind::GetHeaders => {
            let request = GetHeadersRequest::decode(frame.payload())
                .map_err(|error| anyhow::anyhow!("invalid get-headers request: {error:?}"))?;
            let headers = canonical_headers_after(store, &request)?;
            Frame::new(
                MessageKind::Headers,
                HeaderBatch { headers }.encode().map_err(|error| anyhow::anyhow!("cannot encode header batch: {error:?}"))?,
            )
            .map_err(|error| anyhow::anyhow!("cannot construct headers frame: {error:?}"))?
        }
        MessageKind::GetBlock => {
            let request = GetBlockRequest::decode(frame.payload())
                .map_err(|error| anyhow::anyhow!("invalid get-block request: {error:?}"))?;
            let Some(record) = store.get_block(request.block_hash)? else {
                return reject_frame(network, 1, "block not found");
            };
            if store.canonical_hash(record.height)? != Some(request.block_hash) {
                return reject_frame(network, 1, "block is not canonical");
            }
            let mut payload = record.header;
            payload.extend_from_slice(&record.body);
            BlockMessage::decode(&payload)
                .map_err(|error| anyhow::anyhow!("stored canonical block is malformed: {error:?}"))?;
            Frame::new(MessageKind::Block, payload)
                .map_err(|error| anyhow::anyhow!("cannot construct block frame: {error:?}"))?
        }
        _ => return reject_frame(network, 2, "unsupported sync request"),
    };
    response.encode(network).map_err(|error| anyhow::anyhow!("cannot encode HOREN sync response: {error:?}"))
}

fn canonical_headers_after(
    store: &ChainStore,
    request: &GetHeadersRequest,
) -> Result<Vec<BlockHeader>> {
    let mut start_height = None;
    for hash in &request.locator {
        if let Some(record) = store.get_block(*hash)? {
            if store.canonical_hash(record.height)? == Some(*hash) {
                start_height = Some(record.height);
                break;
            }
        }
    }

    let mut headers = Vec::new();
    let Some(mut height) = start_height.and_then(|height| height.checked_add(1)) else {
        return Ok(headers);
    };

    while headers.len() < MAX_HEADERS_PER_MESSAGE {
        let Some(hash) = store.canonical_hash(height)? else {
            break;
        };
        let Some(record) = store.get_block(hash)? else {
            bail!("canonical height index references a missing block");
        };
        let header = BlockHeader::decode(&record.header)
            .map_err(|error| anyhow::anyhow!("stored canonical header is malformed: {error:?}"))?;
        headers.push(header);

        if request.stop_hash != Hash32::new([0; 32]) && hash == request.stop_hash {
            break;
        }
        let Some(next_height) = height.checked_add(1) else {
            break;
        };
        height = next_height;
    }

    Ok(headers)
}

fn reject_frame(network: &NetworkConfig, code: u16, reason: &str) -> Result<Vec<u8>> {
    let payload = RejectMessage {
        code,
        reason: reason.to_owned(),
    }
    .encode()
    .map_err(|error| anyhow::anyhow!("cannot encode sync rejection: {error:?}"))?;
    Frame::new(MessageKind::Reject, payload)
        .map_err(|error| anyhow::anyhow!("cannot construct sync rejection frame: {error:?}"))?
        .encode(network)
        .map_err(|error| anyhow::anyhow!("cannot encode sync rejection frame: {error:?}"))
}

use horen_network::HorenBehaviourEvent;


#[cfg(test)]
mod tests {
    use super::*;
    use horen_network::MAX_FRAME_PAYLOAD_BYTES;
    use horen_primitives::NetworkId;

    fn network() -> NetworkConfig {
        NetworkConfig::new(
            *b"HRN1",
            NetworkId::new([7; 16]),
            Hash32::new([9; 32]),
            1,
            MAX_FRAME_PAYLOAD_BYTES,
        )
        .unwrap()
    }

    #[test]
    fn empty_chain_locator_starts_at_configured_genesis() {
        let directory = tempfile::tempdir().unwrap();
        let store = ChainStore::open(directory.path().join("chain.redb")).unwrap();
        let genesis = Hash32::new([9; 32]);

        assert_eq!(build_locator(&store, genesis).unwrap(), vec![genesis]);
    }

    #[test]
    fn empty_chain_answers_header_request_without_inventing_headers() {
        let directory = tempfile::tempdir().unwrap();
        let store = ChainStore::open(directory.path().join("chain.redb")).unwrap();
        let network = network();
        let request = GetHeadersRequest {
            locator: vec![network.genesis_hash()],
            stop_hash: Hash32::new([0; 32]),
        };
        let request_frame = Frame::new(
            MessageKind::GetHeaders,
            request.encode().unwrap(),
        )
        .unwrap()
        .encode(&network)
        .unwrap();

        let response = serve_sync_request(&store, &network, &request_frame).unwrap();
        let response_frame = Frame::decode(&network, &response).unwrap();
        assert_eq!(response_frame.kind(), MessageKind::Headers);
        assert!(HeaderBatch::decode(response_frame.payload()).unwrap().headers.is_empty());
    }

    #[test]
    fn unknown_block_request_returns_explicit_rejection() {
        let directory = tempfile::tempdir().unwrap();
        let store = ChainStore::open(directory.path().join("chain.redb")).unwrap();
        let network = network();
        let request = GetBlockRequest {
            block_hash: Hash32::new([0x44; 32]),
        };
        let request_frame = Frame::new(
            MessageKind::GetBlock,
            request.encode().to_vec(),
        )
        .unwrap()
        .encode(&network)
        .unwrap();

        let response = serve_sync_request(&store, &network, &request_frame).unwrap();
        let response_frame = Frame::decode(&network, &response).unwrap();
        assert_eq!(response_frame.kind(), MessageKind::Reject);
        let rejection = RejectMessage::decode(response_frame.payload()).unwrap();
        assert_eq!(rejection.code, 1);
    }
}

#[cfg(test)]
mod bootstrap_diversity_tests {
    use super::*;

    #[test]
    fn bootstrap_retry_uses_capped_exponential_backoff() {
        assert_eq!(bootstrap_retry_delay(0), Duration::from_secs(5));
        assert_eq!(bootstrap_retry_delay(1), Duration::from_secs(10));
        assert_eq!(bootstrap_retry_delay(2), Duration::from_secs(20));
        assert_eq!(bootstrap_retry_delay(5), Duration::from_secs(160));
        assert_eq!(bootstrap_retry_delay(6), Duration::from_secs(300));
        assert_eq!(bootstrap_retry_delay(100), Duration::from_secs(300));
    }

    #[test]
    fn ipv4_bootstrap_peers_are_grouped_by_sixteen_bit_prefix() {
        let a: Multiaddr = "/ip4/192.0.2.10/tcp/30333".parse().unwrap();
        let b: Multiaddr = "/ip4/192.0.2.99/tcp/30333".parse().unwrap();
        let c: Multiaddr = "/ip4/192.0.3.10/tcp/30333".parse().unwrap();
        assert_eq!(bootstrap_netgroup(&a), bootstrap_netgroup(&b));
        assert_ne!(bootstrap_netgroup(&a), bootstrap_netgroup(&c));
    }

    #[test]
    fn ipv6_bootstrap_peers_are_grouped_by_thirty_two_bit_prefix() {
        let a: Multiaddr = "/ip6/2001:db8:1::1/tcp/30333".parse().unwrap();
        let b: Multiaddr = "/ip6/2001:db8:1::2/tcp/30333".parse().unwrap();
        let c: Multiaddr = "/ip6/2001:db9:1::1/tcp/30333".parse().unwrap();
        assert_eq!(bootstrap_netgroup(&a), bootstrap_netgroup(&b));
        assert_ne!(bootstrap_netgroup(&a), bootstrap_netgroup(&c));
    }
}

