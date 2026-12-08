#!/usr/bin/env python3
"""Proof of concept of decision 041 (NEOC-748): packages, native packages and one .app.ntar per target.

Not product code: it stands in for neoc subcommands so the workflow can be run end to end before it is built.

  release REPO --name N [--binary T=PATH]...   author: check binaries, publish the package artifact and binaries
  release-from REPO --name N --github O/R      author: a native package from a module's existing GitHub release
  link [PROJECT]                               after `lute pkg install`: .luaurc aliases + this machine's binaries
  build [PROJECT] [--target T]... [--compress gz]   the only gate: one sealed .app.ntar per target
  run FILE [--host neoc|neocloud] [--yes]      the one shared check, ask once for grants, unpack once, run
  inspect FILE                                 print an .app.ntar's manifest
"""
import argparse, gzip, hashlib, io, json, os, platform, re, subprocess, sys, tarfile, urllib.request, zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import luautable  # noqa: E402

POC = Path(__file__).resolve().parent.parent
CACHE = POC / ".cache"
FORGE = POC / "forge"
FORGE_URL = os.environ.get("FORGE_URL", "http://127.0.0.1:8765")

# The native ABI each NeoC release was built with (each release publishes it as neoc-module-abi.txt).
RUNTIME_ABI = {"0.3.0": "neoc-module/1 luau/740 mlua/0.12.2"}

LINUX_BASE = {"libc.so.6", "libm.so.6", "libgcc_s.so.1", "libpthread.so.0", "libdl.so.2", "librt.so.1"}
TARGETS = {
    "linux_x64": {"ext": "so", "format": "elf", "arch": "x64", "triple": "x86_64-unknown-linux-gnu",
                  "base": LINUX_BASE | {"ld-linux-x86-64.so.2"}},
    "linux_arm64": {"ext": "so", "format": "elf", "arch": "arm64", "triple": "aarch64-unknown-linux-gnu",
                    "base": LINUX_BASE | {"ld-linux-aarch64.so.1"}},
    "macos_arm64": {"ext": "dylib", "format": "macho", "arch": "arm64", "triple": "aarch64-apple-darwin",
                    "base": None},  # POC: the Mach-O load-command check is not written
    "windows_x64": {"ext": "dll", "format": "pe", "arch": "x64", "triple": "x86_64-pc-windows-msvc",
                    "base": None, "native": False},  # decision 009: no native modules on Windows
}
BY_TRIPLE = {t["triple"]: name for name, t in TARGETS.items()}

# Built-in module families and the runtimes that provide them. There is no host flag: an app needs what it requires.
PROVIDES = {"neoc": ("@neoc/", "@lute/", "@std/"), "neocloud": ("@neoc/", "@lute/", "@std/", "@neocloud/")}
BUILTIN = ("@neoc/", "@lute/", "@std/", "@neocloud/")
DEPRECATED = set(filter(None, os.environ.get("NEOC_DEPRECATED", "").split(",")))

REQUIRE = re.compile(r'''require\s*\(?\s*["']([^"']+)["']''')
NOT_SHIPPED = {"tests", "test", "bench", "benches", "features", "examples", "native", "target", "src"}


class Refused(Exception):
    pass


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def fetch(url):
    with urllib.request.urlopen(url) as r:
        return r.read()


def host_target():
    os_ = {"Linux": "linux", "Darwin": "macos", "Windows": "windows"}[platform.system()]
    arch = {"x86_64": "x64", "AMD64": "x64", "aarch64": "arm64", "arm64": "arm64"}[platform.machine()]
    return f"{os_}_{arch}"


def to_luau(v, ind=0):
    pad = "\t" * ind
    if isinstance(v, dict):
        if not v:
            return "{}"
        return "{\n" + ",\n".join(f"{pad}\t{k} = {to_luau(x, ind + 1)}" for k, x in v.items()) + f",\n{pad}}}"
    if isinstance(v, list):
        return "{ " + ", ".join(to_luau(x) for x in v) + " }"
    return json.dumps(v)


# ---------------------------------------------------------------- native binaries

def binary_format(data):
    if data[:4] == b"\x7fELF":
        return "elf"
    if data[:4] in (b"\xcf\xfa\xed\xfe", b"\xca\xfe\xba\xbe"):
        return "macho"
    return "pe" if data[:2] == b"MZ" else "unknown"


