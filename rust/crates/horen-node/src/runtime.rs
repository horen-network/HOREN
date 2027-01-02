#![forbid(unsafe_code)]

use crate::{config::NodeConfig, identity};
use anyhow::{Context, Result};
use futures::StreamExt;
use horen_network::{Frame, HorenTopics, NetworkConfig, build_swarm};
use libp2p::{gossipsub, identify, swarm::SwarmEvent, Multiaddr};
use tracing::{debug, info, warn};

pub async fn run(config: NodeConfig) -> Result<()> {
    let network: NetworkConfig = config.validate()?;
    let identity = identity::load_or_create(&config.data_dir)?;
    let peer_id = identity.public().to_peer_id();

    let mut swarm = build_swarm(identity, network.network_id())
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

    for raw in &config.bootstrap_peers {
        let address: Multiaddr = raw
            .parse()
            .with_context(|| format!("invalid bootstrap address {raw}"))?;
        match swarm.dial(address.clone()) {
            Ok(()) => info!(%address, "dialing bootstrap peer"),
            Err(error) => warn!(%address, %error, "bootstrap dial could not be started"),
        }
    }

    info!(%peer_id, "HOREN node runtime started");
    info!(
        network_id = %hex::encode(network.network_id().as_bytes()),
        genesis_hash = %hex::encode(network.genesis_hash().as_bytes()),
        protocol_version = network.protocol_version(),
        "network identity loaded"
    );

    loop {
        tokio::select! {
            event = swarm.select_next_some() => {
                match event {
                    SwarmEvent::NewListenAddr { address, .. } => {
                        info!(%address, "listening");
                    }
                    SwarmEvent::ConnectionEstablished { peer_id, endpoint, .. } => {
                        info!(%peer_id, ?endpoint, "peer connection established");
                    }
                    SwarmEvent::ConnectionClosed { peer_id, cause, .. } => {
                        debug!(%peer_id, ?cause, "peer connection closed");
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
                        gossipsub::Event::Message { message, .. }
                    )) => {
                        match Frame::decode(&network, &message.data) {
                            Ok(frame) => debug!(
                                kind = ?frame.kind(),
                                "received bounded HOREN gossip frame; consensus processing is not enabled in this runtime stage"
                            ),
                            Err(error) => warn!(?error, "rejected malformed or wrong-network gossip frame"),
                        }
                    }
                    SwarmEvent::Behaviour(event) => {
                        debug!(?event, "libp2p behaviour event");
                    }
                    _ => {}
                }
            }
            signal = tokio::signal::ctrl_c() => {
                signal.context("failed to listen for Ctrl-C")?;
                info!("shutdown requested; stopping node runtime");
                break;
            }
        }
    }

    info!("node runtime stopped");
    Ok(())
}

use horen_network::HorenBehaviourEvent;
