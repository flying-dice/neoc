#!/usr/bin/env python3
"""A7 Containers + Docker provider: build the sealed app from the pinned release, a reviewable pair of patches, and Hyper.

    python3 -I port.py build --out DIR --containers containers-0.1.0-recipe-preview.1.tar.gz \
        --hyper neoc-hyper-0.1.0-x86_64-unknown-linux-gnu.tar.gz --hyper-sha HEX --neoc /path/to/neoc

Linux only (the Hyper release is x86_64 Linux, and the seal runs `neoc build`); needs GNU `patch`. Writes, in a new DIR:

  DIR/containers/    the project: the release's files, the two patches applied, sealed/{.luaurc,loom.config.luau}, native/hyper.so
  DIR/dist-1, dist-2 two `neoc build` outputs; their `.app.ntar` must be byte-identical
  DIR/port.json      every input and output digest, the patches' digests, the expected label, the seal command

Inputs, each verified before it is used (the pins are in this file or arguments, never fetched):
  Containers release   v0.1.0-recipe-preview.1, source commit efb0bf5176c5, asset sha256 bdef6149...337b5e (plan inventory)
  patches (apply in order, `patch -p2 --batch -F 0`: no fuzz, no silent accept)
    ../a7-collection/patches/containers.patch   the launcher registration (`kv://apps/registry`), unchanged, the A7 port's
    patches/containers-provider.patch           current module names, the Docker routes, the provider door (this slice)
  Hyper release        the SHA-256 you give; only its manifest check and `neoc-hyper.so` (as native/hyper.so) are used
"""
import argparse, hashlib, json, os, re, subprocess, sys, tarfile

HERE = os.path.dirname(os.path.abspath(__file__))
CONTAINERS_SHA256 = "bdef61491d53782b259871b781ee6f8de8c99bf5d75a4731badb602600337b5e"
CONTAINERS_SOURCE = "efb0bf5176c597fc69969fb9fa8d83ce3a1e54b0"
CONTAINERS_TAG = "v0.1.0-recipe-preview.1"
PATCHES = [os.path.join(HERE, "..", "a7-collection", "patches", "containers.patch"),
           os.path.join(HERE, "patches", "containers-provider.patch")]
TARGET, ABI, NATIVE = "x86_64-unknown-linux-gnu", "neoc-module/1 luau/740 mlua/0.12.2", "native/hyper.so"
RUNTIME = "0.3.0"
DECLARED = ["@neocloud/http", "@neocloud/sql", "@neocloud/env", "@neoc/hash", "@neoc/hex", "@neoc/hmac", "@neoc/tracing"]
FAMILIES = ("@neoc/", "@neocloud/", "@lute/", "@std/", "@batteries/")
REGISTRY = "kv://apps/registry"
UNMODIFIED = ["image_reference.luau", "public/app.css", "public/app.js", "public/index.html",
              "public/vendor/LICENSE", "public/vendor/framework7-bundle.min.css", "public/vendor/framework7-bundle.min.js"]


def need(cond, message):
    if not cond:
        raise SystemExit(message)


def sha256_bytes(data):
    return hashlib.sha256(data).hexdigest()


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def members(archive):
    """Regular files of a .tar.gz by name; absolute paths, `..`, links and devices are refused."""
    out = {}
    with tarfile.open(archive, "r:*") as tar:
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
    return sha256_bytes("".join(f"{n}\0{d}\n" for n, d in sorted(files.items())).encode())


def hyper_library(release, release_sha):
    """The library and nothing else from the Hyper release, after its SHA-256 and manifest check out."""
    got = sha256_file(release)
    need(got == release_sha.lower(), f"Hyper release sha256 {got} is not the one given {release_sha}")
    sidecar = release + ".sha256"
    if os.path.exists(sidecar):
        need(open(sidecar).read().split()[0] == got, f"{sidecar} disagrees with the release")
    files = members(release)
    manifest = json.loads(files["manifest.json"])
    need(manifest.get("name") == "hyper" and manifest.get("target") == TARGET and manifest.get("abi") == ABI,
         f"not the Hyper Linux release for ABI {ABI}: {manifest}")
    library = files[manifest["library"]]
    need(library[:4] == b"\x7fELF", "the Hyper library is not an ELF file")
    return library, manifest, got


def builtins_of(luau):
    return sorted({n for n in re.findall(r'require\(\s*"([^"]+)"\s*\)', luau) if n.startswith(FAMILIES)})


def apply_patches(project):
    """Both patches in order, with no fuzz; GNU patch's version is recorded."""
    version = subprocess.run(["patch", "--version"], capture_output=True, text=True).stdout.splitlines()[0]
    for patch in PATCHES:
        r = subprocess.run(["patch", "-p2", "--batch", "-F", "0", "-s", "--no-backup-if-mismatch", "-d", project, "-i", patch],
                           capture_output=True, text=True)
        need(r.returncode == 0, f"patch {os.path.basename(patch)} failed:\n{r.stdout}{r.stderr}")
    return version


