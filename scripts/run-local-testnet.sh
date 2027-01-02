#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CONFIG1="${1:-"$ROOT/horen-local-testnet.toml"}"
CONFIG_DIR="$(dirname "$CONFIG1")"
CONFIG_NAME="$(basename "$CONFIG1")"
CONFIG_STEM="${CONFIG_NAME%.*}"
CONFIG2="$CONFIG_DIR/$CONFIG_STEM-node2.toml"
MARKER="$CONFIG_DIR/.$CONFIG_STEM.local-testnet-ready"
LOG1="$CONFIG_DIR/horen-node1.log"
LOG2="$CONFIG_DIR/horen-node2.log"
BIN="$ROOT/rust/target/debug/horend"

cd "$ROOT"
cargo build --manifest-path "$ROOT/rust/Cargo.toml" -p horen-node
if [[ ! -f "$CONFIG1" && ! -f "$CONFIG2" ]]; then
  "$BIN" --create-local-testnet --config "$CONFIG1"
elif [[ ! -f "$CONFIG1" || ! -f "$CONFIG2" ]]; then
  echo "Only one local node config exists; refusing to guess or overwrite. Inspect $CONFIG1 and $CONFIG2."
  exit 1
fi
if [[ ! -f "$MARKER" ]]; then
  echo "Local testnet generation did not finish successfully. Refusing to start partial databases; inspect the config and data directories."
  exit 1
fi

PID1=""
PID2=""
cleanup() {
  if [[ -n "$PID2" ]]; then
    kill -INT "$PID2" 2>/dev/null || true
    wait "$PID2" 2>/dev/null || true
  fi
  if [[ -n "$PID1" ]]; then
    kill -INT "$PID1" 2>/dev/null || true
    wait "$PID1" 2>/dev/null || true
  fi
}
trap cleanup EXIT INT TERM

HOREN_RPC_BIND=127.0.0.1:30337 "$BIN" --config "$CONFIG1" >"$LOG1" 2>&1 &
PID1=$!
listening=0
for _ in $(seq 1 120); do
  if grep -q "listening" "$LOG1"; then
    listening=1
    break
  fi
  if ! kill -0 "$PID1" 2>/dev/null; then
    echo "Node 1 exited before listening. Inspect $LOG1"
    exit 1
  fi
  sleep 1
done
if [[ "$listening" -ne 1 ]]; then
  echo "Node 1 did not begin listening within 120 seconds. Inspect $LOG1"
  exit 1
fi

HOREN_RPC_BIND=127.0.0.1:30338 "$BIN" --config "$CONFIG2" >"$LOG2" 2>&1 &
PID2=$!

synced=0
for _ in $(seq 1 240); do
  synced_count=$(grep -c "validated and stored synchronized HOREN block" "$LOG2" || true)
  if [[ "$synced_count" -ge 2 ]]; then
    synced=1
    break
  fi
  if ! kill -0 "$PID1" 2>/dev/null || ! kill -0 "$PID2" 2>/dev/null; then
    break
  fi
  sleep 1
done

cleanup
trap - EXIT INT TERM

if [[ "$synced" -ne 1 ]]; then
  echo "Node 2 did not confirm block synchronization. Inspect:"
  echo "  $LOG1"
  echo "  $LOG2"
  exit 1
fi

"$BIN" --config "$CONFIG2" --verify-chain
echo "Local two-node HOREN testnet passed full canonical-chain verification."
