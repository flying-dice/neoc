#!/usr/bin/env python3
"""A6 Hyper: assemble the sealed app's project from the Hyper release, then seal it with the production `neoc build`.

    python3 -I build.py project --out DIR --release neoc-hyper-X-x86_64-unknown-linux-gnu.tar.gz --sha256 HEX
    python3 -I build.py seal --project DIR/hyper-probe --neoc /path/to/neoc --out DIST --module-sha HEX

`project` checks the release's SHA-256 against the one you give (and its `.sha256` sidecar when present), reads its
manifest (name `hyper`, the Linux x86_64 target, this neoc's native ABI), and writes DIR/hyper-probe: `app/` plus the
library at native/hyper.so. DIR/project.json records every file's SHA-256 and the seal command. Nothing is executed
from the release and nothing is fetched.

`seal` runs `neoc build` twice into two new folders, requires identical bytes, and prints the archive's SHA-256.
The pin is an argument, not a constant: this repository does not know the artifact until it is released.
Standard library only.
"""
import argparse, hashlib, json, os, subprocess, sys, tarfile

HERE = os.path.dirname(os.path.abspath(__file__))
TARGET = "x86_64-unknown-linux-gnu"
ABI = "neoc-module/1 luau/740 mlua/0.12.2"
NATIVE = "native/hyper.so"


def die(message):
    raise SystemExit(message)


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def release_members(path):
    out = {}
    with tarfile.open(path, "r:*") as tar:
        for m in tar.getmembers():
            name = os.path.normpath(m.name).replace(os.sep, "/")
            if name.startswith(("/", "..")) or ".." in name.split("/") or not (m.isfile() or m.isdir()):
                die(f"{path}: unsafe or non-regular member {m.name!r}")
            if m.isfile():
                out[name.lstrip("./")] = tar.extractfile(m).read()
    return out


def write(root, name, data):
    full = os.path.join(root, *name.split("/"))
    os.makedirs(os.path.dirname(full), exist_ok=True)
    with open(full, "wb") as f:
        f.write(data)


def walk(root):
    out = {}
    for base, dirs, names in os.walk(root):
        dirs.sort()
        for n in names:
            full = os.path.join(base, n)
            out[os.path.relpath(full, root).replace(os.sep, "/")] = sha256_file(full)
    return dict(sorted(out.items()))


def project(a):
    got = sha256_file(a.release)
    if got != a.sha256.lower():
        die(f"release sha256 {got} is not the one given {a.sha256}")
    sidecar = a.release + ".sha256"
    if os.path.exists(sidecar) and open(sidecar).read().split()[0] != got:
        die(f"{sidecar} disagrees with the release")
    if os.path.exists(a.out) and os.listdir(a.out):
        die(f"{a.out} is not empty: give a new directory")
    files = release_members(a.release)
    manifest = json.loads(files["manifest.json"])
    if manifest.get("name") != "hyper" or manifest.get("target") != TARGET or manifest.get("abi") != a.abi:
        die(f"not the Hyper Linux release for ABI {a.abi}: {manifest}")
    library = files[manifest["library"]]
    if library[:4] != b"\x7fELF":
        die("the library is not an ELF file")
    proj = os.path.join(a.out, "hyper-probe")
    for name in os.listdir(os.path.join(HERE, "app")):
        with open(os.path.join(HERE, "app", name), "rb") as f:
            write(proj, name, f.read())
    write(proj, NATIVE, library)
    digests = walk(proj)
    info = {
        "release": {"asset": os.path.basename(a.release), "sha256": got, "manifest": manifest},
        "module_sha256": digests[NATIVE],
        "files": digests,
        "seal": f"python3 -I build.py seal --project {proj} --neoc <neoc> --out <DIST> --module-sha {digests[NATIVE]}",
    }
    with open(os.path.join(a.out, "project.json"), "w") as f:
        json.dump(info, f, indent=2, sort_keys=True)
        f.write("\n")
    print(f"project {proj}\nmodule  {digests[NATIVE]}\n{info['seal']}")


def seal(a):
    lib = os.path.join(a.project, *NATIVE.split("/"))
    if sha256_file(lib) != a.module_sha.lower():
        die("the project's library is not the module SHA-256 given")
    built = []
    for n in (1, 2):
        out = f"{a.out.rstrip('/')}-{n}"
        if os.path.exists(out):
            die(f"{out} exists: give a new --out")
        r = subprocess.run([a.neoc, "build", "--project", a.project, "--target", "linux_x64", "--out", out,
                            "--sha256", f"linux_x64:{NATIVE}={a.module_sha}"], capture_output=True, text=True)
        if r.returncode != 0:
            die(f"neoc build failed ({r.returncode}):\n{r.stdout}{r.stderr}")
        archives = [f for f in os.listdir(out) if f.endswith(".app.ntar")]
        if len(archives) != 1:
            die(f"expected one .app.ntar in {out}: {archives}")
        built.append(os.path.join(out, archives[0]))
    digests = [sha256_file(p) for p in built]
    if digests[0] != digests[1]:
        die(f"two builds of the same project differ: {digests}")
    print(f"app      {built[0]}\nsha256   {digests[0]}\nidentical bytes from two builds")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("project")
    p.add_argument("--out", required=True)
    p.add_argument("--release", required=True)
    p.add_argument("--sha256", required=True)
    p.add_argument("--abi", default=ABI)
    s = sub.add_parser("seal")
    s.add_argument("--project", required=True)
    s.add_argument("--neoc", required=True)
    s.add_argument("--out", required=True)
    s.add_argument("--module-sha", required=True)
    a = ap.parse_args()
    project(a) if a.cmd == "project" else seal(a)


if __name__ == "__main__":
    sys.exit(main())
