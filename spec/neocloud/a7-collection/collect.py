#!/usr/bin/env python3
"""A7 pinned app collection (first slice): build deployable archives from pinned inputs and check each app.

    python3 -I collect.py build --scratch ROOT [--cache DIR ...]
    python3 -I collect.py check --scratch ROOT --binary NEOCLOUD [--port 18137] [--cache DIR ...] [--instances 2]
                                [--report FILE]

`build`:  per pin in pins.json take the release asset from a --cache directory (or download it), verify its SHA-256,
          extract it into a new empty directory, apply the reviewable patch in patches/ (GNU patch, batch, no fuzz, no
          offset, no silent accepts) and repack deterministically. A template pin is a commit's `app/` tree whose
          per-file digests are the pin.
`check`:  repeat `instances` times, each from scratch in its own exclusively created directory: build, start a fresh
          node (a unique data dir, loopback only, random control token), assert it holds no apps and an empty desktop
          registry, deploy `apps` first and the rest after it with --grant-declared, perform each app's service action,
          fetch each app's local JS/CSS from the HTTP response, check the launcher exactly, restart the node on the same
          data directory and read back what was written. Writes a JSON report with the environment, commands, digests,
          revisions, grants and per-app outcomes, and compares the instances.

Standard library only; GNU patch and tar are the only external tools. Archives are untrusted data: extracted into new
empty directories by a reader that refuses absolute paths, `..`, links and devices; nothing in them runs here.
The only network use is github.com asset download when --cache lacks an asset, and the node on 127.0.0.1.
"""
import argparse, glob, gzip, hashlib, io, json, os, platform, re, secrets, shutil, signal, subprocess, sys, tarfile, tempfile, time
import urllib.error, urllib.request
from html.parser import HTMLParser

HERE = os.path.dirname(os.path.abspath(__file__))
PINS = json.load(open(os.path.join(HERE, "pins.json")))
PATCH_ARGV = ["patch", "-p2", "--batch", "--forward", "--fuzz=0", "--no-backup-if-mismatch"]


def sha256_bytes(data):
    return hashlib.sha256(data).hexdigest()


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def tree_digest(tree):
    """One digest of a directory: every file's relative path and content."""
    h = hashlib.sha256()
    for base, dirs, files in os.walk(tree):
        dirs.sort()
        for n in sorted(files):
            full = os.path.join(base, n)
            h.update(os.path.relpath(full, tree).replace(os.sep, "/").encode() + b"\0" + sha256(full).encode() + b"\n")
    return h.hexdigest()


def find_cached(caches, name):
    for c in caches:
        p = os.path.join(c, name)
        if os.path.exists(p):
            return p
    return None


def fetch(url, caches, name, into):
    path = os.path.join(into, name)
    cached = find_cached(caches, name)
    if cached:
        shutil.copyfile(cached, path)
        return path, "cache"
    with urllib.request.urlopen(url, timeout=60) as r, open(path, "wb") as f:
        shutil.copyfileobj(r, f)
    return path, "download"


def safe_extract(archive, dest):
    root = os.path.realpath(dest)
    with tarfile.open(archive, "r:gz") as tar:
        for m in tar.getmembers():
            name = os.path.normpath(m.name)
            if name.startswith(("/", "..")) or os.path.isabs(name) or ".." in name.split(os.sep):
                raise SystemExit(f"{archive}: unsafe member {m.name!r}")
            if not (m.isfile() or m.isdir()):
                raise SystemExit(f"{archive}: refusing non-regular member {m.name!r}")
            target = os.path.realpath(os.path.join(root, name))
            if target != root and not target.startswith(root + os.sep):
                raise SystemExit(f"{archive}: member {m.name!r} escapes the destination")
            if m.isdir():
                os.makedirs(target, exist_ok=True)
            else:
                os.makedirs(os.path.dirname(target), exist_ok=True)
                with tar.extractfile(m) as src, open(target, "wb") as out:
                    shutil.copyfileobj(src, out)


def apply_patch(tree, patch):
    """GNU patch, non-interactive, no fuzz, and any offset, fuzz, skip or reject is an error. Returns its output."""
    r = subprocess.run([*PATCH_ARGV, "-d", tree, "-i", patch], capture_output=True, text=True, stdin=subprocess.DEVNULL)
    out = (r.stdout + r.stderr).strip()
    if r.returncode != 0 or re.search(r"offset|fuzz|skipping|rejected|failed|reversed", out, re.I):
        raise SystemExit(f"patch {patch} did not apply cleanly to {tree} (exit {r.returncode}):\n{out}")
    return out


def repack(tree, out):
    """Deterministic .tar.gz: sorted names, zeroed owner and times, fixed modes, no gzip timestamp."""
    names = []
    for base, dirs, files in os.walk(tree):
        dirs.sort()
        for n in dirs + files:
            names.append(os.path.relpath(os.path.join(base, n), tree).replace(os.sep, "/"))
    names.sort()
    raw = io.BytesIO()
    with tarfile.open(fileobj=raw, mode="w", format=tarfile.PAX_FORMAT) as tar:
        for n in names:
            full = os.path.join(tree, n)
            info = tarfile.TarInfo(n)
            info.mtime = 0
            if os.path.isdir(full):
                info.type, info.mode = tarfile.DIRTYPE, 0o755
                tar.addfile(info)
            else:
                data = open(full, "rb").read()
                info.size, info.mode = len(data), 0o644
                tar.addfile(info, io.BytesIO(data))
    with open(out, "wb") as f:
        with gzip.GzipFile(filename="", fileobj=f, mode="wb", mtime=0, compresslevel=9) as gz:
            gz.write(raw.getvalue())


