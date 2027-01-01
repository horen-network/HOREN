import json
import re
import unittest
from pathlib import Path
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parents[2]


class ProjectClaimsTests(unittest.TestCase):
    def test_readme_does_not_claim_launch_readiness(self):
        readme = (ROOT / "README.md").read_text(encoding="utf-8").lower()
        self.assertIn("there is no production network", readme)
        self.assertIn("public testnet", readme)
        self.assertIn("legacy bitcoin core-derived source", readme)
        governance = (ROOT / "docs/development/repository-governance.md").read_text(encoding="utf-8").lower()
        self.assertIn("ruleset is disabled", governance)
        self.assertIn("direct pushes", governance)

    def test_readme_links_resolve_to_repository_paths(self):
        readme = (ROOT / "README.md").read_text(encoding="utf-8")
        links = re.findall(r"\[[^\]]+\]\(([^)]+)\)", readme)
        for target in links:
            parsed = urlsplit(target)
            if parsed.scheme or parsed.netloc or target.startswith("#"):
                continue
            path = (ROOT / parsed.path).resolve()
            with self.subTest(target=target):
                self.assertTrue(path == ROOT or ROOT in path.parents)
                self.assertTrue(path.exists(), f"Broken README link: {target}")

    def test_machine_manifest_keeps_networks_and_prp_disabled(self):
        manifest = json.loads((ROOT / "spec/protocol.json").read_text(encoding="utf-8"))
        for name, network in manifest["networks"].items():
            with self.subTest(network=name):
                self.assertIs(network["launch_authorized"], False)
        self.assertIs(manifest["particle_redistribution_protocol"]["enabled"], False)

    def test_architecture_and_adversarial_gates_are_present(self):
        architecture = ROOT / "docs/architecture/reference-architecture-v1.md"
        adversarial = ROOT / "docs/security/adversarial-test-catalog.md"
        self.assertTrue(architecture.is_file())
        self.assertTrue(adversarial.is_file())
        self.assertTrue((ROOT / "docs/research/bitcoin-core-license-inventory.md").is_file())
        self.assertTrue((ROOT / "docs/specification/protocol-envelope-v0.1.md").is_file())
        self.assertTrue((ROOT / "rust/crates/horen-protocol/src/lib.rs").is_file())
        self.assertTrue((ROOT / "rust/crates/horen-consensus/src/lib.rs").is_file())
        self.assertTrue((ROOT / "rust/crates/horen-policy/src/lib.rs").is_file())
        workspace = (ROOT / "rust/Cargo.toml").read_text(encoding="utf-8")
        self.assertIn('"crates/horen-policy"', workspace)
        self.assertIn('"crates/horen-consensus"', workspace)
        header_spec = ROOT / "docs/architecture/consensus-header-v0.1.md"
        self.assertTrue(header_spec.is_file())
        self.assertIn("not a complete consensus specification", header_spec.read_text(encoding="utf-8").lower())
        self.assertTrue((ROOT / "legacy/README.md").is_file())
        self.assertIn("not a current executable architecture", architecture.read_text(encoding="utf-8"))
        self.assertIn("release blockers", adversarial.read_text(encoding="utf-8").lower())

    def test_main_spec_workflow_preserves_each_commit_run(self):
        workflow = (ROOT / ".github/workflows/horen-spec.yml").read_text(encoding="utf-8")
        self.assertIn("group: horen-spec-${{ github.run_id }}", workflow)
        self.assertIn("cancel-in-progress: false", workflow)


    def test_randomx_and_chainwork_sources_are_integrated(self):
        self.assertTrue((ROOT / "rust/crates/horen-pow/src/lib.rs").is_file())
        self.assertTrue((ROOT / "rust/crates/horen-consensus/src/difficulty.rs").is_file())
        self.assertTrue((ROOT / "rust/crates/horen-consensus/src/chainwork.rs").is_file())
        self.assertTrue((ROOT / "docs/architecture/consensus-profile-v0.1.md").is_file())
        self.assertTrue((ROOT / "docs/research/third-party-dependencies.md").is_file())
        workspace = (ROOT / "rust/Cargo.toml").read_text(encoding="utf-8")
        self.assertIn('"crates/horen-pow"', workspace)
        self.assertIn('randomx-rs = "=1.6.0"', (ROOT / "rust/crates/horen-pow/Cargo.toml").read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()
