"""Verify the engine dependency graph against Cargo workspace declarations."""
import json
from pathlib import Path
import subprocess
import unittest

ROOT = Path(__file__).resolve().parents[1]
CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"
LAYERS = {
    "taleaxis-core": set(),
    "taleaxis-rules": {"taleaxis-core"},
    "taleaxis-system": {"taleaxis-rules", "serde", "serde_json"},
}


def check_layers(packages):
    # Cargo resolves workspace inheritance, dependency aliases and target tables.
    # --no-deps still lists every declared dependency, including optional ones.
    by_name = {pkg["name"]: pkg for pkg in packages}
    if by_name.keys() != LAYERS.keys():
        changed = sorted(by_name.keys() ^ LAYERS.keys())
        raise ValueError(f"Unexpected workspace package set: {changed}")
    for name, allowed in LAYERS.items():
        for dep in by_name[name]["dependencies"]:
            if dep["kind"] == "dev":
                continue
            other = dep["name"]
            if other not in allowed:
                raise ValueError(f"{name}: forbidden dependency on {other}")
            path = dep.get("path")
            if other not in LAYERS:
                if path or dep.get("source") != CRATES_IO:
                    raise ValueError(f"{name}: {other} must come from crates.io")
                continue
            # A registry package of the same name is not our local crate.
            local = Path(by_name[other]["manifest_path"]).resolve().parent
            if dep.get("source") or not path or Path(path).resolve() != local:
                raise ValueError(f"{name}: {other} must be a workspace path dependency")


class LayerTests(unittest.TestCase):
    def setUp(self):
        self.core = {"name": "taleaxis-core", "manifest_path": "core/Cargo.toml", "dependencies": []}
        self.rules = {"name": "taleaxis-rules", "manifest_path": "rules/Cargo.toml", "dependencies": [
            {"name": "taleaxis-core", "path": "core", "kind": None}
        ]}
        self.system = {"name": "taleaxis-system", "dependencies": [
            {"name": "taleaxis-rules", "path": "rules", "kind": None},
            {"name": "serde", "source": CRATES_IO, "kind": None},
            {"name": "serde_json", "source": CRATES_IO, "kind": None},
        ]}
        self.packages = [self.core, self.rules, self.system]

    def test_workspace_declarations(self):
        metadata = subprocess.check_output(
            ["cargo", "metadata", "--locked", "--format-version", "1", "--no-deps"], cwd=ROOT
        )
        check_layers(json.loads(metadata)["packages"])

    def test_dev_dependencies_are_allowed(self):
        self.core["dependencies"].append({"kind": "dev", "name": "proptest"})
        self.system["dependencies"].append({"kind": "dev", "name": "taleaxis-core"})
        check_layers(self.packages)

    def test_renamed_platform_and_build_dependencies_are_checked(self):
        for kind in [None, "build"]:
            with self.subTest(kind=kind):
                self.core["dependencies"] = [
                    {"kind": kind, "name": "bevy", "rename": "ui", "target": "cfg(windows)"}
                ]
                with self.assertRaisesRegex(ValueError, "taleaxis-core: forbidden dependency on bevy"):
                    check_layers(self.packages)

    def test_optional_io_dependencies_are_checked_in_every_layer(self):
        for layer in self.packages:
            for name in ["reqwest", "rusqlite", "tokio"]:
                with self.subTest(layer=layer["name"], dependency=name):
                    layer["dependencies"].append({
                        "kind": None, "name": name, "optional": True, "source": CRATES_IO,
                    })
                    with self.assertRaisesRegex(ValueError, f"forbidden dependency on {name}"):
                        check_layers(self.packages)
                    layer["dependencies"].pop()

    def test_external_namesake_cannot_replace_core(self):
        for source in [CRATES_IO, "git+https://example.org/core"]:
            with self.subTest(source=source):
                self.rules["dependencies"] = [{
                    "kind": None, "name": "taleaxis-core", "source": source, "rename": "clock",
                }]
                with self.assertRaisesRegex(ValueError, "workspace path"):
                    check_layers(self.packages)

    def test_system_requires_local_rules(self):
        self.system["dependencies"][0]["path"] = "elsewhere/rules"
        with self.assertRaisesRegex(ValueError, "taleaxis-system: taleaxis-rules must be a workspace path"):
            check_layers(self.packages)

    def test_system_rejects_substituted_registry_dependencies(self):
        for name in ("serde", "serde_json"):
            for source in [{"path": "other"}, {"source": "git+https://example.org/serde"}]:
                with self.subTest(name=name, source=source):
                    self.system["dependencies"] = [{"name": name, "kind": None, **source}]
                    with self.assertRaisesRegex(ValueError, "must come from crates.io"):
                        check_layers(self.packages)

    def test_system_and_rules_have_separate_allowlists(self):
        for layer, other in [(self.system, "taleaxis-core"), (self.system, "bevy"), (self.rules, "serde")]:
            with self.subTest(layer=layer["name"], dependency=other):
                layer["dependencies"].append({
                    "name": other, "source": CRATES_IO, "kind": None
                })
                with self.assertRaisesRegex(ValueError, f"forbidden dependency on {other}"):
                    check_layers(self.packages)
                layer["dependencies"].pop()

    def test_unknown_layer_fails(self):
        with self.assertRaisesRegex(ValueError, "renderer"):
            check_layers([*self.packages, {"name": "renderer", "dependencies": []}])

    def test_missing_layer_fails(self):
        for missing in self.packages:
            with self.subTest(missing=missing["name"]):
                with self.assertRaisesRegex(ValueError, missing["name"]):
                    check_layers([pkg for pkg in self.packages if pkg is not missing])


if __name__ == "__main__":
    unittest.main()
