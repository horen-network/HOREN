#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "\${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

if ! command -v rustc >/dev/null 2>&1 || ! command -v cargo >/dev/null 2>&1; then
    echo "Rust toolchain unavailable. Install the pinned toolchain from rust-toolchain.toml." >&2
    exit 2
fi

if [[ ! -f Cargo.lock ]]; then
    echo "Cargo.lock is missing. Dependency resolution is not reproducible until a reviewed lockfile is generated and committed." >&2
    exit 2
fi

TOOLCHAIN_VERSION="$(rustc --version)"
case "$TOOLCHAIN_VERSION" in
    "rustc 1.95.0 "*) ;;
    *)
        echo "Expected rustc 1.95.0 from rust-toolchain.toml; got: $TOOLCHAIN_VERSION" >&2
        exit 2
        ;;
esac

export CARGO_INCREMENTAL=0
export SOURCE_DATE_EPOCH="$(git log -1 --format=%ct)"
export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1
export CARGO_PROFILE_RELEASE_LTO=fat
export CARGO_PROFILE_RELEASE_STRIP=symbols

cargo metadata --locked --format-version 1 >/dev/null
cargo fmt --all -- --check
cargo test --workspace --locked
cargo build --workspace --release --locked

python3 - <<'PY'
from pathlib import Path
import hashlib
import os

directory = Path("target/release")
binaries = sorted(
    path for path in directory.iterdir()
    if path.is_file() and os.access(path, os.X_OK)
)
if not binaries:
    raise SystemExit("no release executables found to hash")
for path in binaries:
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    print(f"{digest}  {path.as_posix()}")
PY
