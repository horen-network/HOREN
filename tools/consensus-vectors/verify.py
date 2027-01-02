#!/usr/bin/env python3
"""Independent, dependency-free HOREN v0.1 monetary and envelope vectors."""

from __future__ import annotations

import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
VECTORS = json.loads((HERE / "monetary-v1.json").read_text(encoding="utf-8"))

ATOMIC = VECTORS["atomic_units_per_horen"]
MAX_SUPPLY = VECTORS["maximum_supply"]
FOUNDER = VECTORS["genesis_founder_allocation"]
MINING_BUDGET = VECTORS["mining_budget"]
INITIAL = VECTORS["initial_subsidy"]
INTERVAL = VECTORS["halving_interval"]


def scheduled_subsidy(height: int) -> int:
    if height <= 0:
        return 0
    epoch = (height - 1) // INTERVAL
    return INITIAL >> epoch if epoch < 128 else 0


def branch_subsidy(height: int, total_issued_on_parent: int) -> int:
    if height <= 0:
        raise ValueError("Genesis has no mining subsidy")
    mining_issued = total_issued_on_parent - FOUNDER
    if mining_issued < 0:
        raise ValueError("founder allocation has not been issued")
    remaining = MINING_BUDGET - mining_issued
    if remaining < 0:
        raise ValueError("mining issuance exceeds budget")
    return min(scheduled_subsidy(height), remaining)


def derive_terminal_height() -> tuple[int, int, int]:
    remaining = MINING_BUDGET
    epoch = 0
    while epoch < 128:
        reward = INITIAL >> epoch
        if reward == 0:
            raise AssertionError("budget cannot be exhausted by zero subsidy")
        blocks = (remaining + reward - 1) // reward
        if blocks <= INTERVAL:
            final_reward = remaining - (blocks - 1) * reward
            return epoch * INTERVAL + blocks, final_reward, remaining
        remaining -= reward * INTERVAL
        epoch += 1
    raise AssertionError("terminal height not found")


def encode_transaction_vector() -> bytes:
    vector = VECTORS["canonical_transaction_envelope"]
    network = bytes.fromhex(vector["network_id_hex"])
    nullifiers = [bytes.fromhex(value) for value in vector["nullifiers_hex"]]
    outputs = [bytes.fromhex(value) for value in vector["output_commitments_hex"]]
    proof = bytes.fromhex(vector["proof_hex"])
    encoded = (
        (vector["version"]).to_bytes(2, "little")
        + network
        + vector["expiry_height"].to_bytes(8, "little")
        + vector["fee"].to_bytes(16, "little")
        + len(nullifiers).to_bytes(2, "little")
        + len(outputs).to_bytes(2, "little")
        + len(proof).to_bytes(4, "little")
        + b"".join(nullifiers)
        + b"".join(outputs)
        + proof
    )
    return encoded


def verify() -> None:
    assert MAX_SUPPLY == 21_000_000 * ATOMIC
    assert FOUNDER == MAX_SUPPLY // 10
    assert MINING_BUDGET == MAX_SUPPLY - FOUNDER
    assert scheduled_subsidy(0) == 0
    for vector in VECTORS["vectors"]:
        height = vector["height"]
        if "expected_scheduled_subsidy" in vector:
            assert scheduled_subsidy(height) == vector["expected_scheduled_subsidy"]
        else:
            assert branch_subsidy(height, vector["total_issued_parent"]) == vector["expected_subsidy"]

    terminal, final_reward, _ = derive_terminal_height()
    assert terminal == VECTORS["terminal_height"] == 10_334_401
    assert final_reward == 436_800
    assert branch_subsidy(terminal, MAX_SUPPLY - final_reward) == final_reward
    assert branch_subsidy(terminal + 1, MAX_SUPPLY) == 0

    encoded = encode_transaction_vector()
    tx_vector = VECTORS["canonical_transaction_envelope"]
    assert len(encoded) == tx_vector["encoded_length"] == 115
    assert encoded.hex() == tx_vector["encoded_hex"]


if __name__ == "__main__":
    verify()
    print("HOREN independent monetary and canonical-envelope vectors: PASS")
