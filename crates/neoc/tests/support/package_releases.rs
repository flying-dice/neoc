//! Loopback public release host and GitHub-style source archives for package installer tests.
use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader, Cursor, Write},
    net::{TcpListener, TcpStream},
    thread::JoinHandle,
};

#[derive(Debug)]
pub(crate) struct Releases {
    address: String,
    server: Option<JoinHandle<()>>,
}

impl Releases {
    pub(crate) fn url(&self) -> String {
        format!("http://{}", self.address)
    }

    pub(crate) fn new(routes: BTreeMap<String, Vec<u8>>) -> Self {
        Self::serve(routes, None)
    }

    /// Close the selected HTTP response before its advertised body has finished transferring.
    pub(crate) fn serve(routes: BTreeMap<String, Vec<u8>>, interrupted: Option<String>) -> Self {
        Self::before_response(routes, interrupted, |_| {})
    }

    pub(crate) fn before_response(
        routes: BTreeMap<String, Vec<u8>>,
        interrupted: Option<String>,
        before: impl Fn(&str) + Send + 'static,
    ) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let server = std::thread::spawn(move || {
            for socket in listener.incoming() {
                let mut socket = socket.unwrap();
                let mut reader = BufReader::new(socket.try_clone().unwrap());
                let mut first = String::new();
                reader.read_line(&mut first).unwrap();
                let Some(path) = first.split_whitespace().nth(1) else {
                    break;
                };
                let mut credential = false;
                for line in reader.lines() {
                    let header = line.unwrap();
                    if header.is_empty() {
                        break;
                    }
                    credential |= header
                        .split_once(':')
                        .is_some_and(|(key, _)| key.eq_ignore_ascii_case("authorization"));
                }
                before(path);
                let body = routes.get(path);
                let status = if credential {
                    "403 Forbidden"
                } else if body.is_some() {
                    "200 OK"
                } else {
                    "404 Not Found"
                };
                let body = body.map_or(&[][..], Vec::as_slice);
                write!(
                    socket,
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len() + usize::from(interrupted.as_deref() == Some(path))
                )
                .unwrap();
                socket.write_all(body).unwrap();
            }
        });
        Self {
            address,
            server: Some(server),
        }
    }
}
impl Drop for Releases {
    fn drop(&mut self) {
        drop(TcpStream::connect(&self.address).unwrap());
        self.server.take().unwrap().join().unwrap();
    }
}

pub(crate) fn zip(files: &[(&str, &str)]) -> Vec<u8> {
    zip_contents(files)
}

fn zip_contents(files: &[(&str, impl AsRef<[u8]>)]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, text) in files {
        writer
            .start_file(
                format!("published/{name}"),
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        writer.write_all(text.as_ref()).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

pub(crate) fn native_archive(name: &str, triple: &str, ext: &str, module: Vec<u8>) -> Vec<u8> {
    let library = format!("neoc-{name}.{ext}");
    let types = format!("types/{name}.d.luau");
    let manifest = serde_json::json!({"name":name,"version":"1.2.3","target":triple,"abi":neoc_abi::ABI,"library":library,"types":types});
    tar_gz(&[
        (library.as_str(), module),
        ("manifest.json", manifest.to_string().into_bytes()),
        (types.as_str(), b"return {}".to_vec()),
    ])
}

fn tar_gz(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
        Vec::new(),
        flate2::Compression::fast(),
    ));
    for (path, data) in files {
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        tar.append_data(&mut header, path, data.as_slice()).unwrap();
    }

    tar.into_inner().unwrap().finish().unwrap()
}

pub(crate) fn native_routes(
    name: &str,
    triple: &str,
    bytes: Vec<u8>,
    checksum: &str,
) -> BTreeMap<String, Vec<u8>> {
    let archive = format!("neoc-{name}-1.2.3-{triple}.tar.gz");
    let release = serde_json::json!({"tag_name":"v1.2.3","assets":[{"name":archive},{"name":format!("{archive}.sha256")}]});
    let base = format!("/example/{name}/releases/download/v1.2.3");
    BTreeMap::from([
        (
            format!("/repos/example/{name}/releases/tags/v1.2.3"),
            release.to_string().into_bytes(),
        ),
        (
            format!("{base}/{archive}.sha256"),
            format!("{checksum}  {archive}\n").into_bytes(),
        ),
        (format!("{base}/{archive}"), bytes),
    ])
}

