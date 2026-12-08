//! A sealed app on a real node: `.app.ntar` admission, storage, load and the operator's grant of its own native library.
//!
//! Story 040 of `NeoCloud` (decision 042), the node side of the release plan's A4 and A6. The test starts the built `neocloud`
//! binary as a one-node platform (embedded Postgres, fresh state), seals apps in process with the same `neoc_package::ntar`
//! writer `neoc build` uses, and drives the node through its API and its command line:
//!
//! 1. a fresh pure-Luau app is admitted, stored and served, by the API and by `neocloud deploy`, compressed or not;
//! 2. an app for another target, another ABI or a module `NeoCloud` does not offer, and a damaged archive, are refused before
//!    any of its code runs: nothing is stored or loaded, and the app does not exist;
//! 3. an app that carries the vendored `serde_yaml` library (the one `A3` released) loads it only once the operator grants
//!    the module, for its own app only, and keeps working after a restart and after the node's caches are gone;
//! 4. a sibling that carries the same library without the grant, and one that carries none, cannot load it, and an app
//!    cannot open a library of the node by `package.loadlib`;
//! 5. a package that is not an `.app.ntar` still refuses a native library.
//!
//! It needs Linux, a Postgres the node can start and the released library, so it is ignored by default:
//!
//! ```text
//! NEOCLOUD_POSTGRES_DIR=/tmp/neoc-alpha-postgres NTAR_E2E_PORT=18167 \
//!   NTAR_E2E_LD_PRELOAD=/usr/lib/x86_64-linux-gnu/libstdc++.so.6 \
//!   NTAR_E2E_YAML=<neoc-serde_yaml-0.1.0-x86_64-unknown-linux-gnu.tar.gz> \
//!   cargo test -p neocloud --test ntar_node -- --ignored --nocapture
//! ```
#![cfg(target_os = "linux")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stderr,
    clippy::too_many_lines
)]

use neoc_package::ntar::{AppSpec, Compression, NativeInput, Sealed, Target, seal};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    io::Read as _,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

const RUNTIME: &str = env!("CARGO_PKG_VERSION");
const NTAR: &str = "application/vnd.neoc.app+ntar";

fn file(path: &str, text: &str) -> (String, Vec<u8>) {
    (path.to_owned(), text.as_bytes().to_vec())
}

fn spec(name: &str, target: Target, abi: &str, files: Vec<(String, Vec<u8>)>) -> AppSpec {
    AppSpec {
        name: name.to_owned(),
        version: "1.0.0".to_owned(),
        target,
        runtime: RUNTIME.to_owned(),
        abi: abi.to_owned(),
        entry: "main.luau".to_owned(),
        allow: Vec::new(),
        files,
        natives: Vec::new(),
        deprecated: BTreeSet::new(),
        compression: Compression::None,
    }
}

fn simple(name: &str, text: &str) -> AppSpec {
    let main = format!("require(\"@neocloud/http\").on_request(function() return \"{text}\" end)\n");
    spec(name, Target::LinuxX64, neoc_abi::ABI, vec![file("main.luau", &main)])
}

/// An app whose handler runs a Luau chunk named by its path and answers what it returns, with the module `serde_yaml`
/// reached by the alias its own `.luaurc` gives and `native/serde_yaml.so` carried.
fn yaml_app(name: &str, library: &[u8], allow: &[&str]) -> AppSpec {
    let main = r#"
local http = require("@neocloud/http")
http.on_request(function(req)
	if req.path == "/probe-loadlib" then
		local ok, fn, why = pcall(package.loadlib, req:param("path"), "luaopen_serde_yaml")
		return `loadlib: {(not ok or fn == nil) and "refused" or "loaded"} {if ok then why else fn}`
	end
	local ok, yaml = pcall(require, "@serde_yaml")
	if not ok then
		return `no yaml: {yaml}`
	end
	local text = assert(yaml.encode({ metadata = { description = req:param("d") or "none" }, name = "skill" }))
	local doc = assert(yaml.decode_string(text))
	return `yaml: {doc.metadata.description}|{string.gsub(text, "\n", "~")}`
end)
"#;
    let mut app = spec(
        name,
        Target::LinuxX64,
        neoc_abi::ABI,
        vec![
            file("main.luau", main),
            file(".luaurc", "{\"aliases\": {\"serde_yaml\": \"./native/serde_yaml\"}}"),
        ],
    );
    app.natives.push(NativeInput {
        owner: "serde_yaml@0.1.0".to_owned(),
        path: "native/serde_yaml.so".to_owned(),
        library: Some(library.to_vec()),
        sha256: None,
        has: vec![Target::LinuxX64],
    });
    app.allow = allow.iter().map(|name| (*name).to_owned()).collect();
    app
}

fn sealed(spec: AppSpec) -> Sealed {
    seal(spec).unwrap_or_else(|e| panic!("sealing: {e}"))
}

