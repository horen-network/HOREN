import copy
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from tools.horen_spec.validate import ManifestError, load_manifest, validate_manifest

ROOT = Path(__file__).resolve().parents[2]
VALIDATOR = ROOT / "tools" / "horen_spec" / "validate.py"


class ManifestTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.data = json.loads((ROOT / "spec/protocol.json").read_text(encoding="utf-8"))

    def reject(self, mutate):
        candidate = copy.deepcopy(self.data)
        mutate(candidate)
        with self.assertRaises(ManifestError):
            validate_manifest(candidate)

    def test_current_manifest_passes(self):
        self.assertEqual(len(validate_manifest(self.data)), 9)

    def test_unknown_top_level_field_rejected(self):
        self.reject(lambda d: d.update(unreviewed_feature=True))

    def test_missing_required_section_rejected(self):
        self.reject(lambda d: d.pop("p2p"))

    def test_wrong_container_types_rejected(self):
        for replacement in (None, [], "not-an-object", 1):
            with self.subTest(replacement=replacement):
                self.reject(lambda d, value=replacement: d.update(networks=value))

    def test_independent_chain_required(self):
        self.reject(lambda d: d["project"].update(network_type="bitcoin"))

    def test_real_funds_forbidden(self):
        self.reject(lambda d: d["project"].update(real_funds_allowed=True))

    def test_integer_zero_is_not_boolean_false(self):
        self.reject(lambda d: d["project"].update(real_funds_allowed=0))

    def test_all_networks_blocked(self):
        for name in ("mainnet", "testnet", "regtest"):
            with self.subTest(network=name):
                self.reject(lambda d, n=name: d["networks"][n].update(launch_authorized=True))

    def test_network_identity_not_guessed(self):
        self.reject(lambda d: d["networks"]["mainnet"].update(genesis_hash="00" * 32))

    def test_consensus_prototype_direction_is_pinned_but_not_mainnet_approved(self):
        self.reject(lambda d: d["consensus"].update(algorithm="sha256d"))
        self.reject(lambda d: d["consensus"].update(status="mainnet_approved"))

    def test_supply_not_assumed(self):
        self.reject(lambda d: d["monetary_policy"].update(maximum_supply=21000000))

    def test_all_principles_are_true(self):
        self.reject(lambda d: d["principles"].update(no_llm_in_consensus_or_transaction_authorization=False))

    def test_integer_one_is_not_boolean_true(self):
        self.reject(lambda d: d["principles"].update(privacy_by_default=1))

    def test_privacy_is_default(self):
        self.reject(lambda d: d["privacy"].update(default_transaction_privacy=False))

    def test_transparent_downgrade_not_default(self):
        self.reject(lambda d: d["privacy"].update(transparent_fallback_by_default=True))

    def test_sender_recipient_and_amount_privacy_required(self):
        self.reject(lambda d: d["privacy"].update(sender_privacy="optional"))

    def test_wallet_only_security_rejected(self):
        self.reject(lambda d: d["self_defending_money"].update(wallet_only_enforcement_is_sufficient=True))

    def test_required_self_defense_scope_cannot_be_removed(self):
        self.reject(lambda d: d["self_defending_money"].update(policy_scope=["spend_limits"]))

    def test_prp_cannot_be_enabled(self):
        self.reject(lambda d: d["particle_redistribution_protocol"].update(enabled=True))

    def test_prp_must_be_opt_in(self):
        self.reject(lambda d: d["particle_redistribution_protocol"].update(opt_in=False))

    def test_prp_economics_must_not_be_guessed(self):
        self.reject(lambda d: d["particle_redistribution_protocol"].update(redistribution_fraction=0.01))

    def test_transaction_prototype_envelope_is_pinned(self):
        self.reject(lambda d: d["transaction_model"].update(state_model="transparent_utxo"))
        self.reject(lambda d: d["transaction_model"].update(transaction_encoding="bitcoin_wire"))

    def test_p2p_design_gate_preserved(self):
        self.reject(lambda d: d["p2p"].update(transport_encryption="none"))

    def test_all_release_gates_mandatory(self):
        self.reject(lambda d: d["implementation_gates"].update(mainnet_blocked_until_all_gates_pass=False))

    def test_duplicate_json_keys_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "duplicate.json"
            path.write_text('{"manifest_version":"0.1.0","manifest_version":"0.1.0"}', encoding="utf-8")
            with self.assertRaises(ManifestError):
                load_manifest(path)

    def test_non_finite_json_numbers_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "nan.json"
            path.write_text('{"value":NaN}', encoding="utf-8")
            with self.assertRaises(ManifestError):
                load_manifest(path)

    def test_cli_reports_invalid_json_without_traceback(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "broken.json"
            path.write_text("{", encoding="utf-8")
            result = subprocess.run([sys.executable, str(VALIDATOR), str(path)], capture_output=True, text=True)
            self.assertEqual(result.returncode, 1)
            self.assertIn("ERROR", result.stderr)
            self.assertNotIn("Traceback", result.stderr)

    def test_cli_rejects_extra_arguments(self):
        result = subprocess.run([sys.executable, str(VALIDATOR), "one.json", "two.json"], capture_output=True, text=True)
        self.assertEqual(result.returncode, 2)
        self.assertIn("usage:", result.stderr)


if __name__ == "__main__":
    unittest.main()