pub(crate) fn incomplete() -> BTreeMap<String, Vec<u8>> {
    let mut routes = BTreeMap::from([
        (
            "/repos/team/tool/releases/tags/v1".into(),
            br#"{"tag_name":"v2","assets":[]}"#.to_vec(),
        ),
        (
            "/repos/team/tool/releases/tags/v3".into(),
            b"bad metadata".to_vec(),
        ),
        ("/team/tool/archive/main.zip".into(), b"not a zip".to_vec()),
        (
            "/team/tool/archive/extra-separator.zip".into(),
            zip(&[("src//init.luau", "return 1")]),
        ),
        (
            "/team/tool/archive/binary.zip".into(),
            zip(&[("module.so", "invalid binary")]),
        ),
    ]);
    routes.insert(
        "/team/tool/archive/corrupt.zip".into(),
        b"PK\x03\x04".to_vec(),
    );
    for (pin, manifest) in [
        ("syntax", "return { unfinished ="),
        ("shape", "return {package={dependencies={}}}"),
        (
            "local",
            "return {package={name='tool',dependencies={ink={sourceKind='local',source='./ink',rev='v1'}}}}",
        ),
        (
            "other-host",
            "return {package={name='tool',dependencies={ink={sourceKind='github',source='https://example.org/team/ink',rev='v1'}}}}",
        ),
        (
            "invalid-alias",
            "return {package={name='tool',dependencies={['ink colour']={sourceKind='github',source='https://github.com/team/ink',rev='v1'}}}}",
        ),
    ] {
        routes.insert(
            format!("/team/tool/archive/{pin}.zip"),
            zip(&[("loom.config.luau", manifest)]),
        );
    }
    routes
}

pub(crate) fn undecodable(document: &str) -> BTreeMap<String, Vec<u8>> {
    match document {
        "a source manifest" => BTreeMap::from([(
            "/example/ink/archive/v1.zip".into(),
            zip_contents(&[("loom.config.luau", [0xff])]),
        )]),
        "a native checksum" => {
            let triple = "x86_64-unknown-linux-gnu";
            let mut routes = native_routes("colour", triple, Vec::new(), "");
            let sum = format!(
                "/example/colour/releases/download/v1.2.3/neoc-colour-1.2.3-{triple}.tar.gz.sha256"
            );
            routes.insert(sum, vec![0xff]);
            routes
        }
        _ => panic!("unknown release document: {document}"),
    }
}