LEGACY = re.compile(r"""["'](?:lib|vnd):[a-z_]+""")


def build_one(scratch, caches, entry, kind):
    """Returns (record, tree). `kind` is "release" or "template"."""
    app = entry["app"]
    dl, tree, dist = (os.path.join(scratch, d) for d in ("dl", "src", "dist"))
    tree = os.path.join(tree, app)
    if kind == "release":
        url = f"https://github.com/{PINS['owner']}/{entry['repo']}/releases/download/{entry['tag']}/{entry['asset']}"
        asset, origin = fetch(url, caches, entry["asset"], dl)
        got = sha256(asset)
        if got != entry["sha256"]:
            raise SystemExit(f"{entry['asset']}: sha256 {got} does not match the pin {entry['sha256']}")
        os.makedirs(tree)
        safe_extract(asset, tree)
        record = {"input": f"{entry['repo']}@{entry['tag']}", "source": entry["source"], "asset": entry["asset"],
                  "asset_sha256": got, "asset_from": origin}
    else:
        url = f"https://github.com/{PINS['owner']}/{entry['repo']}/archive/{entry['source']}.tar.gz"
        asset, origin = fetch(url, caches, entry["archive"], dl)
        whole = os.path.join(scratch, "tmpl-" + app)
        os.makedirs(whole)
        safe_extract(asset, whole)
        tops = os.listdir(whole)
        if len(tops) != 1:
            raise SystemExit(f"{entry['archive']}: expected one top directory, found {tops}")
        shutil.copytree(os.path.join(whole, tops[0], entry["subdir"]), tree)
        for name, want in entry["files_sha256"].items():
            got = sha256(os.path.join(tree, name))
            if got != want:
                raise SystemExit(f"{app}: {name} sha256 {got} does not match the pin {want}")
        if sorted(os.listdir(tree)) != sorted(entry["files_sha256"]):
            raise SystemExit(f"{app}: {entry['subdir']}/ holds {sorted(os.listdir(tree))}, the pin lists {sorted(entry['files_sha256'])}")
        record = {"input": f"{entry['repo']}@{entry['source'][:12]}", "source": entry["source"], "archive": entry["archive"],
                  "archive_sha256_observed": sha256(asset), "archive_from": origin, "files_sha256": entry["files_sha256"]}
    record["tree_sha256_original"] = tree_digest(tree)
    patch = entry.get("patch")
    if patch:
        pp = os.path.join(HERE, patch)
        record["patch"], record["patch_sha256"] = patch, sha256(pp)
        record["patch_output"] = apply_patch(tree, pp).splitlines()
        # a migrated app must not name any legacy module anywhere it can load or be granted one
        left = []
        for base, _, files in os.walk(tree):
            for n in files:
                if n.endswith((".luau", ".json")):
                    for i, line in enumerate(open(os.path.join(base, n), encoding="utf-8").read().splitlines(), 1):
                        if LEGACY.search(line):
                            left.append(f"{n}:{i}: {line.strip()}")
        if left:
            raise SystemExit(f"{app}: legacy lib:/vnd: names remain after the patch:\n" + "\n".join(left))
    else:
        record["patch"] = None
    record["tree_sha256_deployed"] = tree_digest(tree)
    out = os.path.join(dist, entry["deploy_as"])
    repack(tree, out)
    record["deploy_as"], record["deploy_sha256"] = entry["deploy_as"], sha256(out)
    manifest = json.load(open(os.path.join(tree, "neocloud.json")))
    record["manifest_apis"] = manifest.get("apis", [])
    record["manifest_app"] = manifest.get("app")
    return record, tree


def build(scratch, caches):
    for sub in ("dl", "src", "dist"):
        os.makedirs(os.path.join(scratch, sub))
    records, trees = {}, {}
    for pin in PINS["slice"]:
        records[pin["app"]], trees[pin["app"]] = build_one(scratch, caches, pin, "release")
    for t in PINS["templates"]:
        records[t["app"]], trees[t["app"]] = build_one(scratch, caches, t, "template")
    for ctl in PINS["controls"]:  # the released bytes, untouched, as a negative control
        pin = next(p for p in PINS["slice"] if p["asset"] == ctl["asset"])
        src = os.path.join(scratch, "dl", pin["asset"])
        dst = os.path.join(scratch, "dist", ctl["deploy_as"])
        shutil.copyfile(src, dst)
        if sha256(dst) != pin["sha256"]:
            raise SystemExit("negative control is not the pinned release bytes")
    for app, r in records.items():
        print(f"built {r['deploy_as']:<24} {r['deploy_sha256'][:16]}  ({'patched' if r['patch'] else 'as released'})")
    with open(os.path.join(scratch, "digests.json"), "w") as f:
        json.dump(records, f, indent=2, sort_keys=True)
    return records, trees


# -- the node -------------------------------------------------------------------------------------------------------


class Resp:
    def __init__(self, status, raw, headers):
        self.status, self.raw, self.headers = status, raw, headers

    @property
    def data(self):
        try:
            return json.loads(self.raw) if self.raw else None
        except ValueError:
            return self.raw.decode("utf-8", "replace")

    @property
    def revision(self):
        return self.headers.get("x-neocloud-revision")