def binary_arch(data):
    """The machine a library was built for: ELF's e_machine, or a thin 64-bit Mach-O's cputype."""
    if data[:4] == b"\x7fELF":
        return {0x3E: "x64", 0xB7: "arm64"}.get(int.from_bytes(data[18:20], "little"), "other")
    if data[:4] == b"\xcf\xfa\xed\xfe":
        return {0x01000007: "x64", 0x0100000C: "arm64"}.get(int.from_bytes(data[4:8], "little"), "other")
    return "other"  # a fat Mach-O or anything else: refused, a target takes one architecture


def abi_of(data):
    m = re.search(rb"neoc-module/\d+ luau/\d+ mlua/[0-9.]+", data)
    return m.group(0).decode() if m else None


def elf_needed(data):
    tmp = CACHE / "needed.bin"
    tmp.parent.mkdir(parents=True, exist_ok=True)
    tmp.write_bytes(data)
    out = subprocess.run(["readelf", "-d", str(tmp)], capture_output=True, text=True, check=True).stdout
    return re.findall(r"\(NEEDED\)\s+Shared library: \[([^\]]+)\]", out)


def library_of(artifact, url):
    """A published binary is either the library itself or a module release archive (.tar.gz) holding the library and
    a manifest.json that names it, as NeoC's native-module-release workflow writes them."""
    if not url.endswith(".tar.gz"):
        return artifact
    with tarfile.open(fileobj=io.BytesIO(artifact)) as tar:
        manifest = json.load(tar.extractfile("manifest.json"))
        return tar.extractfile(manifest["library"]).read()


def binary_problem(target, lib):
    spec = TARGETS[target]
    if spec.get("native") is False:
        return "native modules are not supported on Windows (decision 009)"
    if binary_format(lib) != spec["format"]:
        return f"binary is {binary_format(lib)}, {target} needs {spec['format']}"
    if binary_arch(lib) != spec["arch"]:
        return f"binary is built for {binary_arch(lib)}, {target} needs {spec['arch']}"
    if abi_of(lib) is None:
        return "binary carries no neoc module ABI (is it built on neoc-module?)"
    if spec["base"] is not None and (extra := [l for l in elf_needed(lib) if l not in spec["base"]]):
        return f"not self-contained, links {', '.join(extra)}"
    return None


# ---------------------------------------------------------------- packages (author side)

def shipped(pkg_dir: Path):
    """The files of a package that users get: its Luau, its types and its manifest. POC rule; a real package would
    list what it ships."""
    for f in sorted(pkg_dir.rglob("*")):
        rel = f.relative_to(pkg_dir)
        if f.is_file() and f.suffix == ".luau" and not NOT_SHIPPED.intersection(rel.parts[:-1]) and ".git" not in rel.parts:
            yield rel, f


def write_package(repo: Path, owner, name, manifest, extra=None):
    """The package artifact: <forge>/artifacts/<owner>/<name>/archive/<rev>.zip, the layout Lute 1.0.0's Loom fetches
    (`{source}/archive/{rev}.zip`). It holds only what ships, with the filled-in manifest."""
    rev = f"v{manifest['package']['version']}"
    archive = FORGE / "artifacts" / owner / name / "archive"
    archive.mkdir(parents=True, exist_ok=True)
    top = f"{name}-{manifest['package']['version']}"
    with zipfile.ZipFile(archive / f"{rev}.zip", "w") as z:
        z.writestr(f"{top}/loom.config.luau", "return " + to_luau(manifest) + "\n")
        for rel, f in shipped(repo):
            if rel.name != "loom.config.luau":
                z.write(f, f"{top}/{rel}")
        for rel, data in (extra or {}).items():
            z.writestr(f"{top}/{rel}", data)
    files = ["loom.config.luau"] + [str(r) for r, _ in shipped(repo) if r.name != "loom.config.luau"] + list(extra or {})
    print(f"released {owner}/{name}@{rev}: {', '.join(files)}")
    print(f'  depend on it with: source = "{FORGE_URL}/artifacts/{owner}/{name}", rev = "{rev}"')


