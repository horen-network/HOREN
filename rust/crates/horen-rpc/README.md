# horen-rpc

HTTP API for a running HOREN node:

- GET /v1/status — network identity, canonical height/tip and mempool usage.
- GET /v1/mempool — current transaction IDs and bounded pool size.
- POST /v1/transactions — submit a canonical transaction envelope as
  {"raw_transaction_hex":"..."}; admission is performed by the node loop,
  including network/expiry/fee checks, branch spent-nullifier checks and the
  real Ironwood proof verifier.

The node's default binding is loopback-only. A non-loopback binding is rejected
unless HOREN_RPC_TOKEN is configured. Send Authorization: Bearer <token>.
Request bodies and transaction hex are size-bounded. This API is not a wallet
and never accepts or returns spending keys or mnemonics.

This crate is original glue code; it uses Axum (MIT) for HTTP transport and the
existing HOREN canonical transaction decoder. It does not import Bitcoin Core
or Zebra code.