class Node:
    def __init__(self, binary, state, port):
        self.binary, self.port = binary, port
        self.url = f"http://127.0.0.1:{port}"
        self.token = secrets.token_hex(16)  # held in memory and the child's environment only
        self.data = os.path.join(state, "data")
        self.state = state
        self.logs = []
        self.commands = []
        env = {k: v for k, v in os.environ.items() if not k.startswith("NEOCLOUD_")}
        env.update(NEOCLOUD_API_TOKEN=self.token, NEOCLOUD_DATA_DIR=self.data, NEOCLOUD_LISTEN=f"127.0.0.1:{port}")
        if "NEOCLOUD_POSTGRES_DIR" in os.environ:  # the per-host embedded Postgres location is passed through
            env["NEOCLOUD_POSTGRES_DIR"] = os.environ["NEOCLOUD_POSTGRES_DIR"]
        self.env = env
        self.proc = None

    def start(self, label):
        os.makedirs(self.data, exist_ok=True)
        log = open(os.path.join(self.state, f"node-{label}.log"), "w")
        self.commands.append(f"{self.binary} serve  # {label}; NEOCLOUD_LISTEN=127.0.0.1:{self.port} NEOCLOUD_DATA_DIR={self.data} NEOCLOUD_API_TOKEN=<random, in memory>")
        self.proc = subprocess.Popen([self.binary, "serve"], env=self.env, stdout=log, stderr=subprocess.STDOUT)
        deadline = time.time() + 180
        while time.time() < deadline:
            if self.proc.poll() is not None:
                raise SystemExit(f"node exited early ({self.proc.returncode}); see node-{label}.log")
            try:
                if self.request("GET", "/api/healthz").status == 200:
                    return
            except (urllib.error.URLError, ConnectionError, OSError):
                pass  # not listening yet
            time.sleep(0.5)
        raise SystemExit("node did not become healthy in 180 s")

    def stop(self):
        if self.proc and self.proc.poll() is None:
            self.proc.send_signal(signal.SIGTERM)
            try:
                self.proc.wait(30)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait()

    def request(self, method, path, body=None, token=False, ctype="application/json"):
        data = None if body is None else (body if isinstance(body, bytes) else json.dumps(body).encode())
        req = urllib.request.Request(self.url + path, data=data, method=method)
        if data is not None:
            req.add_header("Content-Type", ctype)
        if token:
            req.add_header("Authorization", "Bearer " + self.token)
        try:
            with urllib.request.urlopen(req, timeout=30) as r:
                return Resp(r.status, r.read(), {k.lower(): v for k, v in r.headers.items()})
        except urllib.error.HTTPError as e:
            return Resp(e.code, e.read(), {k.lower(): v for k, v in e.headers.items()})

    def call(self, method, path, body=None, token=False):
        r = self.request(method, path, body, token)
        return r.status, r.data

    def get(self, path, token=False):
        return self.call("GET", path, token=token)

    def cli(self, *args):
        env = dict(self.env, NEOCLOUD_URL=self.url, NEOCLOUD_TOKEN=self.token)
        self.commands.append(f"neocloud {' '.join(args)}  # NEOCLOUD_URL={self.url} NEOCLOUD_TOKEN=<random, in memory>")
        r = subprocess.run([self.binary, *args], env=env, capture_output=True, text=True, timeout=300, stdin=subprocess.DEVNULL)
        return r.returncode, (r.stdout + r.stderr).strip()

    def active(self):
        """{app: revision} of the node's apps, from the control API."""
        r = self.request("GET", "/api/apps", token=True)
        expect(r.status == 200 and isinstance(r.data, dict) and "apps" in r.data, "GET /api/apps", [r.status, r.data])
        apps = r.data["apps"]
        if isinstance(apps, dict):
            return {k: (v if isinstance(v, str) else v.get("revision")) for k, v in apps.items()}
        return {a.get("app") or a.get("name"): a.get("revision") or a.get("active_revision") for a in apps}


# -- checks ---------------------------------------------------------------------------------------------------------


def expect(cond, what, got=None):
    if not cond:
        raise AssertionError(f"{what}: got {json.dumps(got)[:600]}")


class Assets(HTMLParser):
    def __init__(self):
        super().__init__()
        self.refs = []

    def handle_starttag(self, tag, attrs):
        a = dict(attrs)
        if tag == "script" and a.get("src"):
            self.refs.append(("script", a["src"]))
        elif tag == "link" and a.get("href") and (a.get("rel") or "").lower() == "stylesheet":
            self.refs.append(("style", a["href"]))


def local_assets(html, app):
    parser = Assets()
    parser.feed(html)
    out = []
    for kind, ref in parser.refs:
        if re.match(r"^([a-z]+:)?//", ref, re.I) or ref.startswith("data:"):
            continue  # external or inline, not served by the app
        ref = ref.split("#")[0].split("?")[0]
        path = os.path.normpath("/" + ref).replace(os.sep, "/") if ref.startswith("/") else "/apps/" + app + "/" + os.path.normpath(ref).replace(os.sep, "/")
        out.append((kind, ref, path))
    return out


class Ctx:
    def __init__(self, node, trees, deployed):
        self.node, self.trees, self.deployed = node, trees, deployed  # deployed: {app: revision from the deploy output}
        self.reread = {}  # app -> fn(node) that proves its data after a restart
        self.assets = {}  # app -> list of fetched local assets


