#!/usr/bin/env python3
"""Fail-closed validation of the HOREN design manifest; not a node/crypto verifier."""
import json
import sys
from pathlib import Path

TOP_LEVEL = {
    "manifest_version", "project", "principles", "networks", "consensus",
    "monetary_policy", "privacy", "self_defending_money",
    "particle_redistribution_protocol", "transaction_model", "p2p",
    "implementation_gates",
}
FIELDS = {
    "project": {"name", "network_type", "status", "release_channel", "real_funds_allowed"},
    "principles": {"privacy_by_default", "self_defending_money", "particle_redistribution_protocol", "no_central_consensus_operator", "consensus_must_be_deterministic", "no_llm_in_consensus_or_transaction_authorization"},
    "consensus": {"algorithm", "block_interval_seconds", "difficulty_adjustment", "finality_model", "validator_or_miner_selection", "fork_choice_rule", "genesis_construction", "activation_mechanism", "status"},
    "monetary_policy": {"ticker", "base_unit", "decimal_places", "maximum_supply", "initial_subsidy", "issuance_schedule", "premine", "fee_model", "status"},
    "privacy": {"default_transaction_privacy", "transparent_fallback_by_default", "cryptographic_construction", "sender_privacy", "recipient_privacy", "amount_privacy", "network_layer_privacy", "view_key_model", "auditing_and_recovery_model", "status"},
    "self_defending_money": {"policy_scope", "wallet_only_enforcement_is_sufficient", "consensus_enforcement_design", "recovery_trust_model", "guardian_or_threshold_model", "policy_update_rules", "status"},
    "particle_redistribution_protocol": {"enabled", "opt_in", "intended_period", "redistribution_fraction", "eligibility_rule", "sybil_resistance", "randomness_beacon", "privacy_compatibility", "proof_format", "economic_safety_limits", "status"},
    "transaction_model": {"state_model", "transaction_encoding", "signature_scheme", "address_encoding", "fee_policy", "mempool_policy", "status"},
    "p2p": {"protocol_version", "peer_discovery", "transport_encryption", "eclipse_and_sybil_defenses", "status"},
    "implementation_gates": {"custom_genesis_required", "custom_consensus_required", "custom_issuance_required", "custom_addresses_required", "privacy_audit_required", "self_defense_audit_required", "prp_audit_required_before_activation", "independent_review_required_before_mainnet", "mainnet_blocked_until_all_gates_pass"},
}
NETWORK_FIELDS = {"launch_authorized", "genesis_hash", "message_start", "default_port", "address_prefixes"}
EXPECTED_POLICY_SCOPE = [
    "owner_defined_spend_limits",
    "step_up_authorization",
    "unusual_transfer_detection",
    "compromised_key_containment",
    "decentralized_recovery",
]


class ManifestError(ValueError):
    """Raised when the manifest violates a HOREN design invariant."""


def require(condition, message):
    if not condition:
        raise ManifestError(message)


def _unique_object(pairs):
    """Reject duplicate JSON keys instead of silently accepting the last value."""
    result = {}
    for key, value in pairs:
        if key in result:
            raise ManifestError(f"duplicate JSON object key: {key!r}")
        result[key] = value
    return result


def _reject_non_finite(value):
    raise ManifestError(f"non-finite JSON number is forbidden: {value}")


def load_manifest(path):
    """Load strict JSON: duplicate keys and NaN/Infinity are not accepted."""
    return json.loads(
        Path(path).read_text(encoding="utf-8"),
        object_pairs_hook=_unique_object,
        parse_constant=_reject_non_finite,
    )


def exact_object(value, expected, label):
    require(isinstance(value, dict), f"{label} must be an object")
    missing = expected - value.keys()
    extra = value.keys() - expected
    require(not missing, f"{label} missing fields: {sorted(missing)}")
    require(not extra, f"{label} has unexpected fields: {sorted(extra)}")