def seal(project, neoc, out):
    built = []
    for n in (1, 2):
        dist = os.path.join(out, f"dist-{n}")
        need(not os.path.exists(dist), f"{dist} exists: give a new --out")
        r = subprocess.run([neoc, "build", "--project", project, "--target", "linux_x64", "--out", dist,
                            "--sha256", f"linux_x64:{NATIVE}={sha256_file(os.path.join(project, *NATIVE.split('/')))}"],
                           capture_output=True, text=True)
        need(r.returncode == 0, f"neoc build failed ({r.returncode}):\n{r.stdout}{r.stderr}")
        archives = [f for f in os.listdir(dist) if f.endswith(".app.ntar")]
        need(len(archives) == 1, f"expected one .app.ntar in {dist}: {archives}")
        built.append(os.path.join(dist, archives[0]))
    digests = [sha256_file(p) for p in built]
    need(digests[0] == digests[1], f"two builds of the same project differ: {digests}")
    return built[0], digests[0]


def build(out, containers, hyper, hyper_sha, neoc):
    need(not os.path.exists(out) or not os.listdir(out), f"{out} is not empty: give a new directory")
    got = sha256_file(containers)
    need(got == CONTAINERS_SHA256, f"Containers release: sha256 {got} does not match the pin {CONTAINERS_SHA256}")
    sidecar = containers + ".sha256"
    if os.path.exists(sidecar):
        need(open(sidecar).read().split()[0] == got, f"{sidecar} does not list {got}")
    os.makedirs(out, exist_ok=True)
    original = members(containers)
    need("main.luau" in original and "neocloud.json" in original, "Containers release: main.luau or neocloud.json missing")
    need(not any(n.endswith((".so", ".dylib", ".dll")) for n in original), "Containers release carries a native library")
    original_digests = {n: sha256_bytes(d) for n, d in original.items()}
    library, manifest, hyper_release_sha = hyper_library(hyper, hyper_sha)

    project = os.path.join(out, "containers")
    write_tree(project, original)
    patch_version = apply_patches(project)
    sealed = {n: open(os.path.join(HERE, "sealed", n), "rb").read() for n in (".luaurc", "loom.config.luau")}
    write_tree(project, sealed)
    write_tree(project, {NATIVE: library})

    digests = {n: sha256_file(p) for n, p in sorted(walk(project).items())}
    manifest_json = json.load(open(os.path.join(project, "neocloud.json"), encoding="utf-8"))
    need(manifest_json.get("apis") == DECLARED, f"neocloud.json apis are not the expected seven: {manifest_json.get('apis')}")
    need(manifest_json.get("resource_allowlist") == [REGISTRY], f"resource_allowlist changed: {manifest_json.get('resource_allowlist')}")
    main = open(os.path.join(project, "main.luau"), encoding="utf-8").read()
    need(not re.search(r'require\(\s*"(vnd|lib|neocloud|std):', main), "main.luau still requires a legacy module name")
    need(builtins_of(main) == sorted(DECLARED), f"main.luau requires {builtins_of(main)}, not the declared modules")
    need('pcall(require, "@hyper")' in main and 'require("kv://apps/registry")' in main, "main.luau lost the hyper door or the registration")
    need(all(original_digests[n] == digests[n] for n in UNMODIFIED), "an unmodified file differs from the release")
    changed = sorted(n for n in digests if n in original_digests and original_digests[n] != digests[n])
    need(changed == ["main.luau", "neocloud.json"], f"patches changed {changed}, expected main.luau and neocloud.json only")

    app, app_sha = seal(project, neoc, out)
    info = {
        "containers_release": {"tag": CONTAINERS_TAG, "source": CONTAINERS_SOURCE, "asset": os.path.basename(containers), "sha256": got},
        "hyper_release": {"asset": os.path.basename(hyper), "sha256": hyper_release_sha, "manifest": manifest},
        "patches": [{"file": os.path.relpath(p, os.path.join(HERE, "..")).replace(os.sep, "/"), "sha256": sha256_file(p)} for p in PATCHES],
        "patch_tool": patch_version,
        "changed_from_release": changed,
        "added": sorted(n for n in digests if n not in original_digests),
        "unchanged_from_release": sorted(n for n in digests if original_digests.get(n) == digests[n]),
        "declared_modules": DECLARED,
        "native": {"path": NATIVE, "sha256": digests[NATIVE]},
        "tree_sha256": tree_digest(digests),
        "files": digests,
        "app": app,
        "app_sha256": app_sha,
        "seal": f"neoc build --project {project} --target linux_x64 --out <DIST> --sha256 linux_x64:{NATIVE}={digests[NATIVE]}",
    }
    with open(os.path.join(out, "port.json"), "w") as f:
        json.dump(info, f, indent=2, sort_keys=True)
        f.write("\n")
    print(f"project   {project}\ntree      {info['tree_sha256']}\nchanged   {changed}\nadded     {info['added']}")
    print(f"app       {app}\nsha256    {app_sha}\nidentical bytes from two builds")
    return info


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("command", choices=["build"])
    ap.add_argument("--out", required=True)
    ap.add_argument("--containers", required=True)
    ap.add_argument("--hyper", required=True)
    ap.add_argument("--hyper-sha", required=True)
    ap.add_argument("--neoc", required=True)
    a = ap.parse_args()
    build(a.out, a.containers, a.hyper, a.hyper_sha, a.neoc)
    return 0


if __name__ == "__main__":
    sys.exit(main())