def home(ctx, app):
    r = ctx.node.request("GET", f"/apps/{app}/")
    expect(r.status == 200 and b"<html" in r.raw.lower(), f"{app} homepage is HTML 200", [r.status, r.raw[:80].decode("utf-8", "replace")])
    expect(r.revision == ctx.deployed[app], f"{app} serves the revision it was deployed as", [r.revision, ctx.deployed[app]])
    return f"homepage 200 HTML, x-neocloud-revision {r.revision}"


def check_assets(ctx, app):
    """Every local script and stylesheet the homepage references is served, with the bytes that are in the deployed tree."""
    r = ctx.node.request("GET", f"/apps/{app}/")
    refs = local_assets(r.raw.decode("utf-8", "replace"), app)
    if not refs:
        ctx.assets[app] = []
        return "no local JS/CSS referenced by the homepage"
    fetched = []
    for kind, ref, path in refs:
        a = ctx.node.request("GET", path)
        ctype = a.headers.get("content-type", "")
        expect(a.status == 200 and len(a.raw) > 0, f"{path} is served", [a.status, len(a.raw)])
        expect(("javascript" in ctype) if kind == "script" else ("css" in ctype), f"{path} has a {kind} content type", ctype)
        rel = path[len(f"/apps/{app}/"):]
        for candidate in (os.path.join(ctx.trees[app], "public", rel), os.path.join(ctx.trees[app], rel)):
            if os.path.isfile(candidate):
                expect(open(candidate, "rb").read() == a.raw, f"{path} is byte-identical to the deployed file", candidate)
                break
        else:
            raise AssertionError(f"{path}: no matching file in the deployed tree")
        fetched.append({"path": path, "type": ctype, "bytes": len(a.raw), "sha256": sha256_bytes(a.raw)})
    ctx.assets[app] = fetched
    return f"{len(fetched)} local JS/CSS served and byte-identical ({', '.join(f['path'].rsplit('/', 1)[1] for f in fetched)})"


def check_apps(ctx):
    out = home(ctx, "apps")
    ctx.reread["apps"] = lambda n: expect(n.request("GET", "/apps/apps/").status == 200, "the desktop opens after the restart")
    return out


def check_calculator(ctx):
    out = [home(ctx, "calculator")]
    s, b = ctx.node.call("POST", "/apps/calculator/api/calculate", {"expression": "2 + 3 * 4"})
    expect(s == 200 and isinstance(b, dict) and b.get("result") == 14, "2 + 3 * 4 = 14", [s, b])
    out.append("POST /api/calculate '2 + 3 * 4' -> result 14")
    ctx.reread["calculator"] = lambda n: expect(n.call("POST", "/apps/calculator/api/calculate", {"expression": "6 * 7"})[1].get("result") == 42, "calculator answers after restart")
    return "; ".join(out)


def check_notes(ctx):
    n = ctx.node
    out = [home(ctx, "notes")]
    tag = secrets.token_hex(4)
    text = f"A7 collection note {tag}\nsecond line"
    s, made = n.call("POST", "/apps/notes/api/notes", {})
    expect(s == 201 and isinstance(made, dict) and "id" in made, "create blank note", [s, made])
    nid = made["id"]
    s, b = n.call("PUT", f"/apps/notes/api/notes/{nid}", {"text": text})
    expect(s == 200, "write the note text", [s, b])
    s, b = n.get(f"/apps/notes/api/agent/notes/{nid}")
    expect(s == 200 and b.get("text") == text, "read the text back by id", [s, b])
    s, board = n.get("/apps/notes/api/board")
    expect(s == 200 and any(x.get("id") == nid for x in board.get("notes", [])), "note is on the board", [s, board])
    s, agent = n.call("POST", "/apps/notes/api/agent/notes", {"text": f"agent note {tag}"})
    expect(s == 201 and "id" in agent, "agent creates a note", [s, agent])
    s, b = n.get(f"/apps/notes/api/agent/notes/{agent['id']}")
    expect(s == 200 and b.get("text") == f"agent note {tag}", "agent note read back", [s, b])
    out.append(f"create+write note {nid}, read back by id and on board; agent note {agent['id']} round-trips")

    def again(node):
        s, b = node.get(f"/apps/notes/api/agent/notes/{nid}")
        expect(s == 200 and b.get("text") == text, "note text survives the restart", [s, b])
    ctx.reread["notes"] = again
    return "; ".join(out)


def check_notebooks(ctx):
    n = ctx.node
    out = [home(ctx, "notebooks")]
    tag = secrets.token_hex(4)
    s, nb = n.call("POST", "/apps/notebooks/api/notebooks", {"name": f"A7 {tag}"})
    expect(s == 201 and "id" in nb, "create notebook", [s, nb])
    s, note = n.call("POST", "/apps/notebooks/api/agent/note", {"notebook": f"A7 {tag}", "title": f"Note {tag}", "body": f"body {tag} #a7"})
    expect(s == 201, "write a note through the agent route", [s, note])
    s, ws = n.get(f"/apps/notebooks/api/workspace?notebook={nb['id']}")
    expect(s == 200 and any(b.get("id") == nb["id"] for b in ws["notebooks"]), "notebook is in the workspace", [s, ws])
    expect(any(x.get("title") == f"Note {tag}" for x in ws["notes"]), "note is in the notebook", [s, ws])
    s, one = n.get(f"/apps/notebooks/api/agent/note?notebook=A7%20{tag}&title=Note%20{tag}")
    expect(s == 200 and f"body {tag}" in json.dumps(one), "read the note back by title", [s, one])
    out.append(f"notebook {nb['id']} + note round-trip (workspace and by title)")

    def again(node):
        s, one = node.get(f"/apps/notebooks/api/agent/note?notebook=A7%20{tag}&title=Note%20{tag}")
        expect(s == 200 and f"body {tag}" in json.dumps(one), "note survives the restart", [s, one])
    ctx.reread["notebooks"] = again
    return "; ".join(out)


