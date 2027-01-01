import json
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

class SchemaContractTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.schema = json.loads((ROOT / "spec/protocol.schema.json").read_text(encoding="utf-8"))
        cls.manifest = json.loads((ROOT / "spec/protocol.json").read_text(encoding="utf-8"))

    def test_manifest_and_schema_are_valid_json(self):
        self.assertIsInstance(self.schema, dict)
        self.assertIsInstance(self.manifest, dict)

    def test_all_manifest_top_level_keys_are_required_by_schema(self):
        self.assertEqual(set(self.schema["required"]), set(self.manifest))
        self.assertEqual(set(self.schema["properties"]), set(self.manifest))

    def test_top_level_schema_is_closed(self):
        self.assertIs(self.schema["additionalProperties"], False)

    def test_all_section_references_resolve(self):
        for key, value in self.schema["properties"].items():
            if "$ref" in value:
                target = value["$ref"].split("/")[-1]
                self.assertIn(target, self.schema["$defs"], key)

    def test_all_object_definitions_are_closed(self):
        for name, definition in self.schema["$defs"].items():
            if definition.get("type") == "object":
                self.assertIs(definition.get("additionalProperties"), False, name)
                self.assertEqual(set(definition.get("required", [])), set(definition.get("properties", {})), name)

    def test_networks_are_all_present_and_unlaunched(self):
        self.assertEqual(set(self.manifest["networks"]), {"mainnet", "testnet", "regtest"})
        for network in self.manifest["networks"].values():
            self.assertIs(network["launch_authorized"], False)

if __name__ == "__main__":
    unittest.main()