def cmd_release(args):
    repo = Path(args.repo).resolve()
    manifest = luautable.load_file(repo / "loom.config.luau")
    if args.version:
        manifest["package"]["version"] = args.version
    rev = f"v{manifest['package']['version']}"
    if "native" in manifest:
        native = manifest["native"]
        assets = FORGE / "artifacts" / args.owner / args.name / rev
        assets.mkdir(parents=True, exist_ok=True)
        binaries, problems, abis = {}, [], set()
        for item in args.binary or []:
            target, path = item.split("=", 1)
            lib = Path(path).read_bytes()
            if (problem := binary_problem(target, lib)) and not args.unchecked:
                problems.append(f"{target}: {problem}")
                continue
            asset = f"{native['module']}-{target}.{TARGETS[target]['ext']}"
            (assets / asset).write_bytes(lib)
            binaries[target] = {"url": f"{FORGE_URL}/artifacts/{args.owner}/{args.name}/{rev}/{asset}", "sha256": sha256(lib)}
            abis.add(abi_of(lib))
        if problems:
            raise Refused("not releasing:\n  - " + "\n  - ".join(problems))
        if len(abis) > 1:
            raise Refused(f"binaries were built for different ABIs: {sorted(abis)}")
        manifest["native"] = {**native, "abi": abis.pop() if abis else None, "binaries": binaries}
    write_package(repo, args.owner, args.name, manifest)


def cmd_release_from(args):
    """A native package from a module's existing GitHub release (NeoC's native-module-release workflow output):
    one <name>-<version>-<triple>.tar.gz per target, each with a .sha256 beside it."""
    repo = Path(args.repo).resolve()
    manifest = luautable.load_file(repo / "loom.config.luau")
    native, version = manifest["native"], manifest["package"]["version"]
    base = f"https://github.com/{args.github}/releases/download/v{version}"
    binaries, abis, types = {}, set(), {}
    for target, spec in TARGETS.items():
        if spec.get("native") is False:
            continue
        url = f"{base}/neoc-{native['module']}-{version}-{spec['triple']}.tar.gz"
        try:
            published = fetch(url + ".sha256").decode().split()[0]
        except Exception:
            print(f"  {target}: not in the release")
            continue
        artifact = fetch(url)
        if sha256(artifact) != published:
            raise Refused(f"{target}: {url} does not match its published .sha256")
        lib = library_of(artifact, url)
        if problem := binary_problem(target, lib):
            raise Refused(f"{target}: {problem}")
        binaries[target] = {"url": url, "sha256": published}
        abis.add(abi_of(lib))
        with tarfile.open(fileobj=io.BytesIO(artifact)) as tar:  # the types travel in every target's archive
            path = json.load(tar.extractfile("manifest.json")).get("types")
            if path and not types:
                types[path] = tar.extractfile(path).read()
        print(f"  {target}: {url.rsplit('/', 1)[1]}")
    if len(abis) != 1:
        raise Refused(f"expected one ABI across the release, got {sorted(abis)}")
    manifest["native"] = {**native, "abi": abis.pop(), "binaries": binaries}
    write_package(repo, args.owner, args.name, manifest, types)


# ---------------------------------------------------------------- the project (developer side)

def project(root: Path):
    manifest = luautable.load_file(root / "loom.config.luau")
    if not (root / "loom.lock.luau").exists():
        raise Refused("no loom.lock.luau: run `lute pkg install` first")
    lock = luautable.load_file(root / "loom.lock.luau")
    packages = {}
    for key, entry in lock["dependencies"].items():
        pkg_dir = root / entry["installPath"]
        packages[key] = {**entry, "dir": pkg_dir, "manifest": luautable.load_file(pkg_dir / "loom.config.luau")}
    return manifest, packages


def natives(packages):
    return {k: p for k, p in packages.items() if "native" in p["manifest"]}


# The resolved layout, the same in development (under DEV) and in an archive (under Packages):
#
#   <base>/<key>/.luaurc          that package's aliases, from Loom's dependency edges for it
#   <base>/<key>/<name>/...       the package (its init.luau, its other Luau, its types, native/<module>.<ext>)
#
# Luau looks up an init.luau's aliases from the folder above the package, and its other files' from the package's
# folder upwards, so the one .luaurc at <base>/<key> serves every file of that package and no two packages share one.
DEV = ".neoc/deps"


def target_of(p, path):
    """What an alias to package p points at: its folder (its init.luau), or, for a native package with no Luau of its
    own, its binary (no extension)."""
    native = p["manifest"].get("native")
    if native and not (p["dir"] / "init.luau").exists():
        return f"{path}/native/{native['module']}"
    return path


