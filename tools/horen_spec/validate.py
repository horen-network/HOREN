#!/usr/bin/env python3
"""Fail-closed HOREN manifest guardrails; not a consensus or crypto verifier."""
import json
import sys
from pathlib import Path

REQUIRED = {"manifest_version","project","principles","networks","consensus","monetary_policy","privacy","self_defending_money","particle_redistribution_protocol","transaction_model","p2p","implementation_gates"}

class ManifestError(ValueError):
    pass

def require(ok, message):
    if not ok:
        raise ManifestError(message)

def validate_manifest(data):
    require(isinstance(data, dict), "manifest root must be an object")
    require(REQUIRED <= data.keys(), "missing required top-level section")
    p = data["project"]
    require(p.get("name") == "HOREN" and p.get("network_type") == "independent_layer_1", "HOREN must remain an independent Layer 1")
    require(p.get("status") == "protocol_design" and p.get("real_funds_allowed") is False, "draft/real-funds safety gate violated")
    for k in ("privacy_by_default","self_defending_money","particle_redistribution_protocol","no_central_consensus_operator","consensus_must_be_deterministic","no_llm_in_consensus_or_transaction_authorization"):
        require(data["principles"].get(k) is True, f"required principle violated: {k}")
    for name in ("mainnet","testnet","regtest"):
        n = data["networks"].get(name)
        require(isinstance(n, dict) and n.get("launch_authorized") is False, f"{name} must not be launch-authorized")
        for f in ("genesis_hash","message_start","default_port","address_prefixes"):
            require(n.get(f) is None, f"{name}.{f} cannot be guessed before protocol freeze")
    c = data["consensus"]
    for f in ("algorithm","block_interval_seconds","difficulty_adjustment","finality_model","validator_or_miner_selection","fork_choice_rule","genesis_construction","activation_mechanism"):
        require(c.get(f) is None, f"consensus.{f} needs an approved decision")
    require(c.get("status") == "not_specified", "consensus must remain unresolved")
    m = data["monetary_policy"]
    for f in ("ticker","base_unit","decimal_places","maximum_supply","initial_subsidy","issuance_schedule","premine","fee_model"):
        require(m.get(f) is None, f"monetary_policy.{f} must not be assumed")
    require(m.get("status") == "not_specified", "monetary policy must remain unresolved")
    pr = data["privacy"]
    require(pr.get("default_transaction_privacy") is True and pr.get("transparent_fallback_by_default") is False, "privacy-by-default invariant violated")
    require(pr.get("cryptographic_construction") is None and pr.get("status") == "research_required", "unreviewed privacy design selected")
    sd = data["self_defending_money"]
    require(sd.get("wallet_only_enforcement_is_sufficient") is False, "wallet-only checks cannot protect against a stolen signing key")
    for f in ("consensus_enforcement_design","recovery_trust_model","guardian_or_threshold_model","policy_update_rules"):
        require(sd.get(f) is None, f"self_defending_money.{f} requires review")
    require(sd.get("status") == "design_required", "Self-Defending Money must remain gated")
    prp = data["particle_redistribution_protocol"]
    require(prp.get("enabled") is False and prp.get("opt_in") is True and prp.get("intended_period") == "monthly", "PRP must remain voluntary and disabled")
    for f in ("redistribution_fraction","eligibility_rule","sybil_resistance","randomness_beacon","privacy_compatibility","proof_format","economic_safety_limits"):
        require(prp.get(f) is None, f"PRP.{f} must not be invented")
    require(prp.get("status") == "disabled_pending_design", "PRP activation gate violated")
    for k in ("custom_genesis_required","custom_consensus_required","custom_issuance_required","custom_addresses_required","privacy_audit_required","self_defense_audit_required","prp_audit_required_before_activation","independent_review_required_before_mainnet","mainnet_blocked_until_all_gates_pass"):
        require(data["implementation_gates"].get(k) is True, f"release gate must remain enabled: {k}")
    return ["manifest structure valid","independent Layer 1 preserved","privacy-by-default preserved","Self-Defending Money security boundary preserved","PRP opt-in and disabled","unapproved consensus/economic/network values unset","mainnet and real funds blocked"]

def main():
    path = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("spec/protocol.json")
    try:
        for line in validate_manifest(json.loads(path.read_text(encoding="utf-8"))):
            print("OK  " + line)
    except (OSError, json.JSONDecodeError, ManifestError) as exc:
        print(f"ERROR  {exc}", file=sys.stderr)
        return 1
    return 0

if __name__ == "__main__":
    raise SystemExit(main())