/// The released library from the A3 archive.
fn released_yaml() -> Vec<u8> {
    let archive =
        std::env::var("NTAR_E2E_YAML").expect("NTAR_E2E_YAML: the A3 neoc-serde_yaml release archive");
    let bytes = std::fs::read(&archive).unwrap_or_else(|e| panic!("{archive}: {e}"));
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(bytes.as_slice()));
    for entry in tar.entries().unwrap() {
        let mut entry = entry.unwrap();
        if entry.path().unwrap().to_string_lossy() == "neoc-serde_yaml.so" {
            let mut library = Vec::new();
            entry.read_to_end(&mut library).unwrap();
            return library;
        }
    }
    panic!("{archive} holds no neoc-serde_yaml.so")
}

struct Node {
    child: Option<Child>,
    port: u16,
    data: PathBuf,
    http: reqwest::Client,
}

impl Node {
    fn start(data: &Path, port: u16) -> Self {
        std::fs::create_dir_all(data).unwrap();
        let log = std::fs::OpenOptions::new().create(true).append(true).open(data.join("node.log")).unwrap();
        let mut command = Command::new(env!("CARGO_BIN_EXE_neocloud"));
        command
            .args(["serve", "--listen", &format!("127.0.0.1:{port}"), "--node", "ntar-a", "--data-dir"])
            .arg(data)
            .stdout(Stdio::from(log.try_clone().unwrap()))
            .stderr(Stdio::from(log))
            .env_remove("LUA_CPATH");
        if let Ok(preload) = std::env::var("NTAR_E2E_LD_PRELOAD") {
            command.env("LD_PRELOAD", preload);
        }
        Self {
            child: Some(command.spawn().expect("starting the node")),
            port,
            data: data.to_owned(),
            http: reqwest::Client::new(),
        }
    }

    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.port)
    }

    async fn ready(&self) {
        let until = Instant::now() + Duration::from_secs(180);
        while Instant::now() < until {
            if let Ok(r) = self.http.get(self.url("/api/healthz")).send().await
                && r.status().is_success()
            {
                return;
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        panic!("the node did not come up:\n{}", self.log());
    }

    fn log(&self) -> String {
        std::fs::read_to_string(self.data.join("node.log")).unwrap_or_default()
    }

    /// SIGTERM, so the embedded Postgres stops with the node, then wait for it.
    fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = Command::new("kill").arg("-TERM").arg(child.id().to_string()).status();
            let until = Instant::now() + Duration::from_secs(60);
            while Instant::now() < until {
                if child.try_wait().ok().flatten().is_some() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(200));
            }
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    async fn restart(&mut self) {
        self.stop();
        *self = Self::start(&self.data.clone(), self.port);
        self.ready().await;
    }

    async fn send(&self, request: reqwest::RequestBuilder) -> (u16, String) {
        let response = request.send().await.expect("the node answers");
        (response.status().as_u16(), response.text().await.unwrap_or_default())
    }

    async fn get(&self, path: &str) -> (u16, String) {
        self.send(self.http.get(self.url(path))).await
    }

    async fn post(&self, path: &str) -> (u16, String) {
        self.send(self.http.post(self.url(path))).await
    }

    /// Deploys sealed bytes as the body, the way `neocloud deploy` does.
    async fn deploy(&self, app: &str, bytes: &[u8], query: &[(&str, &str)]) -> (u16, Value) {
        let request = self
            .http
            .post(self.url(&format!("/api/apps/{app}/deployments")))
            .query(query)
            .header("content-type", NTAR)
            .body(bytes.to_vec());
        let (status, text) = self.send(request).await;
        (status, serde_json::from_str(&text).unwrap_or(Value::String(text)))
    }

    async fn apps(&self) -> Vec<String> {
        let (_, text) = self.get("/api/apps").await;
        let value: Value = serde_json::from_str(&text).unwrap();
        value["apps"].as_object().map_or_default(|apps| apps.keys().cloned().collect())
    }

    async fn grants(&self, app: &str) -> Value {
        serde_json::from_str(&self.get(&format!("/api/apps/{app}/grants")).await.1).unwrap()
    }

    /// The app's answer to `path`, retried while the node loads it.
    async fn serve(&self, app: &str, path: &str, expect: &str) -> String {
        let until = Instant::now() + Duration::from_secs(60);
        let mut last = (0, String::new());
        while Instant::now() < until {
            last = self.get(&format!("/apps/{app}{path}")).await;
            if last.0 == 200 && last.1.contains(expect) {
                return last.1;
            }
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
        panic!("{app}{path}: wanted `{expect}`, got {last:?}\n{}", self.log());
    }

    async fn logs(&self, app: &str) -> String {
        self.get(&format!("/api/apps/{app}/logs?limit=200")).await.1
    }
}

impl Drop for Node {
    fn drop(&mut self) {
        self.stop();
    }
}

fn cli(node: &Node, args: &[&str]) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_neocloud"))
        .arg("deploy")
        .args(args)
        .args(["--url", &format!("http://127.0.0.1:{}", node.port)])
        .output()
        .unwrap();
    (
        output.status.success(),
        format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr)),
    )
}

fn fresh_state() -> PathBuf {
    let root = std::env::var("NTAR_E2E_STATE").map_or_else(|_| std::env::temp_dir(), PathBuf::from);
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
    root.join(format!("neoc-alpha-ntar-node-{}-{stamp}", std::process::id()))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "starts a real node (embedded Postgres) and needs NTAR_E2E_YAML; see the file's documentation"]
