#!/usr/bin/env python3
"""A6 Skills source port: the pinned original release, plus a reviewable patch, plus the project manifest `neoc build` reads.

    python3 -I port.py build --out DIR --skills skills-0.1.0-rc.1.tar.gz

`build` verifies the release against the SHA-256 pinned below, extracts it into a new directory under DIR (a reader that
refuses absolute paths, `..`, links and devices), applies `patches/skills.patch` and adds `loom.config.luau`. The project
is DIR/skills. DIR/port.json records every file's SHA-256 and the `ntar.json` label a faithful seal of that tree must
carry (`expected_label`): `acceptance.py` checks the sealed archive against it.

The port changes the release in exactly two files and adds one:
  main.luau       the five `require` lines: neocloud:http|sql -> @neocloud/http|sql, lib:json|unicode -> @neoc/json|unicode,
                  vnd:serde_yaml -> @neoc/yaml (YAML is a built-in battery: no native library, no alias, no vendored module)
  neocloud.json   the same five names in `apis`; `resource_allowlist` (kv://apps/registry), name, version, description kept
  loom.config.luau (added)  package skills 0.1.0-rc.1; neoc runtime 0.3.0, entry main.luau, allow { "@neoc/yaml" }, linux_x64
Every other file, `public/` included, is the release's bytes. Handler code is untouched: the two uses of the module,
`yaml.encode({ description = description })` and `yaml.decode_string(front)`, are the pinned module's signatures.

Standard library only (and `patch`). Output is a function of the inputs: same inputs, same tree, same port.json.
"""
import argparse, hashlib, json, os, re, subprocess, sys, tarfile

HERE = os.path.dirname(os.path.abspath(__file__))
SKILLS_SHA256 = "48561b28b1553db1a97c95e3252806542a226ff87856614ade2e56309c147335"  # neocloud-skills v0.1.0-rc.1
RUNTIME = "0.3.0"
ABI = "neoc-module/1 luau/740 mlua/0.12.2"  # neoc 0.3.0's native ABI, which a seal writes into every label
TARGET = "linux_x64"
ALLOW = ["@neoc/yaml"]  # the explicit built-in grant
DECLARED = ["@neocloud/http", "@neocloud/sql", "@neoc/json", "@neoc/unicode", "@neoc/yaml"]  # neocloud.json `apis`
FAMILIES = ("@neoc/", "@neocloud/", "@lute/", "@std/", "@batteries/")
REGISTRY = "kv://apps/registry"

LOOM = f'''return {{
	package = {{ name = "skills", version = "0.1.0-rc.1" }},
	neoc = {{
		runtime = "{RUNTIME}",
		entry = "main.luau",
		allow = {{ "@neoc/yaml" }},
		targets = {{ "{TARGET}" }},
	}},
}}
'''


def need(cond, message):
    if not cond:
        raise SystemExit(message)


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def members(archive):
    out = {}
    with tarfile.open(archive, "r:gz") as tar:
        for m in tar.getmembers():
            name = os.path.normpath(m.name).replace(os.sep, "/")
            need(not (name.startswith(("/", "..")) or ".." in name.split("/") or os.path.isabs(name)),
                 f"{archive}: unsafe member {m.name!r}")
            need(m.isfile() or m.isdir(), f"{archive}: refusing non-regular member {m.name!r}")
            if m.isfile():
                out[name] = tar.extractfile(m).read()
    return out


def write_tree(root, files):
    for name, data in sorted(files.items()):
        path = os.path.join(root, *name.split("/"))
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "wb") as f:
            f.write(data)


def walk(root):
    out = {}
    for base, dirs, names in os.walk(root):
        dirs.sort()
        for n in names:
            full = os.path.join(base, n)
            out[os.path.relpath(full, root).replace(os.sep, "/")] = full
    return out


def tree_digest(files):
    return hashlib.sha256("".join(f"{n}\0{d}\n" for n, d in sorted(files.items())).encode()).hexdigest()


def builtins_of(luau):
    """The built-in modules the Luau requires by literal name, each with its requirers (this app: `app`)."""
    found = {}
    for name in re.findall(r'require\(\s*"([^"]+)"\s*\)', luau):
        if name.startswith(FAMILIES):
            found[name] = ["app"]
    return dict(sorted(found.items()))