def check_projects(ctx):
    n = ctx.node
    out = [home(ctx, "projects")]
    tag = secrets.token_hex(2).upper()
    key = "A" + tag[:3]
    s, p = n.call("POST", "/apps/projects/api/projects", {"name": f"A7 {tag}", "key": key})
    expect(s == 201 and "id" in p, "create project", [s, p])
    s, i = n.call("POST", f"/apps/projects/api/projects/{p['id']}/issues", {"title": f"Issue {tag}"})
    expect(s == 201 and "id" in i, "create issue", [s, i])
    s, ws = n.get("/apps/projects/api/workspace")
    expect(s == 200 and any(x.get("id") == p["id"] for x in ws["projects"]), "project in workspace", [s, ws])
    expect(any(x.get("id") == i["id"] and x.get("title") == f"Issue {tag}" for x in ws["issues"]), "issue in workspace", [s, ws])
    out.append(f"project {p['id']} ({key}) + issue {i['id']} read from the workspace")

    def again(node):
        s, ws = node.get("/apps/projects/api/workspace")
        expect(any(x.get("id") == i["id"] and x.get("title") == f"Issue {tag}" for x in ws["issues"]), "issue survives the restart", [s, ws])
    ctx.reread["projects"] = again
    return "; ".join(out)


def check_todos(ctx):
    n = ctx.node
    out = [home(ctx, "todos")]
    tag = secrets.token_hex(4)
    s, lst = n.call("POST", "/apps/todos/api/lists", {"name": f"A7 {tag}", "colour": "green"})
    expect(s == 201 and "id" in lst, "create list", [s, lst])
    s, t = n.call("POST", "/apps/todos/api/todos", {"title": f"Task {tag}", "list": lst["id"]})
    expect(s == 201 and "id" in t, "create task", [s, t])
    s, board = n.get("/apps/todos/api/board")
    expect(s == 200 and any(x.get("id") == lst["id"] and x.get("name") == f"A7 {tag}" for x in board["lists"]), "list on board", [s, board])
    expect(any(x.get("id") == t["id"] and x.get("title") == f"Task {tag}" and x.get("list") == lst["id"] for x in board["todos"]), "task on board", [s, board])
    out.append(f"list {lst['id']} + task {t['id']} read from the board")

    def again(node):
        s, board = node.get("/apps/todos/api/board")
        expect(any(x.get("id") == t["id"] and x.get("title") == f"Task {tag}" for x in board["todos"]), "task survives the restart", [s, board])
    ctx.reread["todos"] = again
    return "; ".join(out)


def check_containers(ctx):
    n = ctx.node
    out = [home(ctx, "containers")]
    tag = secrets.token_hex(4)
    s, r = n.call("POST", "/apps/containers/api/recipes", {"name": f"a7/{tag}:latest", "dockerfile": "FROM scratch\n"})
    expect(s == 201 and "id" in r, "save a recipe", [s, r])
    s, lst = n.get("/apps/containers/api/recipes")
    expect(s == 200 and any(x.get("id") == r["id"] for x in lst["recipes"]), "recipe is listed", [s, lst])
    out.append(f"recipe {r['id']} saved and listed")
    # The Docker provider is a separate, unimplemented capability: observed here, never counted as a pass of it.
    s, d = n.get("/apps/containers/api/docker")
    out.append(f"BASELINE OBSERVATION, not a pass: docker route -> {s} {d.get('code') if isinstance(d, dict) else d}")

    def again(node):
        s, lst = node.get("/apps/containers/api/recipes")
        expect(any(x.get("id") == r["id"] for x in lst["recipes"]), "recipe survives the restart", [s, lst])
    ctx.reread["containers"] = again
    return "; ".join(out)


def check_keychain(ctx):
    out = [home(ctx, "keychain")]
    s, c = ctx.node.get("/apps/keychain/api/capabilities")
    expect(s == 200 and c.get("credential_access") is False, "credential_access is declared false", [s, c])
    out.append("BASELINE OBSERVATION, not credential access: /api/capabilities declares credential_access false")
    ctx.reread["keychain"] = lambda n: expect(n.get("/apps/keychain/api/capabilities")[1].get("credential_access") is False, "keychain answers after the restart")
    return "; ".join(out)


TELEMETRY_STATE = {"status": "ok", "logs": "operator-api", "traces": "unavailable"}