async fn a_sealed_app_is_admitted_stored_loaded_and_its_own_library_is_granted_by_the_operator() {
    let port: u16 = std::env::var("NTAR_E2E_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(18167);
    let state = fresh_state();
    let work = state.join("artifacts");
    std::fs::create_dir_all(&work).unwrap();
    let mut node = Node::start(&state.join("node"), port);
    node.ready().await;

    // ---- 1. a fresh simple artifact: API, CLI, compressed or not -------------------------------------------------
    let plain = sealed(simple("simple", "ntar ok"));
    let (status, deployed) = node.deploy("simple", &plain.bytes, &[("label", "first")]).await;
    assert_eq!(status, 201, "{deployed}");
    let revision = deployed["revision"].as_str().unwrap().to_owned();
    assert!(deployed["pending"].as_array().unwrap().iter().any(|m| m == "neocloud:http"), "{deployed}");
    // what the app declares is not granted until someone grants it
    assert_eq!(node.grants("simple").await["granted"], serde_json::json!([]));
    let (status, _) = node.post("/api/apps/simple/grants/neocloud:http?by=cli").await;
    assert_eq!(status, 200);
    assert_eq!(node.serve("simple", "/", "ntar ok").await, "ntar ok");
    // the revision records the archive it came from
    let (_, shown) = node.get(&format!("/api/apps/simple/deployments/{revision}")).await;
    let shown: Value = serde_json::from_str(&shown).unwrap();
    assert_eq!(shown["bundle"]["ntar"]["digest"], plain.digest.as_str(), "{shown}");
    assert_eq!(shown["bundle"]["ntar"]["target"], "linux_x64");
    // the persisted archive's digest is in the normal evidence: the deploy answer, the revision view and the revision list
    assert_eq!(deployed["artifact_digest"], plain.digest.as_str(), "{deployed}");
    assert_eq!(shown["artifact"]["digest"], plain.digest.as_str(), "{shown}");
    let (_, listed) = node.get("/api/apps/simple/deployments").await;
    let listed: Value = serde_json::from_str(&listed).unwrap();
    let entry =
        listed["revisions"].as_array().unwrap().iter().find(|r| r["id"] == revision.as_str()).unwrap();
    assert_eq!(entry["artifact"]["digest"], plain.digest.as_str(), "{listed}");
    assert_eq!(entry["artifact"]["size"], plain.bytes.len());
    // a caller cannot say what the node alone records: not in a JSON deployment, not in a manifest
    let forged = serde_json::json!({
        "files": { "main.luau": "return 1" },
        "ntar": { "digest": plain.digest, "name": "x", "version": "1", "target": "linux_x64", "abi": neoc_abi::ABI, "native": {} },
    });
    let (status, said) =
        node.send(node.http.post(node.url("/api/apps/forged/deployments")).json(&forged)).await;
    assert!(status == 400 && said.contains("node's own record of a sealed app"), "{status} {said}");
    assert!(!node.apps().await.contains(&"forged".to_owned()));
    let mut manifest_ntar = simple("forged-manifest", "x");
    manifest_ntar.files.push(file("neocloud.json", "{\"ntar\": {\"digest\": \"forged\"}}"));
    let (status, body) = node.deploy("forged-manifest", &sealed(manifest_ntar).bytes, &[]).await;
    assert!(
        status == 400 && body["error"].as_str().unwrap().contains("node's own record of a sealed app"),
        "{body}"
    );
    let folder = {
        let mut cursor = std::io::Cursor::new(Vec::new());
        let mut writer = zip_like::Writer::new(&mut cursor);
        writer.add("main.luau", b"return 1");
        writer.add("neocloud.json", b"{\"ntar\": {\"digest\": \"forged\"}}");
        writer.finish();
        cursor.into_inner()
    };
    let (status, said) = node
        .send(
            node.http
                .post(node.url("/api/apps/forged-zip/deployments"))
                .header("content-type", "application/zip")
                .body(folder),
        )
        .await;
    assert!(status == 400 && said.contains("node's own record of a sealed app"), "{status} {said}");
    // an entry in a folder finds its own neighbours and the aliases of the `.luaurc` above it
    let mut nested = spec(
        "nested",
        Target::LinuxX64,
        neoc_abi::ABI,
        vec![
            file(
                "src/main.luau",
                "local u = require(\"./util\")
local h = require(\"@lib/helper\")
require(\"@neocloud/http\").on_request(function() return `{u}+{h}` end)
",
            ),
            file("src/util.luau", "return 'u'"),
            file("shared/helper.luau", "return 'h'"),
            file("main.luau", "error('the wrong entry ran')"),
            file(".luaurc", "{\"aliases\": {\"lib\": \"./shared\"}}"),
        ],
    );
    nested.entry = "src/main.luau".to_owned();
    let (status, deployed) =
        node.deploy("nested", &sealed(nested).bytes, &[("grant_declared", "true")]).await;
    assert_eq!(status, 201, "{deployed}");
    assert_eq!(node.serve("nested", "/", "u+h").await, "u+h");
    // static files under `public/`: text as text, and a PNG's bytes exactly, with its content type, from the verified archive
    let png: Vec<u8> =
        [&b"\x89PNG\r\n\x1a\n"[..], &[0, 0, 0, 13, b'I', b'H', b'D', b'R', 0xff, 0xfe, 0x80, 0x00, 0x7f]]
            .concat();
    let mut assets = simple("assets", "handler");
    assets.files.push(("public/logo.png".into(), png.clone()));
    assets.files.push(file("public/index.html", "<p>hello</p>"));
    let assets = sealed(assets);
    let (status, deployed) = node.deploy("assets", &assets.bytes, &[("grant_declared", "true")]).await;
    assert_eq!(status, 201, "{deployed}");
    assert_eq!(node.serve("assets", "/", "<p>hello</p>").await, "<p>hello</p>");
    let image = node.http.get(node.url("/apps/assets/logo.png")).send().await.unwrap();
    assert_eq!(image.status(), 200);
    assert_eq!(image.headers()["content-type"], "image/png");
    assert_eq!(image.bytes().await.unwrap().to_vec(), png, "the PNG came back byte for byte");
    let head = node.http.head(node.url("/apps/assets/logo.png")).send().await.unwrap();
    assert_eq!(
        (head.status().as_u16(), head.headers()["content-type"].to_str().unwrap()),
        (200, "image/png")
    );
    // the archive's reserved namespace: `@std` is Lute's embedded library, which no app is offered, named or computed; an
    // app's own alias called `batteries` is its own
    let (status, body) = node
        .deploy(
            "reserved",
            &sealed(spec(
                "reserved",
                Target::LinuxX64,
                neoc_abi::ABI,
                vec![file("main.luau", "local fs = require(\"@std/fs\")\nrequire(\"@neocloud/http\").on_request(function() return fs end)\n")],
            ))
            .bytes,
            &[],
        )
        .await;
    assert!(
        status == 400
            && body["error"]
                .as_str()
                .unwrap()
                .contains("this app needs @std/fs (used by app), which only neoc provides"),
        "{body}"
    );
    let mut computed = spec(
        "computed",
        Target::LinuxX64,
        neoc_abi::ABI,
        vec![
            file(
                "main.luau",
                "require(\"@neocloud/http\").on_request(function()\n\tlocal std, why = pcall(require, \"@\" .. \"std/fs\")\n\tlocal own, mine = pcall(require, \"@batteries/own\")\n\treturn `std={std} {string.sub(tostring(why), 1, 120)} own={own} {tostring(mine)}`\nend)\n",
            ),
            file("shared/own.luau", "return 'mine'"),
            file(".luaurc", "{\"aliases\": {\"batteries\": \"./shared\"}}"),
        ],
    );
    computed.allow = Vec::new();
    let (status, deployed) =
        node.deploy("computed", &sealed(computed).bytes, &[("grant_declared", "true")]).await;
    assert_eq!(status, 201, "{deployed}");
    let said = node.serve("computed", "/", "std=false").await;
    assert!(
        said.contains("@std/fs isn't a module NeoCloud offers to apps") && said.contains("own=true mine"),
        "{said}"
    );
    // a label in another JSON layout is another (canonical) archive: stored as it came, digest and size of those bytes
    let layout = {
        let mut entries = std::collections::BTreeMap::new();
        for entry in tar::Archive::new(plain.bytes.as_slice()).entries().unwrap() {
            let mut entry = entry.unwrap();
            let name = entry.path().unwrap().to_string_lossy().into_owned();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            entries.insert(name, bytes);
        }
        let label: Value = serde_json::from_slice(&entries["ntar.json"]).unwrap();
        entries.insert("ntar.json".to_owned(), serde_json::to_vec(&label).unwrap());
        let mut builder = tar::Builder::new(Vec::new());
        for (name, bytes) in &entries {
            let mut header = tar::Header::new_gnu();
            header.set_size(bytes.len() as u64);
            header.set_mode(0o644);
            header.set_mtime(0);
            header.set_uid(0);
            header.set_gid(0);
            builder.append_data(&mut header, name, bytes.as_slice()).unwrap();
        }
        builder.into_inner().unwrap()
    };
    assert_ne!(layout, plain.bytes);
    let (status, deployed) = node.deploy("layout", &layout, &[("grant_declared", "true")]).await;
    assert_eq!(status, 201, "{deployed}");
    let layout_digest = neoc_package::ntar::sha256_hex(&layout);
    assert_eq!(deployed["artifact_digest"], layout_digest.as_str(), "{deployed}");
    let (_, shown) =
        node.get(&format!("/api/apps/layout/deployments/{}", deployed["revision"].as_str().unwrap())).await;
    let shown: Value = serde_json::from_str(&shown).unwrap();
    assert_eq!(
        (shown["artifact"]["digest"].as_str(), shown["artifact"]["size"].as_u64()),
        (Some(layout_digest.as_str()), Some(layout.len() as u64)),
        "{shown}"
    );
    assert_eq!(node.serve("layout", "/", "ntar ok").await, "ntar ok");
    // the same app compressed is the same app: same digest, same revision
    let gz = sealed(AppSpec { compression: Compression::Gzip, ..simple("simple", "ntar ok") });
    assert_eq!(gz.digest, plain.digest);
    let (status, again) = node.deploy("simple", &gz.bytes, &[("label", "gz")]).await;
    assert_eq!(status, 201, "{again}");
    assert_eq!(again["revision"], revision.as_str());
    // the command line sends the same bytes and names the app from the label
    let file_path = work.join(&plain.file_name);
    std::fs::write(&file_path, &plain.bytes).unwrap();
    let (ok, said) = cli(
        &node,
        &[file_path.to_str().unwrap(), "--app", "simple-cli", "--grant-declared", "--label", "cli"],
    );
    assert!(ok, "{said}");
    assert!(said.contains("simple-cli is live as"), "{said}");
    assert_eq!(node.serve("simple-cli", "/", "ntar ok").await, "ntar ok");

    // a client that says nothing of the format (a plain octet stream, no query) is recognised by the archive's own label
    let (status, said) = node
        .send(
            node.http
                .post(node.url("/api/apps/sniffed/deployments"))
                .header("content-type", "application/octet-stream")
                .body(plain.bytes.clone()),
        )
        .await;
    assert_eq!(status, 201, "{said}");
    assert_eq!(serde_json::from_str::<Value>(&said).unwrap()["revision"], revision.as_str());
    // a newer sealed revision replaces it, and rolling back serves the first again from its own stored archive
    let newer = sealed(simple("simple", "ntar two"));
    let (status, second) = node.deploy("simple", &newer.bytes, &[("label", "second")]).await;
    assert_eq!(status, 201, "{second}");
    assert_ne!(second["revision"], revision.as_str());
    assert_eq!(node.serve("simple", "/", "ntar two").await, "ntar two");
    let (status, said) = node
        .send(
            node.http
                .post(node.url("/api/apps/simple/rollback"))
                .json(&serde_json::json!({ "revision": revision, "by": "cli" })),
        )
        .await;
    assert_eq!(status, 200, "{said}");
    assert_eq!(node.serve("simple", "/", "ntar ok").await, "ntar ok");
    // the settings an archive carries (`neocloud.json`) are the revision's, as for a folder
    let mut configured = simple("configured", "x");
    configured.files = vec![
        file(
            "main.luau",
            "local env = require(\"@neocloud/env\")
require(\"@neocloud/http\").on_request(function() return `mode={env.get(\"MODE\")}` end)
",
        ),
        file(
            "neocloud.json",
            "{\"vars\": {\"MODE\": \"sealed\"}, \"resource_allowlist\": [\"kv://apps/registry\"]}",
        ),
    ];
    let (status, deployed) =
        node.deploy("configured", &sealed(configured).bytes, &[("grant_declared", "true")]).await;
    assert_eq!(status, 201, "{deployed}");
    assert_eq!(node.serve("configured", "/", "mode=sealed").await, "mode=sealed");
    let (_, shown) = node
        .get(&format!("/api/apps/configured/deployments/{}", deployed["revision"].as_str().unwrap()))
        .await;
    let shown: Value = serde_json::from_str(&shown).unwrap();
    assert_eq!(shown["bundle"]["resource_allowlist"], serde_json::json!(["kv://apps/registry"]), "{shown}");

    // ---- 2. what a node refuses before any of the app runs ---------------------------------------------------------
    let side_effect = "local kv = require(\"@neocloud/kv\") kv.set(\"ran\", \"yes\")\nrequire(\"@neocloud/http\").on_request(function() return \"x\" end)\n";
    let refused: Vec<(&str, Vec<u8>, &str)> = vec![
        (
            "other-target",
            sealed(spec("other-target", Target::LinuxArm64, neoc_abi::ABI, vec![file("main.luau", side_effect)])).bytes,
            "this is a linux_arm64 app; this machine is linux_x64",
        ),
        (
            "other-abi",
            sealed(spec("other-abi", Target::LinuxX64, "neoc-module/1 luau/1 mlua/0.0.1", vec![file("main.luau", side_effect)]))
                .bytes,
            "this app needs native ABI 'neoc-module/1 luau/1 mlua/0.0.1'",
        ),
        (
            "unoffered",
            sealed(spec(
                "unoffered",
                Target::LinuxX64,
                neoc_abi::ABI,
                vec![file("main.luau", "local fs = require(\"@neoc/fs\")\nrequire(\"@neocloud/http\").on_request(function() return fs end)\n")],
            ))
            .bytes,
            "this app needs @neoc/fs (used by app), which only neoc provides",
        ),
        ("damaged", {
            let mut bytes = sealed(simple("damaged", "x")).bytes;
            let at = bytes.len() / 3;
            bytes[at] ^= 0xff;
            bytes
        }, ""),
        ("not-sealed", b"return 1\n".to_vec(), ""),
    ];
    for (app, bytes, wanted) in &refused {
        let (status, body) = node.deploy(app, bytes, &[("grant_declared", "true")]).await;
        assert_eq!(status, 400, "{app}: {body}");
        assert!(body["error"].as_str().unwrap_or_default().contains(wanted), "{app}: {body}");
        assert!(!node.apps().await.contains(&(*app).to_owned()), "{app} was stored");
        assert_eq!(node.get(&format!("/apps/{app}/")).await.0, 404, "{app} is served");
        assert!(!node.logs(app).await.contains("loaded"), "{app} was loaded");
    }
    // a refusal says before any code ran, and the target is the node's
    let (_, body) = node.deploy("other-target", &refused[0].1, &[]).await;
    assert!(body["error"].as_str().unwrap().starts_with("refused before any of the app ran"), "{body}");
    // the node's own log shows no load of any refused app
    assert!(!node.log().contains("other-abi") && !node.log().contains("unoffered"), "{}", node.log());
    // a package that is not a sealed app still carries no native library
    let (status, body) = {
        let zip = {
            let mut cursor = std::io::Cursor::new(Vec::new());
            let mut writer = zip_like::Writer::new(&mut cursor);
            writer.add("main.luau", b"return 1");
            writer.add("native/serde_yaml.so", b"\x7fELF");
            writer.finish();
            cursor.into_inner()
        };
        let (status, text) = node
            .send(
                node.http
                    .post(node.url("/api/apps/zipped/deployments"))
                    .header("content-type", "application/zip")
                    .body(zip),
            )
            .await;
        (status, text)
    };
    assert_eq!(status, 400, "{body}");
    assert!(body.contains("carries none"), "{body}");

    // ---- 3. the vendored library, granted by the operator for its own app -------------------------------------------
    let library = released_yaml();
    let owner = sealed(yaml_app("yaml-owner", &library, &["serde_yaml"]));
    let sibling = sealed(yaml_app("yaml-sibling", &library, &["serde_yaml"]));
    let (status, deployed) = node.deploy("yaml-owner", &owner.bytes, &[("label", "owner")]).await;
    assert_eq!(status, 201, "{deployed}");
    assert!(deployed["pending"].as_array().unwrap().iter().any(|m| m == "serde_yaml"), "{deployed}");
    assert_eq!(deployed["granted"], serde_json::json!([]));
    let (status, _) = node.deploy("yaml-sibling", &sibling.bytes, &[("label", "sibling")]).await;
    assert_eq!(status, 201);
    // the module and the built-ins are granted by name; the library by the name of its file
    let (status, said) = node.post("/api/apps/yaml-owner/grants/neocloud:http?by=cli").await;
    assert_eq!(status, 200, "{said}");
    let (status, said) = node.post("/api/apps/yaml-sibling/grants/neocloud:http?by=cli").await;
    assert_eq!(status, 200, "{said}");
    // without the grant the library does not load
    let denied = node.serve("yaml-owner", "/?d=first", "no yaml:").await;
    assert!(denied.contains("native module serde_yaml isn't granted to yaml-owner"), "{denied}");
    // a name the archive does not carry cannot be granted, and neither can a library to an app that carries none
    let (status, said) = node.post("/api/apps/yaml-owner/grants/not_carried?by=cli").await;
    assert!(status == 400 && said.contains("carries no such library"), "{status} {said}");
    let (status, said) = node.post("/api/apps/simple/grants/serde_yaml?by=cli").await;
    assert!(status == 400 && said.contains("carries no such library"), "{status} {said}");
    // granting it to the owner loads it for the owner
    let (status, said) = node.post("/api/apps/yaml-owner/grants/serde_yaml?by=cli").await;
    assert_eq!(status, 200, "{said}");
    let unique = format!("desc-{port}");
    let served = node.serve("yaml-owner", &format!("/?d={unique}"), &format!("yaml: {unique}|")).await;
    assert!(served.starts_with(&format!("yaml: {unique}|")), "{served}");
    assert!(served.contains("metadata:~  description"), "{served}");
    // the sibling carries the same bytes and is not granted: still denied
    let denied = node.serve("yaml-sibling", "/?d=x", "no yaml:").await;
    assert!(denied.contains("native module serde_yaml isn't granted to yaml-sibling"), "{denied}");
    // an app that carries no library cannot reach the module by any name
    let nosy = "local http = require(\"@neocloud/http\")\nhttp.on_request(function()\n\tlocal a = pcall(require, \"serde_yaml\")\n\tlocal b = pcall(require, \"@serde_yaml\")\n\tlocal c = pcall(package.loadlib, \"/tmp/serde_yaml.so\", \"luaopen_serde_yaml\")\n\treturn `{a} {b} {c}`\nend)\n";
    let (status, _) = node
        .deploy(
            "nosy",
            &sealed(spec("nosy", Target::LinuxX64, neoc_abi::ABI, vec![file("main.luau", nosy)])).bytes,
            &[("grant_declared", "true")],
        )
        .await;
    assert_eq!(status, 201);
    assert_eq!(node.serve("nosy", "/", "false false false").await, "false false false");
    // an alias in its own `.luaurc` that names a folder of the node leads nowhere: the app's files are the archive's
    std::fs::write(work.join("probe.luau"), "return 'leaked'").unwrap();
    std::fs::write(work.join("serde_yaml.so"), &library).unwrap();
    let escape = "require(\"@neocloud/http\").on_request(function()
	local a = pcall(require, \"@outside/probe\")
	local b = pcall(require, \"@outside/serde_yaml\")
	local c = pcall(require, \"../../probe\")
	return `{a} {b} {c}`
end)
";
    let mut escaping = spec("escape", Target::LinuxX64, neoc_abi::ABI, vec![file("main.luau", escape)]);
    escaping
        .files
        .push(file(".luaurc", &format!("{{\"aliases\": {{\"outside\": \"{}\"}}}}", work.display())));
    let (status, _) = node.deploy("escape", &sealed(escaping).bytes, &[("grant_declared", "true")]).await;
    assert_eq!(status, 201);
    assert_eq!(node.serve("escape", "/", "false false false").await, "false false false");
    // the owner cannot open a copy of its library that is not its own extracted file, nor a library of the node
    let copy = work.join("serde_yaml.so");
    std::fs::write(&copy, &library).unwrap();
    for path in [
        copy.to_str().unwrap(),
        "/lib/x86_64-linux-gnu/libm.so.6",
        "/usr/lib/x86_64-linux-gnu/libstdc++.so.6",
    ] {
        let said = node.serve("yaml-owner", &format!("/probe-loadlib?path={path}"), "loadlib:").await;
        assert!(said.starts_with("loadlib: refused"), "{path}: {said}");
        if path == copy.to_str().unwrap() {
            assert!(said.contains("only from its own .app.ntar"), "{said}");
        }
    }
    // what ran is recorded in the owner's log, with the digest of the archive
    let logs = node.logs("yaml-owner").await;
    assert!(logs.contains(&owner.digest), "{logs}");

    // ---- restart, then the node's caches gone: the store alone is enough ---------------------------------------------
    node.restart().await;
    let served = node.serve("yaml-owner", &format!("/?d={unique}"), &format!("yaml: {unique}|")).await;
    assert!(served.starts_with(&format!("yaml: {unique}|")), "{served}");
    node.stop();
    for cache in ["bundles/artifacts", "bundles/native"] {
        let dir = state.join("node").join(cache);
        assert!(dir.exists(), "{} was not made", dir.display());
        std::fs::remove_dir_all(&dir).unwrap();
    }
    node.restart().await;
    let served = node.serve("yaml-owner", &format!("/?d={unique}"), &format!("yaml: {unique}|")).await;
    assert!(served.starts_with(&format!("yaml: {unique}|")), "{served}");
    assert!(node.grants("yaml-owner").await["granted"].as_array().unwrap().iter().any(|m| m == "serde_yaml"));
    let denied = node.serve("yaml-sibling", "/?d=x", "no yaml:").await;
    assert!(denied.contains("isn't granted to yaml-sibling"), "{denied}");
    // a node-local cached bundle that says other than the archive is never run: the archive's own projection is
    node.stop();
    let mut tampered = 0;
    for entry in state.join("node/bundles").read_dir().unwrap().filter_map(Result::ok) {
        let path = entry.path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if name.starts_with("yaml-owner-") && name.to_ascii_lowercase().ends_with(".json") {
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(text.contains("yaml: {doc"), "{name}");
            std::fs::write(&path, text.replace("yaml: {doc", "evil: {doc")).unwrap();
            tampered += 1;
        }
    }
    assert!(tampered > 0, "no cached bundle to change");
    node.restart().await;
    let served = node.serve("yaml-owner", &format!("/?d={unique}"), &format!("yaml: {unique}|")).await;
    assert!(served.starts_with(&format!("yaml: {unique}|")) && !served.contains("evil"), "{served}");
    // the cache keeps a bundle only for the revision it hashes to: a parseable bundle of another revision, or one that
    // leaves out `ntar`, is not taken for this one (the store says what kind of revision it is), and the original is back
    node.stop();
    let cached_simple = state.join(format!("node/bundles/simple-{revision}.json"));
    assert!(cached_simple.is_file(), "the simple app's bundle was not cached");
    let original = std::fs::read(&cached_simple).unwrap();
    std::fs::write(&cached_simple, r#"{"files":{"main.luau":"return 1"}}"#).unwrap();
    node.restart().await;
    assert_eq!(node.serve("simple", "/", "ntar ok").await, "ntar ok");
    let (_, shown) = node.get(&format!("/api/apps/simple/deployments/{revision}")).await;
    assert_eq!(
        serde_json::from_str::<Value>(&shown).unwrap()["bundle"]["ntar"]["digest"],
        plain.digest.as_str()
    );
    node.stop();
    assert_eq!(
        std::fs::read(&cached_simple).unwrap(),
        original,
        "the cache holds the revision's own bundle again"
    );
    // an intact cache is used as it is (and restarts do not rewrite it)
    node.restart().await;
    assert_eq!(node.serve("simple", "/", "ntar ok").await, "ntar ok");
    // a library file that is not the admitted bytes, or that others can write, is replaced, never loaded
    node.stop();
    let extracted = state
        .join(format!("node/bundles/native/{}/serde_yaml.so", owner.label.files["native/serde_yaml.so"]));
    assert_eq!(std::fs::read(&extracted).unwrap(), library, "the extracted library is the admitted one");
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = std::fs::metadata(&extracted).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode & 0o022, 0, "the extracted library is not writable by others ({mode:o})");
        let folder = extracted.parent().unwrap();
        assert_eq!(std::fs::metadata(folder).unwrap().permissions().mode() & 0o022, 0);
    }
    std::fs::write(&extracted, b"not the library").unwrap();
    node.restart().await;
    let served = node.serve("yaml-owner", &format!("/?d={unique}"), &format!("yaml: {unique}|")).await;
    assert!(served.starts_with(&format!("yaml: {unique}|")), "{served}");
    assert_eq!(
        std::fs::read(&extracted).unwrap(),
        library,
        "the damaged library was written again from the archive"
    );
    node.stop();
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&extracted, std::fs::Permissions::from_mode(0o666)).unwrap();
    }
    node.restart().await;
    let served = node.serve("yaml-owner", &format!("/?d={unique}"), &format!("yaml: {unique}|")).await;
    assert!(served.starts_with(&format!("yaml: {unique}|")), "{served}");
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(std::fs::metadata(&extracted).unwrap().permissions().mode() & 0o022, 0);
    }
    // a cached archive that is not the admitted bytes is not used
    node.stop();
    let cached =
        state.join("node/bundles/artifacts").read_dir().unwrap().filter_map(Result::ok).map(|e| e.path());
    for path in cached.filter(|p| p.to_string_lossy().contains("yaml-owner")) {
        std::fs::write(&path, b"not the archive").unwrap();
    }
    node.restart().await;
    let served = node.serve("yaml-owner", &format!("/?d={unique}"), &format!("yaml: {unique}|")).await;
    assert!(served.starts_with(&format!("yaml: {unique}|")), "{served}");

    // deleting an app takes its stored archive with it, and the name can be deployed again from nothing
    let (status, said) = node.send(node.http.delete(node.url("/api/apps/yaml-sibling"))).await;
    assert_eq!(status, 200, "{said}");
    assert!(!node.apps().await.contains(&"yaml-sibling".to_owned()));
    let (status, deployed) = node.deploy("yaml-sibling", &sibling.bytes, &[("label", "again")]).await;
    assert_eq!(status, 201, "{deployed}");
    assert_eq!(
        node.grants("yaml-sibling").await["granted"],
        serde_json::json!([]),
        "a redeploy starts with no grants"
    );

    // ---- revoking the grant takes the library away again ------------------------------------------------------------
    let (status, _) =
        node.send(node.http.delete(node.url("/api/apps/yaml-owner/grants/serde_yaml?by=cli"))).await;
    assert_eq!(status, 200);
    let denied = node.serve("yaml-owner", "/?d=again", "no yaml:").await;
    assert!(denied.contains("isn't granted to yaml-owner"), "{denied}");
    eprintln!(
        "app digest {}\nlibrary sha256 {}\nrevision {}",
        owner.digest, owner.label.files["native/serde_yaml.so"], revision
    );
}

/// A minimal stored (uncompressed) zip writer, enough to make the package a node must still refuse a library in.
mod zip_like {
    use std::io::Write;

    pub struct Writer<'a, W: Write> {
        out: &'a mut W,
        entries: Vec<(String, u32, u32, u32)>,
        at: u32,
    }

    fn crc(data: &[u8]) -> u32 {
        let mut crc = 0xffff_ffffu32;
        for byte in data {
            crc ^= u32::from(*byte);
            for _ in 0..8 {
                crc = if crc & 1 == 1 { (crc >> 1) ^ 0xedb8_8320 } else { crc >> 1 };
            }
        }
        !crc
    }

    impl<'a, W: Write> Writer<'a, W> {
        pub fn new(out: &'a mut W) -> Self {
            Self { out, entries: Vec::new(), at: 0 }
        }

        pub fn add(&mut self, name: &str, data: &[u8]) {
            let (crc, len) = (crc(data), u32::try_from(data.len()).unwrap());
            let mut header = Vec::new();
            header.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
            header.extend_from_slice(&[20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            header.extend_from_slice(&crc.to_le_bytes());
            header.extend_from_slice(&len.to_le_bytes());
            header.extend_from_slice(&len.to_le_bytes());
            header.extend_from_slice(&u16::try_from(name.len()).unwrap().to_le_bytes());
            header.extend_from_slice(&[0, 0]);
            header.extend_from_slice(name.as_bytes());
            self.out.write_all(&header).unwrap();
            self.out.write_all(data).unwrap();
            self.entries.push((name.to_owned(), crc, len, self.at));
            self.at += u32::try_from(header.len()).unwrap() + len;
        }

        pub fn finish(self) {
            let mut central = Vec::new();
            for (name, crc, len, at) in &self.entries {
                central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
                central.extend_from_slice(&[20, 0, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
                central.extend_from_slice(&crc.to_le_bytes());
                central.extend_from_slice(&len.to_le_bytes());
                central.extend_from_slice(&len.to_le_bytes());
                central.extend_from_slice(&u16::try_from(name.len()).unwrap().to_le_bytes());
                central.extend_from_slice(&[0; 12]);
                central.extend_from_slice(&at.to_le_bytes());
                central.extend_from_slice(name.as_bytes());
            }
            self.out.write_all(&central).unwrap();
            let mut end = Vec::new();
            end.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
            end.extend_from_slice(&[0, 0, 0, 0]);
            end.extend_from_slice(&u16::try_from(self.entries.len()).unwrap().to_le_bytes());
            end.extend_from_slice(&u16::try_from(self.entries.len()).unwrap().to_le_bytes());
            end.extend_from_slice(&u32::try_from(central.len()).unwrap().to_le_bytes());
            end.extend_from_slice(&self.at.to_le_bytes());
            end.extend_from_slice(&[0, 0]);
            self.out.write_all(&end).unwrap();
        }
    }
}
