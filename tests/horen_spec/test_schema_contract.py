import json
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def iter_refs(value):
    if isinstance(value, dict):
        if "$ref" in value:
            yield value["$ref"]
        for child in value.values():
            yield from iter_refs(child)
    elif isinstance(value, list):
        for child in value:
            yield from iter_refs(child)


class SchemaContractTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.schema = json.loads((ROOT / "spec/protocol.schema.json").read_text(encoding="utf-8"))
        cls.manifest = json.loads((ROOT / "spec/protocol.json").read_text(encoding="utf-8"))

    def test_manifest_and_schema_are_valid_json(self):
        self.assertIsInstance(self.schema, dict)
        self.assertIsInstance(self.manifest, dict)

    def test_manifest_and_schema_top_level_keys_match(self):
        self.assertEqual(set(self.schema["required"]), set(self.manifest))
        self.assertEqual(set(self.schema["properties"]), set(self.manifest))

    def test_top_level_schema_is_closed(self):
        self.assertIs(self.schema["additionalProperties"], False)

    def test_every_reference_resolves(self):
        definitions = self.schema["$defs"]
        for ref in iter_refs(self.schema):
            self.assertTrue(ref.startswith("#/$defs/"), ref)
            target = ref.removeprefix("#/$defs/")
            self.assertIn(target, definitions, ref)

    def test_every_object_definition_is_closed_and_complete(self):
        for name, definition in self.schema["$defs"].items():
            if definition.get("type") == "object":
                self.assertIs(definition.get("additionalProperties"), False, name)
                self.assertEqual(set(definition.get("required", [])), set(definition.get("properties", {})), name)

    def test_networks_are_all_present_and_unlaunched(self):
        self.assertEqual(set(self.manifest["networks"]), {"mainnet", "testnet", "regtest"})
        for network in self.manifest["networks"].values():
            self.assertIs(network["launch_authorized"], False)

    def test_policy_scope_schema_is_exact_not_merely_minimum_length(self):
        expected = [
            "owner_defined_spend_limits",
            "step_up_authorization",
            "unusual_transfer_detection",
            "compromised_key_containment",
            "decentralized_recovery",
        ]
        self.assertEqual(self.schema["$defs"]["selfDefense"]["properties"]["policy_scope"]["const"], expected)


if __name__ == "__main__":
    unittest.main()
