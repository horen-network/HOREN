import copy
import json
import unittest
from pathlib import Path
from tools.horen_spec.validate import ManifestError, validate_manifest

ROOT = Path(__file__).resolve().parents[2]

class ManifestTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.data = json.loads((ROOT / "spec/protocol.json").read_text(encoding="utf-8"))

    def reject(self, mutate):
        data = copy.deepcopy(self.data)
        mutate(data)
        with self.assertRaises(ManifestError):
            validate_manifest(data)

    def test_current_manifest_passes(self):
        self.assertEqual(len(validate_manifest(self.data)), 7)
    def test_independent_chain_required(self):
        self.reject(lambda d: d["project"].update(network_type="bitcoin"))
    def test_no_real_funds(self):
        self.reject(lambda d: d["project"].update(real_funds_allowed=True))
    def test_no_guessed_genesis(self):
        self.reject(lambda d: d["networks"]["mainnet"].update(genesis_hash="00" * 32))
    def test_no_assumed_consensus(self):
        self.reject(lambda d: d["consensus"].update(algorithm="sha256d"))
    def test_no_assumed_supply(self):
        self.reject(lambda d: d["monetary_policy"].update(maximum_supply=21000000))
    def test_privacy_is_default(self):
        self.reject(lambda d: d["privacy"].update(default_transaction_privacy=False))
    def test_wallet_only_security_is_rejected(self):
        self.reject(lambda d: d["self_defending_money"].update(wallet_only_enforcement_is_sufficient=True))
    def test_prp_cannot_be_enabled(self):
        self.reject(lambda d: d["particle_redistribution_protocol"].update(enabled=True))
    def test_prp_must_be_opt_in(self):
        self.reject(lambda d: d["particle_redistribution_protocol"].update(opt_in=False))
    def test_mainnet_gate_is_mandatory(self):
        self.reject(lambda d: d["implementation_gates"].update(mainnet_blocked_until_all_gates_pass=False))

if __name__ == "__main__":
    unittest.main()