def build(out, skills):
    need(not os.path.exists(out) or not os.listdir(out), f"{out} is not empty: give a new directory")
    got = sha256_file(skills)
    need(got == SKILLS_SHA256, f"Skills release: sha256 {got} does not match the pin {SKILLS_SHA256}")
    sidecar = skills + ".sha256"
    if os.path.exists(sidecar):
        need(open(sidecar).read().split()[0] == got, f"{sidecar} does not list {got}")
    os.makedirs(out, exist_ok=True)

    original = members(skills)
    need("main.luau" in original and "neocloud.json" in original, "Skills release: main.luau or neocloud.json missing")
    need(not any(n.endswith((".so", ".dylib", ".dll")) for n in original), "Skills release carries a native library")
    original_digests = {n: hashlib.sha256(d).hexdigest() for n, d in original.items()}
    project = os.path.join(out, "skills")
    write_tree(project, original)
    # patch -p2: the patch names a/skills/<file>
    patch = os.path.join(HERE, "patches", "skills.patch")
    r = subprocess.run(["patch", "-p2", "-s", "--no-backup-if-mismatch", "-d", project, "-i", patch],
                       capture_output=True, text=True)
    need(r.returncode == 0, f"patch failed:\n{r.stdout}{r.stderr}")
    write_tree(project, {"loom.config.luau": LOOM.encode()})

    paths = walk(project)
    digests = {n: sha256_file(p) for n, p in sorted(paths.items())}
    manifest = json.load(open(paths["neocloud.json"], encoding="utf-8"))
    need(manifest.get("apis") == DECLARED, f"neocloud.json apis are not the expected five: {manifest.get('apis')}")
    need(manifest.get("resource_allowlist") == [REGISTRY], f"resource_allowlist changed: {manifest.get('resource_allowlist')}")
    main = open(paths["main.luau"], encoding="utf-8").read()
    need(not re.search(r'require\(\s*"(vnd|lib|neocloud|std):', main), "main.luau still requires a legacy module name")
    need('require("@neoc/yaml")' in main and "yaml.encode(" in main and "yaml.decode_string(" in main,
         "main.luau does not use @neoc/yaml's encode and decode_string")
    builtins = builtins_of(main)
    need(sorted(builtins) == sorted(DECLARED), f"main.luau requires {sorted(builtins)}, not the declared modules")
    label = {
        "format": 1, "name": "skills", "version": "0.1.0-rc.1", "target": TARGET, "runtime": RUNTIME, "abi": ABI,
        "entry": "main.luau", "allow": sorted(ALLOW), "builtins": builtins, "files": digests,
    }
    info = {
        "skills_release": {"tag": "v0.1.0-rc.1", "asset": os.path.basename(skills), "sha256": got},
        "patch": {"file": "patches/skills.patch", "sha256": sha256_file(patch)},
        "changed_from_release": sorted(n for n in digests if n in original_digests and original_digests[n] != digests[n]),
        "added": sorted(n for n in digests if n not in original_digests),
        "unchanged_from_release": sorted(n for n in digests if original_digests.get(n) == digests[n]),
        "preserved": {"resource_allowlist": [REGISTRY], "name": manifest["name"], "version": manifest["version"],
                      "description": manifest["description"]},
        "declared_modules": DECLARED,
        "tree_sha256": tree_digest(digests),
        "files": digests,
        "expected_label": label,
        "seal": f"neoc build --project <OUT>/skills --target {TARGET} --out <DIST>",
    }
    with open(os.path.join(out, "port.json"), "w") as f:
        json.dump(info, f, indent=2, sort_keys=True)
        f.write("\n")
    print(f"project   {project}\ntree      {info['tree_sha256']}\nchanged   {info['changed_from_release']}\nadded     {info['added']}")
    print(f"seal with {info['seal'].replace('<OUT>/skills', project)}")
    return info


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("command", choices=["build"])
    ap.add_argument("--out", required=True)
    ap.add_argument("--skills", required=True)
    a = ap.parse_args()
    build(a.out, a.skills)
    return 0


if __name__ == "__main__":
    sys.exit(main())
