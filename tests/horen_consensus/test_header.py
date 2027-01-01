import json
import unittest
from pathlib import Path

from tools.horen_consensus_reference import (
    U64_MAX,
    BlockHeader,
    HeaderContext,
    HeaderDecodeError,
    HeaderValidationError,
    validate_header,
)

ROOT = Path(__file__).resolve().parents[2]


def fixture():
    header = BlockHeader(
        network_id=bytes([1]) * 16,
        height=8,
        previous_block=bytes([2]) * 32,
        timestamp=1_100,
        transaction_root=bytes([3]) * 32,
        state_root=bytes([4]) * 32,
        target=bytes([0x80]) * 32,
        nonce=9,
    )
    context = HeaderContext(
        expected_network=bytes([1]) * 16,
        expected_height=8,
        expected_parent=bytes([2]) * 32,
        expected_target=bytes([0x80]) * 32,
        median_time_past=1_000,
        adjusted_now=1_100,
    )
    return header, context


class HeaderReferenceTests(unittest.TestCase):
    def test_shared_vector_matches_exact_rust_header_layout(self):
        vector = json.loads(
            (ROOT / "spec/test-vectors/consensus-header-v1.json").read_text(encoding="utf-8")
        )
        values = vector["header"]
        header = BlockHeader(
            network_id=bytes.fromhex(values["network_id_hex"]),
            height=values["height"],
            previous_block=bytes.fromhex(values["previous_block_hex"]),
            timestamp=values["timestamp"],
            transaction_root=bytes.fromhex(values["transaction_root_hex"]),
            state_root=bytes.fromhex(values["state_root_hex"]),
            target=bytes.fromhex(values["target_hex"]),
            nonce=values["nonce"],
            version=values["version"],
        )
        encoded = bytes.fromhex(vector["expected_encoded_hex"])
        self.assertEqual(len(encoded), 170)
        self.assertEqual(header.encode(), encoded)
        self.assertEqual(BlockHeader.decode(encoded), header)

    def test_decoder_rejects_truncation_suffix_and_unknown_version(self):
        header, _ = fixture()
        encoded = header.encode()
        with self.assertRaisesRegex(HeaderDecodeError, "truncated"):
            BlockHeader.decode(encoded[:-1])
        with self.assertRaisesRegex(HeaderDecodeError, "trailing bytes"):
            BlockHeader.decode(encoded + b"\x00")
        unknown = bytearray(encoded)
        unknown[0:2] = (2).to_bytes(2, "little")
        with self.assertRaisesRegex(HeaderDecodeError, "unsupported version"):
            BlockHeader.decode(bytes(unknown))

    def test_target_comparison_is_unsigned_big_endian_and_inclusive(self):
        header, context = fixture()
        validate_header(header, context, 720, bytes([0x80]) * 32)
        with self.assertRaisesRegex(HeaderValidationError, "invalid_proof_of_work"):
            validate_header(header, context, 720, bytes([0x81]) * 32)

    def test_context_mismatches_fail_closed(self):
        header, context = fixture()
        cases = [
            ("wrong_network", HeaderContext(bytes([7]) * 16, 8, context.expected_parent, context.expected_target, 1_000, 1_100)),
            ("wrong_height", HeaderContext(context.expected_network, 9, context.expected_parent, context.expected_target, 1_000, 1_100)),
            ("wrong_parent", HeaderContext(context.expected_network, 8, bytes([7]) * 32, context.expected_target, 1_000, 1_100)),
            ("unexpected_target", HeaderContext(context.expected_network, 8, context.expected_parent, bytes([0x81]) * 32, 1_000, 1_100)),
            ("timestamp_not_after_median", HeaderContext(context.expected_network, 8, context.expected_parent, context.expected_target, 1_100, 1_100)),
        ]
        for expected, bad_context in cases:
            with self.subTest(expected=expected):
                with self.assertRaises(HeaderValidationError) as raised:
                    validate_header(header, bad_context, 720, bytes(32))
                self.assertEqual(raised.exception.code, expected)

    def test_zero_target_and_future_timestamp_are_rejected(self):
        header, context = fixture()
        zero_target_header = BlockHeader(
            network_id=header.network_id,
            height=header.height,
            previous_block=header.previous_block,
            timestamp=header.timestamp,
            transaction_root=header.transaction_root,
            state_root=header.state_root,
            target=bytes(32),
            nonce=header.nonce,
        )
        zero_context = HeaderContext(
            context.expected_network, 8, context.expected_parent, bytes(32), 1_000, 1_100
        )
        with self.assertRaisesRegex(HeaderValidationError, "zero_target"):
            validate_header(zero_target_header, zero_context, 720, bytes(32))

        future = BlockHeader(
            header.network_id,
            8,
            header.previous_block,
            2_000,
            header.transaction_root,
            header.state_root,
            header.target,
            header.nonce,
        )
        with self.assertRaisesRegex(HeaderValidationError, "timestamp_too_far_in_future"):
            validate_header(future, context, 720, bytes(32))

    def test_future_drift_addition_saturates_at_u64_max(self):
        header = BlockHeader(
            bytes([1]) * 16,
            8,
            bytes([2]) * 32,
            U64_MAX,
            bytes([3]) * 32,
            bytes([4]) * 32,
            bytes([0xff]) * 32,
            9,
        )
        context = HeaderContext(
            bytes([1]) * 16,
            8,
            bytes([2]) * 32,
            bytes([0xff]) * 32,
            U64_MAX - 1,
            U64_MAX - 10,
        )
        validate_header(header, context, 20, bytes(32))

    def test_integer_and_byte_widths_are_checked(self):
        header, _ = fixture()
        with self.assertRaisesRegex(ValueError, "height must be"):
            BlockHeader(
                header.network_id,
                True,
                header.previous_block,
                header.timestamp,
                header.transaction_root,
                header.state_root,
                header.target,
                header.nonce,
            )
        with self.assertRaisesRegex(ValueError, "network_id must be"):
            BlockHeader(
                b"short",
                8,
                header.previous_block,
                header.timestamp,
                header.transaction_root,
                header.state_root,
                header.target,
                header.nonce,
            )


if __name__ == "__main__":
    unittest.main()
