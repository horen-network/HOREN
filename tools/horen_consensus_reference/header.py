"""Independent Python reference for the experimental HOREN header v1 codec.

This is a test oracle, not production consensus code and not a proof-of-work
implementation. The caller supplies a digest produced by a separately
specified and reviewed PoW implementation.
"""
from dataclasses import dataclass

HEADER_VERSION = 1
HEADER_ENCODED_LEN = 170
U64_MAX = (1 << 64) - 1


class HeaderDecodeError(ValueError):
    """The byte string is not exactly one supported canonical header."""


class HeaderValidationError(ValueError):
    """A header violates one contextual validation rule."""

    def __init__(self, code: str):
        super().__init__(code)
        self.code = code


def _check_u64(value: int, name: str) -> None:
    if not isinstance(value, int) or isinstance(value, bool) or not 0 <= value <= U64_MAX:
        raise ValueError(f"{name} must be an unsigned 64-bit integer")


def _check_bytes(value: bytes, length: int, name: str) -> None:
    if not isinstance(value, bytes) or len(value) != length:
        raise ValueError(f"{name} must be exactly {length} bytes")


@dataclass(frozen=True)
class BlockHeader:
    network_id: bytes
    height: int
    previous_block: bytes
    timestamp: int
    transaction_root: bytes
    state_root: bytes
    target: bytes
    nonce: int
    version: int = HEADER_VERSION

    def __post_init__(self) -> None:
        if not isinstance(self.version, int) or isinstance(self.version, bool) or self.version != HEADER_VERSION:
            raise ValueError("unsupported header version")
        _check_bytes(self.network_id, 16, "network_id")
        _check_u64(self.height, "height")
        _check_bytes(self.previous_block, 32, "previous_block")
        _check_u64(self.timestamp, "timestamp")
        _check_bytes(self.transaction_root, 32, "transaction_root")
        _check_bytes(self.state_root, 32, "state_root")
        _check_bytes(self.target, 32, "target")
        _check_u64(self.nonce, "nonce")

    def encode(self) -> bytes:
        """Return the exact 170-byte v1 encoding; integers are little-endian."""
        return b"".join((
            self.version.to_bytes(2, "little"),
            self.network_id,
            self.height.to_bytes(8, "little"),
            self.previous_block,
            self.timestamp.to_bytes(8, "little"),
            self.transaction_root,
            self.state_root,
            self.target,
            self.nonce.to_bytes(8, "little"),
        ))

    @classmethod
    def decode(cls, raw: bytes) -> "BlockHeader":
        """Decode exactly one header; reject truncation, suffixes and versions."""
        if not isinstance(raw, bytes):
            raise HeaderDecodeError("input must be bytes")
        if len(raw) < HEADER_ENCODED_LEN:
            raise HeaderDecodeError("truncated")
        if len(raw) > HEADER_ENCODED_LEN:
            raise HeaderDecodeError("trailing bytes")
        version = int.from_bytes(raw[0:2], "little")
        if version != HEADER_VERSION:
            raise HeaderDecodeError("unsupported version")
        try:
            return cls(
                network_id=raw[2:18],
                height=int.from_bytes(raw[18:26], "little"),
                previous_block=raw[26:58],
                timestamp=int.from_bytes(raw[58:66], "little"),
                transaction_root=raw[66:98],
                state_root=raw[98:130],
                target=raw[130:162],
                nonce=int.from_bytes(raw[162:170], "little"),
                version=version,
            )
        except ValueError as exc:
            raise HeaderDecodeError(str(exc)) from exc


@dataclass(frozen=True)
class HeaderContext:
    expected_network: bytes
    expected_height: int
    expected_parent: bytes
    expected_target: bytes
    median_time_past: int
    adjusted_now: int

    def __post_init__(self) -> None:
        _check_bytes(self.expected_network, 16, "expected_network")
        _check_u64(self.expected_height, "expected_height")
        _check_bytes(self.expected_parent, 32, "expected_parent")
        _check_bytes(self.expected_target, 32, "expected_target")
        _check_u64(self.median_time_past, "median_time_past")
        _check_u64(self.adjusted_now, "adjusted_now")


def validate_header(
    header: BlockHeader,
    context: HeaderContext,
    future_drift_seconds: int,
    digest: bytes,
) -> None:
    """Validate context and an externally computed digest without state mutation.

    This mirrors the current Rust validation boundary. It intentionally does
    not calculate difficulty, choose a branch, compute RandomX, or hash blocks.
    """
    _check_u64(future_drift_seconds, "future_drift_seconds")
    _check_bytes(digest, 32, "digest")
    if header.network_id != context.expected_network:
        raise HeaderValidationError("wrong_network")
    if header.height != context.expected_height:
        raise HeaderValidationError("wrong_height")
    if header.previous_block != context.expected_parent:
        raise HeaderValidationError("wrong_parent")
    if header.target == bytes(32):
        raise HeaderValidationError("zero_target")
    if header.target != context.expected_target:
        raise HeaderValidationError("unexpected_target")
    if header.timestamp <= context.median_time_past:
        raise HeaderValidationError("timestamp_not_after_median")

    latest_allowed = min(U64_MAX, context.adjusted_now + future_drift_seconds)
    if header.timestamp > latest_allowed:
        raise HeaderValidationError("timestamp_too_far_in_future")
    if int.from_bytes(digest, "big") > int.from_bytes(header.target, "big"):
        raise HeaderValidationError("invalid_proof_of_work")
