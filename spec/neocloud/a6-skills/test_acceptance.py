#!/usr/bin/env python3
"""Focused tests of acceptance.py's sealed-archive check (step 1): no node, standard library only.

    python3 -I test_acceptance.py

A synthetic sealed app (the shape `neoc build` writes: entries in byte order, one `ntar.json` label whose `files` hash
every other entry) must pass; each way a seal can differ from the ported tree must be refused with its cause.
"""
import copy, gzip, hashlib, importlib.util, io, json, os, sys, tarfile, tempfile, unittest

spec = importlib.util.spec_from_file_location("acceptance", os.path.join(os.path.dirname(os.path.abspath(__file__)), "acceptance.py"))
acc = importlib.util.module_from_spec(spec)
spec.loader.exec_module(acc)

DECLARED = ["@neocloud/http", "@neocloud/sql", "@neoc/json", "@neoc/unicode", "@neoc/yaml"]
FILES = {
    "main.luau": b'local yaml = require("@neoc/yaml")\n',
    "neocloud.json": json.dumps({"app": "skills", "apis": DECLARED, "resource_allowlist": ["kv://apps/registry"]}).encode(),
    "loom.config.luau": b"return {}\n",
    "public/index.html": b"<html></html>\n",
}


def digests(files):
    return {n: hashlib.sha256(d).hexdigest() for n, d in files.items()}


def label_for(files):
    return {"format": 1, "name": "skills", "version": "0.1.0-rc.1", "target": "linux_x64", "runtime": "0.3.0", "abi": acc.ABI,
            "entry": "main.luau", "allow": ["@neoc/yaml"], "builtins": {m: ["app"] for m in sorted(DECLARED)},
            "files": digests(files)}


def info_for(files):
    return {"expected_label": label_for(files), "tree_sha256": acc.tree_digest(digests(files)), "declared_modules": DECLARED}


def seal(directory, files, label=None, name="skills-0.1.0-rc.1-linux_x64.app.ntar", gz=False, order=None):
    label = label or label_for(files)
    entries = dict(files)
    entries["ntar.json"] = (json.dumps(label, indent=2) + "\n").encode()
    raw = io.BytesIO()
    with tarfile.open(fileobj=raw, mode="w", format=tarfile.USTAR_FORMAT) as tar:
        for n in order or sorted(entries):
            i = tarfile.TarInfo(n)
            i.size = len(entries[n])
            tar.addfile(i, io.BytesIO(entries[n]))
    data = gzip.compress(raw.getvalue(), mtime=0) if gz else raw.getvalue()
    path = os.path.join(directory, name + (".gz" if gz else ""))
    with open(path, "wb") as f:
        f.write(data)
    return path


class Sealed(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp(prefix="a6-test-")
        self.info = info_for(FILES)
        self.project = digests(FILES)

    def check(self, path, info=None, project=None):
        return acc.check_sealed(path, info or self.info, project or self.project)

    def refused(self, path, fragment, info=None, project=None):
        with self.assertRaises(acc.Fail) as ctx:
            self.check(path, info, project)
        self.assertIn(fragment, str(ctx.exception))

    def test_a_faithful_seal_passes_and_records_digests(self):
        got = self.check(seal(self.dir, FILES))
        self.assertEqual(got["files_checked"], 4)
        self.assertEqual(len(got["app_sha256"]), 64)
        self.assertEqual(got["label"]["allow"], ["@neoc/yaml"])

    def test_gzip_is_the_same_app(self):
        plain, packed = self.check(seal(self.dir, FILES)), self.check(seal(self.dir, FILES, gz=True))
        self.assertEqual(plain["tar_sha256"], packed["tar_sha256"])
        self.assertNotEqual(plain["app_sha256"], packed["app_sha256"])

    def test_a_package_or_bundle_is_not_a_seal(self):
        self.refused(seal(self.dir, FILES, name="skills.tar.gz"), "is an .app.ntar")

    def test_a_label_field_that_differs_is_refused(self):
        for field, value in (("target", "macos_arm64"), ("abi", "neoc-module/1 luau/741 mlua/0.12.2"), ("entry", "other.luau"),
                             ("allow", []), ("allow", ["serde_yaml"]), ("runtime", "0.4.0"), ("name", "hyper"), ("version", "9"),
                             ("builtins", {"@neoc/yaml": ["app"]})):
            label = label_for(FILES)
            label[field] = value
            with self.subTest(field=field, value=value):
                self.refused(seal(self.dir, FILES, label=label), f"label.{field}")

    def test_a_file_changed_after_sealing_is_refused(self):
        changed = dict(FILES, **{"main.luau": b'local yaml = require("@neoc/yaml") -- edited\n'})
        label = label_for(FILES)  # the label still hashes the ported bytes
        self.refused(seal(self.dir, changed, label=label), "main.luau's bytes match")

    def test_a_label_that_hashes_other_bytes_than_the_ported_tree_is_refused(self):
        changed = dict(FILES, **{"public/index.html": b"<html>changed</html>\n"})
        self.refused(seal(self.dir, changed), "label.files equals the ported tree")

    def test_a_dropped_neocloud_json_is_refused(self):
        dropped = {n: d for n, d in FILES.items() if n != "neocloud.json"}
        self.refused(seal(self.dir, dropped), "label.files equals the ported tree")

    def test_an_extra_entry_is_refused(self):
        self.refused(seal(self.dir, dict(FILES, **{"notes.txt": b"x"}), label=label_for(FILES)), "nothing else")

    def test_a_native_library_is_refused_even_when_labelled(self):
        files = dict(FILES, **{"native/serde_yaml.so": b"\x7fELF" + b"\0" * 12})
        label = label_for(files)
        info = copy.deepcopy(self.info)
        info["expected_label"] = label
        info["tree_sha256"] = acc.tree_digest(digests(files))
        self.refused(seal(self.dir, files, label=label), "no native library", info, digests(files))

    def test_a_disguised_library_is_refused_by_its_header(self):
        files = dict(FILES, **{"data.bin": b"\x7fELFxxxx"})
        label = label_for(files)
        info = copy.deepcopy(self.info)
        info["expected_label"], info["tree_sha256"] = label, acc.tree_digest(digests(files))
        self.refused(seal(self.dir, files, label=label), "no native library", info, digests(files))

    def test_a_project_folder_that_is_not_the_ported_tree_is_refused(self):
        self.refused(seal(self.dir, FILES), "project folder is the ported tree", project=dict(self.project, **{"extra": "0" * 64}))

    def test_entries_out_of_byte_order_are_refused(self):
        self.refused(seal(self.dir, FILES, order=["neocloud.json", "main.luau", "loom.config.luau", "public/index.html", "ntar.json"]),
                     "byte order")

    def test_resource_allowlist_must_survive(self):
        files = dict(FILES, **{"neocloud.json": json.dumps({"apis": DECLARED}).encode()})
        info = info_for(files)
        self.refused(seal(self.dir, files, label=info["expected_label"]), "resource_allowlist survives", info, digests(files))

    def test_an_alias_file_is_refused(self):
        files = dict(FILES, **{".luaurc": b'{"aliases":{"serde_yaml":"./native/serde_yaml"}}'})
        info = info_for(files)
        self.refused(seal(self.dir, files, label=info["expected_label"]), "no alias", info, digests(files))


if __name__ == "__main__":
    unittest.main(verbosity=2)