#[cfg(target_os = "linux")]
pub(crate) const LIMIT_OPEN_FILES: &str = "ulimit -n 4 || exit 2; exec \"$@\"";
pub(crate) fn damaged_native(defect: &str) -> BTreeMap<String, Vec<u8>> {
    const TRIPLE: &str = "x86_64-unknown-linux-gnu";
    const BASE: &str = "neoc-colour-1.2.3-x86_64-unknown-linux-gnu.tar.gz";
    let metadata = "/repos/example/colour/releases/tags/v1.2.3";
    let checksum = format!("/example/colour/releases/download/v1.2.3/{BASE}.sha256");
    let manifest = serde_json::json!({"name":"colour","version":"1.2.3","target":TRIPLE,
        "abi":neoc_abi::ABI,"library":"neoc-colour.so","types":"types/colour.d.luau"});
    let mut files = [
        ("manifest.json", manifest.to_string().into_bytes()),
        ("neoc-colour.so", b"this file is text".to_vec()),
        ("types/colour.d.luau", b"return {}".to_vec()),
    ];
    let bytes = match defect {
        "an uncompressed archive" => b"uncompressed".to_vec(),
        "a truncated archive" => vec![0x1f, 0x8b, 0x08],
        _ => {
            match defect {
                "an unreadable manifest" => files[0].1 = b"{".to_vec(),
                "a stale release manifest" => {
                    let mut stale = manifest;
                    stale["version"] = "1.2.2".into();
                    files[0].1 = stale.to_string().into_bytes();
                }
                "an absent library" => files[1].0 = "README.txt",
                _ => {}
            }
            tar_gz(&files)
        }
    };
    let digest = neoc_package::ntar::sha256_hex(&bytes);
    let mut routes = native_routes("colour", TRIPLE, bytes, &digest);
    let assets = match defect {
        "only a health report" => Some(vec!["neoc-health-v1.json".to_owned()]),
        "only a checksum" => Some(vec![format!("{BASE}.sha256")]),
        "no published checksum" => Some(vec![BASE.to_owned()]),
        "an invalid library name" => Some(vec![BASE.replace("colour", "3colour")]),
        "an oversized checksum" => {
            routes.insert(checksum, vec![b' '; 4097]);
            None
        }
        "a stale checksum" => {
            routes.insert(checksum, format!("{}  {BASE}", "0".repeat(64)).into_bytes());
            None
        }
        "another archive's digest" => {
            routes.insert(checksum, format!("{digest}  another.tar.gz").into_bytes());
            None
        }
        "a Linux archive"
        | "an uncompressed archive"
        | "a truncated archive"
        | "an unreadable manifest"
        | "a stale release manifest"
        | "an absent library"
        | "a text library" => None,
        other => panic!("unknown release fixture: {other}"),
    };
    if let Some(assets) = assets {
        let assets = assets
            .into_iter()
            .map(|name| serde_json::json!({"name":name}))
            .collect::<Vec<_>>();
        routes.insert(
            metadata.into(),
            serde_json::json!({"tag_name":"v1.2.3","assets":assets})
                .to_string()
                .into_bytes(),
        );
    }
    routes
}
#[cfg(unix)]
pub(crate) fn ink_with_sample() -> Vec<u8> {
    zip(&[
        ("init.luau", "return 'ink'"),
        ("samples/colours.txt", &"x".repeat(3 * 1024 * 1024)),
    ])
}

#[cfg(unix)]
pub(crate) const LIMIT_FILE_SIZE: &str = "trap '' XFSZ; ulimit -f 2048 || exit 2; exec \"$@\"";

pub(crate) fn drawing_graph(problem: &str) -> BTreeMap<String, Vec<u8>> {
    let pigment =
        "name='pigment',sourceKind='github',source='https://github.com/example/pigment',rev='v1'";
    let deps = match problem {
        "two sources sharing one install folder" => format!(
            "first={{{pigment}}}, second={{{}}}",
            pigment.replace("example/pigment", "other/pigment")
        ),
        "a dependency shadowing its root alias" => format!("Drawing={{{pigment}}}"),
        "too many files across its releases" => format!("pigment={{{pigment}}}"),
        other => panic!("unknown graph fixture: {other}"),
    };
    let drawing = format!("return {{package={{name='drawing',dependencies={{{deps}}}}}}}");
    let mut routes = BTreeMap::from([
        (
            "/example/drawing/archive/v1.zip".into(),
            zip(&[("loom.config.luau", &drawing), ("init.luau", "return {}")]),
        ),
        (
            "/other/pigment/archive/v1.zip".into(),
            zip(&[("init.luau", "return 'blue'")]),
        ),
    ]);
    let pigment = if problem == "too many files across its releases" {
        let names = (0..neoc_package::MAX_ENTRIES - 1)
            .map(|n| format!("colour{n}.luau"))
            .collect::<Vec<_>>();
        let files = names
            .iter()
            .map(|name| (name.as_str(), "return {}"))
            .collect::<Vec<_>>();
        zip(&files)
    } else {
        zip(&[("init.luau", "return 'red'")])
    };
    routes.insert("/example/pigment/archive/v1.zip".into(), pigment);
    routes
}