def root_aliases(manifest, packages, base):
    """The app's own dependency aliases, as its loom.config.luau names them (an alias may differ from the package's
    name), each pointing at the package Loom installed for it."""
    out = {}
    for alias, spec in manifest["package"].get("dependencies", {}).items():
        key = f"{spec.get('name', alias)}@{spec['rev']}"
        out[alias] = target_of(packages[key], f"./{base}/{key}/{packages[key]['name']}")
    return out


def package_aliases(key, packages):
    """One package's aliases, for <base>/<key>/.luaurc: each dependency under the alias that package chose (Loom's
    edges), and its own binary under native.alias."""
    p, out = packages[key], {}
    for alias, dep in p.get("dependencies", {}).items():
        out[alias] = target_of(packages[dep], f"../{dep}/{packages[dep]['name']}")
    native = p["manifest"].get("native")
    if native and (p["dir"] / "init.luau").exists():
        out[native["alias"]] = f"./{p['name']}/native/{native['module']}"
    return out


def layout(packages, base, libs, ext):
    """Every file of the resolved layout under base: each package's shipped files, its binary and its .luaurc."""
    files = {}
    for key, p in sorted(packages.items()):
        for rel, f in shipped(p["dir"]):
            files[f"{base}/{key}/{p['name']}/{rel}"] = f.read_bytes()
        if key in libs:
            files[f"{base}/{key}/{p['name']}/native/{p['manifest']['native']['module']}.{ext}"] = libs[key]
        if mine := package_aliases(key, packages):
            files[f"{base}/{key}/.luaurc"] = (json.dumps({"aliases": mine}, indent=2) + "\n").encode()
    return files


def luaurc(root: Path, generated):
    """The project's .luaurc with the package aliases set and the developer's own aliases kept. Which keys were
    generated is remembered in neoc.lock.json, since .luaurc allows no keys of its own."""
    path, lock = root / ".luaurc", root / "neoc.lock.json"
    existing = json.loads(path.read_text()) if path.exists() else {}
    mine = set(json.loads(lock.read_text()).get("aliases", [])) if lock.exists() else set()
    kept = {k: v for k, v in existing.get("aliases", {}).items() if k not in mine and k not in generated}
    return {**existing, "aliases": {**kept, **generated}}


def cmd_link(args):
    root = Path(args.project).resolve()
    manifest, packages = project(root)
    target, pins, libs = host_target(), {}, {}
    for key, p in natives(packages).items():
        n = p["manifest"]["native"]
        pins[key] = {"module": n["module"], "abi": n["abi"], "binaries": n["binaries"]}
        b = n["binaries"].get(target)
        if b is None:
            raise Refused(f"{key} has no binary for this machine ({target})")
        artifact = fetch(b["url"])
        if sha256(artifact) != b["sha256"]:
            raise Refused(f"{key}: binary for {target} does not match its pinned checksum")
        libs[key] = library_of(artifact, b["url"])
        print(f"linked {key}: {n['module']} for {target}")
    dev = root / DEV
    if dev.exists():
        import shutil
        shutil.rmtree(dev)
    for rel, data in layout(packages, DEV, libs, TARGETS[target]["ext"]).items():
        (root / rel).parent.mkdir(parents=True, exist_ok=True)
        (root / rel).write_bytes(data)
    generated = root_aliases(manifest, packages, DEV)
    (root / ".luaurc").write_text(json.dumps(luaurc(root, generated), indent=2) + "\n")
    doc = {"version": 1, "natives": pins, "aliases": sorted(generated)}
    (root / "neoc.lock.json").write_text(json.dumps(doc, indent=2, sort_keys=True) + "\n")
    print(f"wrote {DEV}/ (each package with its own .luaurc), .luaurc ({len(generated)} alias(es)) and neoc.lock.json")


def scan_builtins(root: Path, packages):
    used = {}
    sources = [("app", f) for f in root.rglob("*.luau")
               if not {"Packages", ".neoc", "dist"}.intersection(f.relative_to(root).parts) and f.name != "loom.config.luau"]
    for key, p in packages.items():
        sources += [(key, f) for _, f in shipped(p["dir"]) if f.name != "loom.config.luau"]
    for who, f in sources:
        for name in REQUIRE.findall(f.read_text()):
            if name.startswith(BUILTIN):
                used.setdefault(name, set()).add(who)
    return {k: sorted(v) for k, v in sorted(used.items())}