def validate_manifest(data):
    exact_object(data, TOP_LEVEL, "manifest")
    require(data["manifest_version"] == "0.1.0", "unsupported manifest version")
    for section, expected in FIELDS.items():
        exact_object(data[section], expected, section)

    project = data["project"]
    require(
        project["name"] == "HOREN"
        and project["network_type"] == "independent_layer_1"
        and project["status"] == "protocol_design"
        and project["release_channel"] == "experimental"
        and project["real_funds_allowed"] is False,
        "project identity or safety state changed",
    )

    principles = data["principles"]
    require(all(value is True for value in principles.values()), "all required principles must remain true")

    networks = data["networks"]
    exact_object(networks, {"mainnet", "testnet", "regtest"}, "networks")
    for name, network in networks.items():
        exact_object(network, NETWORK_FIELDS, f"networks.{name}")
        require(network["launch_authorized"] is False, f"{name} launch must remain blocked")
        for field in NETWORK_FIELDS - {"launch_authorized"}:
            require(network[field] is None, f"{name}.{field} must remain unset until protocol freeze")

    consensus = data["consensus"]
    require(
        consensus["algorithm"] == "RandomX Proof of Work (prototype direction; not mainnet-approved)",
        "consensus prototype direction changed without an ADR",
    )
    for field in FIELDS["consensus"] - {"algorithm", "status"}:
        require(consensus[field] is None, f"consensus.{field} remains unset pending full specification")
    require(consensus["status"] == "prototype_direction_selected", "consensus prototype status changed")

    monetary = data["monetary_policy"]
    for field in FIELDS["monetary_policy"] - {"status"}:
        require(monetary[field] is None, f"monetary_policy.{field} cannot be guessed")
    require(monetary["status"] == "not_specified", "monetary policy must remain unresolved")

    privacy = data["privacy"]
    require(privacy["default_transaction_privacy"] is True, "privacy must be the default")
    require(privacy["transparent_fallback_by_default"] is False, "transparent fallback cannot be default")
    for field in ("cryptographic_construction", "view_key_model", "auditing_and_recovery_model"):
        require(privacy[field] is None, f"privacy.{field} requires reviewed design")
    require(
        privacy["sender_privacy"] == privacy["recipient_privacy"] == privacy["amount_privacy"] == "required",
        "sender, recipient, and amount privacy are mandatory",
    )
    require(
        privacy["network_layer_privacy"] == "research_required" and privacy["status"] == "research_required",
        "network privacy requires explicit research",
    )

    defense = data["self_defending_money"]
    require(defense["wallet_only_enforcement_is_sufficient"] is False, "wallet-only restrictions are bypassable with a stolen key")
    require(defense["policy_scope"] == EXPECTED_POLICY_SCOPE, "required Self-Defending Money capabilities changed")
    for field in ("consensus_enforcement_design", "recovery_trust_model", "guardian_or_threshold_model", "policy_update_rules"):
        require(defense[field] is None, f"self_defending_money.{field} requires reviewed design")
    require(defense["status"] == "design_required", "Self-Defending Money must remain gated")

    prp = data["particle_redistribution_protocol"]
    require(prp["enabled"] is False and prp["opt_in"] is True and prp["intended_period"] == "monthly", "PRP must remain voluntary and disabled")
    for field in ("redistribution_fraction", "eligibility_rule", "sybil_resistance", "randomness_beacon", "privacy_compatibility", "proof_format", "economic_safety_limits"):
        require(prp[field] is None, f"PRP.{field} must not be invented")
    require(prp["status"] == "disabled_pending_design", "PRP activation gate violated")

    transaction = data["transaction_model"]
    require(transaction["state_model"] == "shielded_note_based_utxo", "transaction state model changed without an ADR")
    require(transaction["transaction_encoding"] == "HOREN shielded envelope v1 (experimental)", "transaction encoding changed")
    for field in ("signature_scheme", "address_encoding", "fee_policy", "mempool_policy"):
        require(transaction[field] is None, f"transaction_model.{field} remains unset pending review")
    require(transaction["status"] == "experimental_envelope_implemented", "transaction implementation status changed")

    p2p = data["p2p"]
    for field in ("protocol_version", "peer_discovery", "eclipse_and_sybil_defenses"):
        require(p2p[field] is None, f"p2p.{field} requires an approved decision")
    require(p2p["transport_encryption"] == "research_required" and p2p["status"] == "design_required", "P2P security design gate changed")

    gates = data["implementation_gates"]
    require(all(value is True for value in gates.values()), "all implementation and release gates must remain enabled")
    return [
        "manifest shape and version valid",
        "independent Layer 1 identity preserved",
        "all three network launches and real-funds use blocked",
        "RandomX prototype direction recorded; full consensus rules remain unresolved",
        "privacy-by-default and no-transparent-downgrade invariants preserved",
        "Self-Defending Money key-compromise boundary preserved",
        "PRP remains opt-in and disabled",
        "shielded envelope prototype recorded; proof, authorization and P2P rules remain gated",
        "all release and audit gates remain enabled",
    ]


def main():
    if len(sys.argv) > 2:
        print("usage: validate.py [manifest.json]", file=sys.stderr)
        return 2
    path = sys.argv[1] if len(sys.argv) == 2 else "spec/protocol.json"
    try:
        data = load_manifest(path)
        for message in validate_manifest(data):
            print("OK  " + message)
    except (OSError, UnicodeError, json.JSONDecodeError, ManifestError) as exc:
        print(f"ERROR  {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
