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
                    body.len()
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
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, text) in files {
        writer
            .start_file(
                format!("published/{name}"),
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        writer.write_all(text.as_bytes()).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

pub(crate) fn native_archive(name: &str, triple: &str, ext: &str, module: Vec<u8>) -> Vec<u8> {
    let library = format!("neoc-{name}.{ext}");
    let types = format!("types/{name}.d.luau");
    let manifest = serde_json::json!({"name":name,"version":"1.2.3","target":triple,"abi":neoc_abi::ABI,"library":library,"types":types});
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
        Vec::new(),
        flate2::Compression::fast(),
    ));
    for (path, data) in [
        (library.as_str(), module),
        ("manifest.json", manifest.to_string().into_bytes()),
        (types.as_str(), b"return {}".to_vec()),
    ] {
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
    BTreeMap::from([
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
            "/team/tool/archive/binary.zip".into(),
            zip(&[("module.so", "invalid binary")]),
        ),
    ])
}