def build_one(root, manifest, packages, pins, target, compress):
    if target not in TARGETS:
        raise Refused(f"unknown target {target}")
    neoc, spec = manifest["neoc"], TARGETS[target]
    runtime_abi = RUNTIME_ABI[neoc["runtime"]]
    problems, libs = [], {}
    for key, p in sorted(natives(packages).items()):
        if spec.get("native") is False:
            problems.append(f"{key}: native modules are not supported on Windows (decision 009)")
            continue
        pin = pins.get(key, {}).get("binaries", {}).get(target)
        if pin is None:
            have = ", ".join(sorted(pins.get(key, {}).get("binaries", {}))) or "none"
            problems.append(f"{key} has no binary for {target} (it has: {have})")
            continue
        artifact = fetch(pin["url"])
        if sha256(artifact) != pin["sha256"]:
            problems.append(f"{key} {target}: checksum does not match neoc.lock.json")
            continue
        lib = library_of(artifact, pin["url"])
        if problem := binary_problem(target, lib):
            problems.append(f"{key} {target}: {problem}")
        elif abi_of(lib) != runtime_abi:
            problems.append(f"{key} {target}: built for {abi_of(lib)!r}, NeoC {neoc['runtime']} is {runtime_abi!r}")
        else:
            libs[key] = lib
    if problems:
        raise Refused("not writing an app for " + target + ":\n  - " + "\n  - ".join(problems))

    builtins = scan_builtins(root, packages)
    for name, users in builtins.items():
        if name in DEPRECATED:
            print(f"  warning: {name} is deprecated; used by {', '.join(users)}", file=sys.stderr)

    files = {}
    skip = {"Packages", ".neoc", "loom.lock.luau", ".luaurc", "neoc.lock.json", "dist"}
    for f in sorted(root.rglob("*")):
        rel = f.relative_to(root)
        if f.is_file() and rel.parts[0] not in skip and not rel.name.startswith("."):
            files[str(rel)] = f.read_bytes()
    files.update(layout(packages, "Packages", libs, spec["ext"]))
    files[".luaurc"] = (json.dumps({"aliases": luaurc(root, root_aliases(manifest, packages, "Packages"))["aliases"]}, indent=2) + "\n").encode()
    label = {
        "format": 1,
        "name": manifest["package"]["name"],
        "version": manifest["package"]["version"],
        "target": target,
        "runtime": neoc["runtime"],
        "abi": runtime_abi,
        "entry": neoc["entry"],
        "allow": neoc.get("allow", []),
        "builtins": builtins,
        "files": {k: sha256(v) for k, v in sorted(files.items())},
    }
    files["ntar.json"] = (json.dumps(label, indent=2) + "\n").encode()

    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w", format=tarfile.PAX_FORMAT) as tar:  # the .ntar: an uncompressed tar
        for name in sorted(files):
            info = tarfile.TarInfo(name)
            info.size, info.mtime, info.mode, info.uid, info.gid = len(files[name]), 0, 0o644, 0, 0
            tar.addfile(info, io.BytesIO(files[name]))
    data, name = buf.getvalue(), f"{label['name']}-{label['version']}-{target}.app.ntar"
    if compress == "gz":
        data, name = gzip.compress(data, mtime=0), name + ".gz"
    out = root / "dist" / name
    out.parent.mkdir(exist_ok=True)
    out.write_bytes(data)
    return out


def cmd_build(args):
    root = Path(args.project).resolve()
    manifest, packages = project(root)
    pins_path = root / "neoc.lock.json"
    pins = json.loads(pins_path.read_text())["natives"] if pins_path.exists() else {}
    if missing := [k for k in natives(packages) if k not in pins]:
        raise Refused(f"neoc.lock.json does not pin {', '.join(missing)}: run link")
    failed = False
    for target in args.target or manifest["neoc"]["targets"]:
        try:
            out = build_one(root, manifest, packages, pins, target, args.compress)
            print(f"[{target}] {out.relative_to(root)}  sha256 {sha256(out.read_bytes())[:16]}…")
        except Refused as e:
            failed = True
            print(f"[{target}] {e}", file=sys.stderr)
    sys.exit(1 if failed else 0)


# ---------------------------------------------------------------- running an app

def neoc_binary():
    path = os.environ.get("NEOC")
    if not path:
        raise Refused("set NEOC to a neoc binary")
    return path