def check_telemetry(ctx):
    out = [home(ctx, "telemetry")]
    s, h = ctx.node.get("/apps/telemetry/api/health")
    expect(s == 200 and h == TELEMETRY_STATE, "health is exactly the pinned state (logs via the operator API, traces explicitly unavailable)", [s, h, TELEMETRY_STATE])
    s, logs = ctx.node.call("GET", "/api/apps/telemetry/logs", token=True)
    expect(s == 200 and isinstance(logs, dict) and isinstance(logs.get("lines"), list), "operator logs endpoint returns a lines list", [s, logs])
    lines = logs["lines"]
    expect(len(lines) >= 1, "the operator logs hold at least one line for the app", logs)
    for line in lines:
        expect(isinstance(line, dict) and isinstance(line.get("message"), str) and line["message"].strip() != ""
               and line.get("level") in ("debug", "info", "warn", "error") and line.get("revision") == ctx.deployed["telemetry"]
               and isinstance(line.get("node"), str) and isinstance(line.get("at"), (int, float)),
               "each log line is a real record (non-empty message, known level, the deployed revision, node, time)", line)
    out.append(f"health == {TELEMETRY_STATE}; {len(lines)} operator log line(s), first: [{lines[0]['level']}] {lines[0]['message'][:80]!r}; "
               "BASELINE OBSERVATION: traces unavailable (no traces capability)")
    ctx.reread["telemetry"] = lambda n: expect(n.get("/apps/telemetry/api/health")[1] == TELEMETRY_STATE, "telemetry keeps its pinned state after the restart")
    return "; ".join(out)


def check_template(ctx):
    app = "a7-template-app"
    r = ctx.node.request("GET", f"/apps/{app}/")
    expect(r.status == 200 and r.revision == ctx.deployed[app], f"{app} serves / at the revision it was deployed as", [r.status, r.revision, ctx.deployed[app]])
    out = [f"/ 200, x-neocloud-revision {r.revision}"]
    for path in ("/", "/api/health"):
        s, b = ctx.node.get(f"/apps/{app}{path}")
        expect(s == 200 and b == {"status": "ok"}, f"{path} answers status ok", [s, b])
    out.append("/ and /api/health -> {status: ok}")
    ctx.reread[app] = lambda node: expect(node.get(f"/apps/{app}/api/health") == (200, {"status": "ok"}), "template app answers after restart")
    return "; ".join(out)


CHECKS = {"apps": check_apps, "calculator": check_calculator, "notes": check_notes, "notebooks": check_notebooks,
          "projects": check_projects, "todos": check_todos, "containers": check_containers, "keychain": check_keychain,
          "telemetry": check_telemetry, "a7-template-app": check_template}


def registry(node):
    s, reg = node.get("/apps/apps/api/apps")
    expect(s == 200 and isinstance(reg, list), "registry listing", [s, reg])
    return {e["key"]: e["value"] for e in reg}


def check_launcher(ctx, expected):
    """The registry holds exactly the expected launchers (key, title, URL) and each URL opens at the deployed revision."""
    keys = registry(ctx.node)
    want = {app: {"title": spec["title"], "url": spec["url"]} for app, spec in expected.items()}
    got = {k: {"title": v.get("title"), "url": v.get("url")} for k, v in keys.items()}
    expect(got == want, "registry identity and URLs match exactly", {"expected": want, "actual": got})
    for key, spec in sorted(want.items()):
        r = ctx.node.request("GET", spec["url"])
        expect(r.status == 200 and r.revision == ctx.deployed[key], f"launcher {spec['url']} opens at its deployed revision", [r.status, r.revision])
    return f"registry == {sorted(want)} with matching title and URL; each opened 200 at its deployed revision"


# -- one clean instance ---------------------------------------------------------------------------------------------


def tool_versions(binary):
    def first(*argv):
        try:
            r = subprocess.run(argv, capture_output=True, text=True, timeout=20)
            return (r.stdout or r.stderr).strip().splitlines()[0]
        except Exception as e:  # recorded, not hidden
            return f"unavailable: {e}"
    pgdir = os.environ.get("NEOCLOUD_POSTGRES_DIR", "")
    pgbins = sorted(glob.glob(os.path.join(pgdir, "*", "bin", "postgres"))) if pgdir else []
    pre = os.environ.get("LD_PRELOAD", "")
    return {
        "python": sys.version.split()[0], "platform": platform.platform(), "kernel": platform.release(),
        "patch": first("patch", "--version"), "patch_argv": " ".join(PATCH_ARGV),
        "tar": first("tar", "--version"), "gzip": first("gzip", "--version"),
        "neocloud": first(binary, "--version"), "neocloud_binary": binary, "neocloud_sha256": sha256(binary),
        "postgres": [f"{b}: {first(b, '--version')}" for b in pgbins] or "NEOCLOUD_POSTGRES_DIR not set",
        "env_adaptations": {"NEOCLOUD_POSTGRES_DIR": pgdir or None, "LD_PRELOAD": pre or None,
                            "LD_PRELOAD_sha256": sha256(pre) if pre and os.path.isfile(pre) else None},
    }


