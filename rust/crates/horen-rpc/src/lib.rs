#![forbid(unsafe_code)]

//! Small, authenticated HTTP control plane for a HOREN node.
//! Consensus verification and mempool mutation are executed by the node
//! event loop; HTTP handlers only decode bounded requests and enqueue commands.

use axum::{
    extract::{DefaultBodyLimit, State},
    http::{header::AUTHORIZATION, HeaderMap, StatusCode},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use horen_protocol::ShieldedTransaction;
use serde::{Deserialize, Serialize};
use std::{net::SocketAddr, sync::Arc};
use tokio::sync::{mpsc, oneshot};

const MAX_RPC_BODY_BYTES: usize = 2 * 1024 * 1024;
const MAX_RPC_TX_HEX_BYTES: usize = 2_008_292;

#[derive(Clone, Debug, Serialize)]
pub struct RpcStatus {
    pub network_id: String,
    pub genesis_hash: String,
    pub height: u64,
    pub tip_hash: String,
    pub mempool_transactions: usize,
    pub mempool_bytes: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct RpcMempool {
    pub count: usize,
    pub bytes: usize,
    pub transaction_ids: Vec<String>,
}

pub enum RpcCommand {
    Submit {
        transaction: ShieldedTransaction,
        reply: oneshot::Sender<Result<String, String>>,
    },
    Status {
        reply: oneshot::Sender<Result<RpcStatus, String>>,
    },
    Mempool {
        reply: oneshot::Sender<Result<RpcMempool, String>>,
    },
}

#[derive(Clone)]
struct AppState {
    commands: mpsc::Sender<RpcCommand>,
    bearer_token: Option<Arc<str>>,
}

#[derive(Deserialize)]
struct SubmitRequest {
    raw_transaction_hex: String,
}

#[derive(Serialize)]
struct ErrorResponse {
    error: String,
}

fn authorized(headers: &HeaderMap, expected: Option<&str>) -> bool {
    let Some(expected) = expected else { return true; };
    let Some(value) = headers.get(AUTHORIZATION) else { return false; };
    let Ok(value) = value.to_str() else { return false; };
    let Some(supplied) = value.strip_prefix("Bearer ") else { return false; };
    if supplied.len() != expected.len() { return false; }
    let mut difference = 0u8;
    for (left, right) in supplied.bytes().zip(expected.bytes()) {
        difference |= left ^ right;
    }
    difference == 0
}

fn unauthorized() -> impl IntoResponse {
    (StatusCode::UNAUTHORIZED, Json(ErrorResponse { error: "unauthorized".to_owned() }))
}

async fn status(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if !authorized(&headers, state.bearer_token.as_deref()) { return unauthorized().into_response(); }
    let (reply, response) = oneshot::channel();
    if state.commands.send(RpcCommand::Status { reply }).await.is_err() {
        return (StatusCode::SERVICE_UNAVAILABLE, Json(ErrorResponse { error: "node event loop unavailable".to_owned() })).into_response();
    }
    match response.await {
        Ok(Ok(status)) => (StatusCode::OK, Json(status)).into_response(),
        Ok(Err(error)) => (StatusCode::SERVICE_UNAVAILABLE, Json(ErrorResponse { error })).into_response(),
        Err(_) => (StatusCode::SERVICE_UNAVAILABLE, Json(ErrorResponse { error: "node status request cancelled".to_owned() })).into_response(),
    }
}

async fn mempool(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if !authorized(&headers, state.bearer_token.as_deref()) { return unauthorized().into_response(); }
    let (reply, response) = oneshot::channel();
    if state.commands.send(RpcCommand::Mempool { reply }).await.is_err() {
        return (StatusCode::SERVICE_UNAVAILABLE, Json(ErrorResponse { error: "node event loop unavailable".to_owned() })).into_response();
    }
    match response.await {
        Ok(Ok(snapshot)) => (StatusCode::OK, Json(snapshot)).into_response(),
        Ok(Err(error)) => (StatusCode::SERVICE_UNAVAILABLE, Json(ErrorResponse { error })).into_response(),
        Err(_) => (StatusCode::SERVICE_UNAVAILABLE, Json(ErrorResponse { error: "mempool request cancelled".to_owned() })).into_response(),
    }
}

async fn submit(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<SubmitRequest>,
) -> impl IntoResponse {
    if !authorized(&headers, state.bearer_token.as_deref()) { return unauthorized().into_response(); }
    if request.raw_transaction_hex.len() > MAX_RPC_TX_HEX_BYTES
        || request.raw_transaction_hex.len() % 2 != 0
    {
        return (StatusCode::PAYLOAD_TOO_LARGE, Json(ErrorResponse { error: "transaction hex exceeds the RPC limit or has odd length".to_owned() })).into_response();
    }
    let bytes = match hex::decode(&request.raw_transaction_hex) {
        Ok(bytes) => bytes,
        Err(_) => return (StatusCode::BAD_REQUEST, Json(ErrorResponse { error: "transaction is not valid hexadecimal".to_owned() })).into_response(),
    };
    let transaction = match ShieldedTransaction::decode(&bytes) {
        Ok(transaction) => transaction,
        Err(error) => return (StatusCode::BAD_REQUEST, Json(ErrorResponse { error: format!("invalid canonical transaction: {error:?}") })).into_response(),
    };
    let (reply, response) = oneshot::channel();
    if state.commands.send(RpcCommand::Submit { transaction, reply }).await.is_err() {
        return (StatusCode::SERVICE_UNAVAILABLE, Json(ErrorResponse { error: "node event loop unavailable".to_owned() })).into_response();
    }
    match response.await {
        Ok(Ok(txid)) => (StatusCode::ACCEPTED, Json(serde_json::json!({ "txid": txid, "status": "accepted" }))).into_response(),
        Ok(Err(error)) => (StatusCode::UNPROCESSABLE_ENTITY, Json(ErrorResponse { error })).into_response(),
        Err(_) => (StatusCode::SERVICE_UNAVAILABLE, Json(ErrorResponse { error: "transaction admission cancelled".to_owned() })).into_response(),
    }
}

/// Run the node-local HTTP API. Non-loopback binding requires a non-empty
/// bearer token. The default node integration binds only to 127.0.0.1.
pub async fn serve(
    bind: SocketAddr,
    bearer_token: Option<String>,
    commands: mpsc::Sender<RpcCommand>,
) -> anyhow::Result<()> {
    if !bind.ip().is_loopback() && bearer_token.as_deref().is_none_or(str::is_empty) {
        anyhow::bail!("non-loopback HOREN RPC binding requires HOREN_RPC_TOKEN");
    }
    let state = AppState { commands, bearer_token: bearer_token.map(Arc::<str>::from) };
    let app = Router::new()
        .route("/v1/status", get(status))
        .route("/v1/mempool", get(mempool))
        .route("/v1/transactions", post(submit))
        .layer(DefaultBodyLimit::max(MAX_RPC_BODY_BYTES))
        .with_state(state);
    let listener = tokio::net::TcpListener::bind(bind).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