def open_ntar(path: Path):
    if ".lib." in path.name:
        raise Refused(f"{path.name} is a package to install, not an app to run")
    if ".app.ntar" not in path.name:
        raise Refused(f"{path.name} is not an .app.ntar")
    raw = path.read_bytes()
    data = gzip.decompress(raw) if path.name.endswith(".gz") else raw
    tar = tarfile.open(fileobj=io.BytesIO(data))
    return data, tar, json.load(tar.extractfile("ntar.json"))


def check(label, host):
    problems = []
    if label["target"] != host_target():
        problems.append(f"this is a {label['target']} app; this machine is {host_target()}")
    out = subprocess.run([neoc_binary(), "--version"], capture_output=True, text=True, check=True).stdout
    abi = re.search(r"module ABI: (.+)", out).group(1).strip()
    if label["abi"] != abi:
        problems.append(f"this app needs native ABI {label['abi']!r}; this neoc is {abi!r}")
    for name, users in label["builtins"].items():
        if not name.startswith(PROVIDES[host]):
            only = [h for h, p in PROVIDES.items() if name.startswith(p)]
            problems.append(f"this app needs {name} (used by {', '.join(users)}), which only {', '.join(only)} provides")
    if problems:
        raise Refused("refusing to run:\n  - " + "\n  - ".join(problems))


def trust(digest, allow, yes):
    """Decision 019: an archive's grants are a request, confirmed once and remembered for exactly these bytes."""
    store_path = CACHE / "trust.json"
    store = json.loads(store_path.read_text()) if store_path.exists() else {}
    if not allow or store.get(digest) == allow:
        return
    print(f"This app asks for: {', '.join(allow)}", flush=True)
    if not yes and (not sys.stdin.isatty() or input("Allow? [y/N] ").strip().lower() != "y"):
        raise Refused("not allowed (decision 019); pass --yes or answer y")
    store[digest] = allow
    store_path.parent.mkdir(parents=True, exist_ok=True)
    store_path.write_text(json.dumps(store, indent=2))


def cmd_run(args):
    data, tar, label = open_ntar(Path(args.file).resolve())
    check(label, args.host)
    if args.host != "neoc":
        print(f"label accepted for host {args.host} (POC: NeoCloud itself is not driven here)")
        return
    digest = sha256(data)  # of the .ntar itself, so a compressed copy of the same app is the same app
    trust(digest, label["allow"], args.yes)
    root = CACHE / "apps" / digest
    if not root.exists():
        root.mkdir(parents=True)
        tar.extractall(root, filter="data")
    cmd = [neoc_binary(), "run", *(["--allow", ",".join(label["allow"])] if label["allow"] else []), str(root / label["entry"])]
    sys.exit(subprocess.run(cmd, cwd="/").returncode)


def cmd_inspect(args):
    _, _, label = open_ntar(Path(args.file))
    label["files"] = {k: v[:12] + "…" for k, v in label["files"].items()}
    print(json.dumps(label, indent=2))


def main():
    ap = argparse.ArgumentParser(prog="neoc_poc.py")
    sub = ap.add_subparsers(dest="cmd", required=True)
    s = sub.add_parser("release"); s.add_argument("repo"); s.add_argument("--name", required=True)
    s.add_argument("--owner", default="flying-dice"); s.add_argument("--version"); s.add_argument("--binary", action="append")
    s.add_argument("--unchecked", action="store_true", help="demo only: publish as other tooling might, unchecked")
    s.set_defaults(fn=cmd_release)
    s = sub.add_parser("release-from"); s.add_argument("repo"); s.add_argument("--name", required=True)
    s.add_argument("--owner", default="flying-dice"); s.add_argument("--github", required=True)
    s.set_defaults(fn=cmd_release_from)
    s = sub.add_parser("link"); s.add_argument("project", nargs="?", default="."); s.set_defaults(fn=cmd_link)
    s = sub.add_parser("build"); s.add_argument("project", nargs="?", default=".")
    s.add_argument("--target", action="append"); s.add_argument("--compress", choices=["gz"]); s.set_defaults(fn=cmd_build)
    s = sub.add_parser("run"); s.add_argument("file"); s.add_argument("--host", default="neoc", choices=list(PROVIDES))
    s.add_argument("--yes", action="store_true"); s.set_defaults(fn=cmd_run)
    s = sub.add_parser("inspect"); s.add_argument("file"); s.set_defaults(fn=cmd_inspect)
    args = ap.parse_args()
    try:
        args.fn(args)
    except Refused as e:
        sys.exit(f"error: {e}")


if __name__ == "__main__":
    main()