def run_instance(root, index, binary, port, caches):
    """A whole clean run: a new directory, a fresh build from the pins, a new node with its own data directory."""
    scratch = tempfile.mkdtemp(prefix=f"instance-{index}-", dir=root)  # exclusive, unique
    state = tempfile.mkdtemp(prefix="state-", dir=scratch)
    node_data = os.path.join(state, "data")
    assert not os.path.exists(node_data), "data directory must be new"
    started = time.time()
    rows, versions, records, trees = [], {}, {}, {}
    revisions, grants, deployed = {}, {}, {}
    node = Node(binary, state, port)
    ctx = Ctx(node, trees, deployed)
    print(f"== instance {index}: {scratch}")

    def finish(node, ctx):
        pg = glob.glob(os.path.join(node_data, "postgres", "**", "PG_VERSION"), recursive=True)
        return {"scratch": scratch, "elapsed_s": round(time.time() - started, 1), "versions": versions, "commands": node.commands,
                "digests": records, "revisions": deployed, "grants": grants, "assets": ctx.assets, "results": rows,
                "postgres_data_version": [open(p).read().strip() for p in pg]}

    try:
        versions = tool_versions(binary)
        records, trees = build(scratch, caches)
        ctx.trees = trees
    except (Exception, SystemExit) as e:
        rows.append({"app": "-", "step": "build", "outcome": "error", "detail": f"{type(e).__name__}: {e}"})
        print(f"error   {'-':<16} build     {str(e)[:190]}")
        for app in [p["app"] for p in PINS["slice"]] + [t["app"] for t in PINS["templates"]]:
            for step in ("deploy", "service", "assets", "launcher", "restart"):
                rows.append({"app": app, "step": step, "outcome": "blocked", "detail": "blocked: the build failed, so nothing was deployed"})
        return finish(node, ctx)

    def record(app, step, fn, *args):
        row = {"app": app, "step": step}
        try:
            row.update(outcome="pass", detail=fn(*args))
        except (AssertionError, SystemExit) as e:
            row.update(outcome="fail", detail=str(e))
        except Exception as e:  # unexpected: recorded, never hidden
            row.update(outcome="error", detail=f"{type(e).__name__}: {e}")
        rows.append(row)
        print(f"{row['outcome']:<7} {app:<16} {step:<9} {row['detail'][:190]}")
        return row["outcome"] == "pass"

    def blocked(app, step, why):
        rows.append({"app": app, "step": step, "outcome": "blocked", "detail": why})
        print(f"{'blocked':<7} {app:<16} {step:<9} {why[:190]}")

    planned_launchers = {p["app"]: p["launcher"] for p in PINS["slice"] if p["launcher"]}
    try:
        node.start("first")

        def fresh():
            expect(node.active() == {}, "a fresh node holds no apps", node.active())
            return "GET /api/apps -> no apps; data dir created by this run: " + node.data
        record("-", "fresh", fresh)

        targets = [(p["app"], p["deploy_as"], p["launcher"]) for p in PINS["slice"]] + [(t["app"], t["deploy_as"], None) for t in PINS["templates"]]
        assert targets[0][0] == "apps"
        for app, archive_name, launcher in targets:
            archive = os.path.join(scratch, "dist", archive_name)

            def deploy():
                code, out = node.cli("deploy", archive, "--grant-declared")
                expect(code == 0, "deploy --grant-declared", out)
                m = re.search(r"is live as ([0-9a-f]+)", out)
                expect(m, "deploy output names the live revision", out)
                s, g = node.call("GET", f"/api/apps/{app}/grants", token=True)
                expect(s == 200, "GET grants", [s, g])
                declared, granted, pending = sorted(g.get("declared", [])), sorted(g.get("granted", [])), sorted(g.get("pending", []))
                want = sorted(records[app]["manifest_apis"])
                expect(declared == want, "declared equals the manifest apis", [declared, want])
                expect(granted == declared and pending == [], "granted equals declared, nothing pending", g)
                grants[app] = {"declared": declared, "granted": granted, "pending": pending}
                deployed[app] = m.group(1)
                return f"live as {m.group(1)}; declared={declared} granted={granted} pending={pending}"
            if record(app, "deploy", deploy):
                if app == "apps":
                    def empty_registry():
                        expect(node.active() == {"apps": deployed["apps"]}, "only the desktop is installed", node.active())
                        expect(registry(node) == {}, "the desktop registry is empty before the other apps", registry(node))
                        return "after the desktop install: /api/apps lists only apps, the registry is empty"
                    record("apps", "fresh", empty_registry)
            else:
                for step in ("service", "assets", "launcher", "restart"):
                    blocked(app, step, "blocked: the deploy failed, so this was not run")
        for ctl in PINS["controls"]:
            def control():
                before = node.active()
                code, out = node.cli("deploy", os.path.join(scratch, "dist", ctl["deploy_as"]), "--grant-declared")
                expect(code != 0 and "lib:json" in out and "lib:unicode" in out, "unmigrated release is refused naming lib:json and lib:unicode", [code, out])
                expect(node.active() == before, "a refused deploy leaves the node unchanged", node.active())
                return f"unmigrated release (original bytes {records[ctl['app']]['asset_sha256'][:12]}) refused: {out.splitlines()[-1][:150]}"
            record(ctl["app"], "control", control)
        for app in [a for a, _, _ in targets if a in deployed]:
            record(app, "service", CHECKS[app], ctx)
            record(app, "assets", check_assets, ctx, app)
        if "apps" in deployed:
            missing = sorted(a for a in planned_launchers if a not in deployed)
            if missing:
                # the exact registry assertion is over every planned launcher; it cannot pass for only the survivors
                blocked("apps", "launcher", f"blocked: planned launchers not deployed {missing}, so the exact registry set was not asserted as a pass")
            else:
                record("apps", "launcher", check_launcher, ctx, planned_launchers)
        else:
            blocked("apps", "launcher", "blocked: the desktop is not deployed")

        # restart on the same data directory: the apps, revisions, registry and written data are still there
        snap = {}

        def restart():
            if "apps" in deployed:
                snap.update(apps=node.active(), registry=registry(node))
            node.stop()
            node.start("restart")
            return "node stopped and started again on the same data directory"
        if not record("-", "restart-node", restart):
            for app in deployed:
                blocked(app, "restart", "blocked: the node did not restart on the same data directory")
            if "apps" in deployed:
                blocked("apps", "restart", "blocked: the node did not restart on the same data directory")
            return finish(node, ctx)
        before = snap or None

        def survives(app):
            def check():
                expect(node.active().get(app) == deployed[app], f"{app} keeps its revision across the restart", [node.active().get(app), deployed[app]])
                ctx.reread[app](node)
                return f"revision {deployed[app]} live again without a redeploy; its data reads back"
            return check
        for app in deployed:
            record(app, "restart", survives(app))
        if before:
            def same_registry():
                expect(node.active() == before["apps"], "the same apps at the same revisions", [node.active(), before["apps"]])
                expect(registry(node) == before["registry"], "the registry is unchanged", [registry(node), before["registry"]])
                return "/api/apps and the desktop registry are identical after the restart"
            record("apps", "restart", same_registry)
    except (Exception, SystemExit) as e:  # anything unplanned is a row, and the rows already earned are kept
        rows.append({"app": "-", "step": "run", "outcome": "error", "detail": f"{type(e).__name__}: {e}"})
        print(f"error   {'-':<16} run       {str(e)[:190]}")
        have = {(r["app"], r["step"]) for r in rows}
        for app in [p["app"] for p in PINS["slice"]] + [t["app"] for t in PINS["templates"]]:
            for step in ("deploy", "service", "assets", "launcher", "restart"):
                if (app, step) not in have:
                    rows.append({"app": app, "step": step, "outcome": "blocked", "detail": "blocked: the run stopped on an error before this step"})
    finally:
        node.stop()
    return finish(node, ctx)


def compare(instances):
    """What must be equal between two clean instances built from the same pins."""
    a, b = instances[0], instances[1:]
    diffs = []
    for other in b:
        for app, rec in a["digests"].items():
            for field in ("asset_sha256", "tree_sha256_original", "tree_sha256_deployed", "deploy_sha256"):
                if rec.get(field) != other["digests"].get(app, {}).get(field):
                    diffs.append(f"{app}.{field} differs between instances")
        if a["revisions"] != other["revisions"]:
            diffs.append(f"revisions differ: {a['revisions']} vs {other['revisions']}")
        if a["grants"] != other["grants"]:
            diffs.append("grants differ")
        key = lambda inst: [(r["app"], r["step"], r["outcome"]) for r in inst["results"]]
        if key(a) != key(other):
            diffs.append("per-app outcomes differ")
        if a["scratch"] == other["scratch"]:
            diffs.append("instances share a directory")
    return diffs


def write_report(path, report):
    """Atomically: a reader sees the whole new report or none, never a half-written one."""
    tmp = path + ".tmp"
    with open(tmp, "w") as f:
        json.dump(report, f, indent=2, sort_keys=True)
    os.replace(tmp, path)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("command", choices=["build", "check"])
    ap.add_argument("--scratch", required=True)
    ap.add_argument("--cache", action="append", default=[])
    ap.add_argument("--binary")
    ap.add_argument("--port", type=int, default=18137)
    ap.add_argument("--instances", type=int, default=2)
    ap.add_argument("--report")
    a = ap.parse_args()
    if a.command == "check" and not a.binary:
        ap.error("check needs --binary")
    os.makedirs(a.scratch, exist_ok=True)
    if a.command == "build":
        build(tempfile.mkdtemp(prefix="build-", dir=a.scratch), a.cache)
        return 0
    path = a.report or os.path.join(a.scratch, "report.json")
    for stale in (path, path + ".tmp"):  # an earlier report must never stand in for this run
        if os.path.exists(stale):
            os.remove(stale)
    if a.instances < 1:  # zero or negative would run nothing and could still look like a pass
        why = f"invalid arguments: --instances must be at least 1, got {a.instances}"
        write_report(path, {"status": "fail", "complete": False, "fatal": why, "instances_requested": a.instances,
                            "instances": [], "instance_differences": [], "deferred": PINS["deferred"],
                            "summary": {"instances": 0, "rows": 0, "not_pass": 0, "instance_differences": 0}})
        print(why, file=sys.stderr)
        return 2
    instances, fatal = [], None
    try:
        for i in range(a.instances):
            instances.append(run_instance(a.scratch, i + 1, a.binary, a.port, a.cache))
    except BaseException as e:  # a crash outside any instance's own handling: still a structured, failing report
        fatal = f"{type(e).__name__}: {e}"
        print("fatal:", fatal)
    diffs = compare(instances) if len(instances) > 1 else []
    failed = [r for inst in instances for r in inst["results"] if r["outcome"] != "pass"]
    # complete: every instance ran and every planned step was reached (none errored or blocked)
    complete = fatal is None and len(instances) == a.instances and not any(r["outcome"] in ("error", "blocked") for inst in instances for r in inst["results"])
    ok = complete and not failed and not diffs
    report = {"status": "pass" if ok else "fail", "complete": complete, "fatal": fatal, "instances_requested": a.instances,
              "instances": instances, "instance_differences": diffs, "deferred": PINS["deferred"],
              "not_run_note": "Deferred apps were not run. A provider 503, credential_access=false and traces=unavailable are baseline observations, not provider passes.",
              "summary": {"instances": len(instances), "rows": sum(len(i["results"]) for i in instances),
                          "not_pass": len(failed), "instance_differences": len(diffs)}}
    write_report(path, report)
    print("report:", path, report["status"], report["summary"], diffs)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
