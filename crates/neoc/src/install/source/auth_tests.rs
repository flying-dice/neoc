#![allow(clippy::unwrap_used)]
use super::*;
use reqwest::{blocking::Request, header::AUTHORIZATION};
use std::{
    io::{BufRead as _, BufReader, Write as _},
    net::TcpListener,
};

/// Requests use only synthetic input. Assertions compare booleans so test output cannot display a header.
fn release(vars: &[(&str, &str)], client: &Client) -> Request {
    let api = ReleaseApi::from_env(|key| {
        vars.iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| (*v).to_owned())
    });
    api.release(client, "example/tool", "tags/v1")
        .build()
        .unwrap()
}

#[test]
fn credentials_are_optional_and_specific_to_the_standard_api() {
    let client = Client::new();
    let tokens = [
        ("GH_TOKEN", "synthetic-cli"),
        ("GITHUB_TOKEN", "synthetic-ci"),
    ];
    let request = release(&tokens, &client);
    assert_eq!(
        request.url().as_str(),
        "https://api.github.com/repos/example/tool/releases/tags/v1"
    );
    assert!(request.headers()[AUTHORIZATION] == "Bearer synthetic-cli");
    assert!(request.headers()[AUTHORIZATION].is_sensitive());
    let fallback = release(&[("GH_TOKEN", ""), tokens[1]], &client);
    assert!(fallback.headers()[AUTHORIZATION] == "Bearer synthetic-ci");
    assert!(!release(&[], &client).headers().contains_key(AUTHORIZATION));
    for base in ["http://127.0.0.1", "https://api.github.com"] {
        let overridden = release(&[tokens[0], ("NEOC_GITHUB_API_URL", base)], &client);
        assert!(!overridden.headers().contains_key(AUTHORIZATION));
    }
}

fn answer(listener: &TcpListener, response: &str) -> bool {
    let (mut socket, _) = listener.accept().unwrap();
    let mut credential = false;
    for line in BufReader::new(socket.try_clone().unwrap()).lines() {
        let line = line.unwrap();
        if line.is_empty() {
            break;
        }
        credential |= line
            .split_once(':')
            .is_some_and(|(name, _)| name.eq_ignore_ascii_case("authorization"));
    }
    socket.write_all(response.as_bytes()).unwrap();
    credential
}

#[test]
fn the_client_strips_the_header_on_a_redirect_and_downloads_assets_anonymously() {
    let origin = TcpListener::bind("127.0.0.1:0").unwrap();
    let other = TcpListener::bind("127.0.0.1:0").unwrap();
    let first = format!("http://{}/metadata", origin.local_addr().unwrap());
    let destination = format!("http://{}/asset", other.local_addr().unwrap());
    let moved = format!(
        "HTTP/1.1 302 Found\r\nLocation: {destination}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    );
    let ok = "HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
    let server = std::thread::spawn(move || {
        [
            answer(&origin, &moved),
            answer(&other, ok),
            answer(&other, ok),
        ]
    });
    let mut github = Github::new().unwrap();
    github.api = ReleaseApi::Github(Some("synthetic-test".into()));
    let mut request = github
        .api
        .release(&github.client, "example/tool", "latest")
        .build()
        .unwrap();
    // Redirect a synthetic authenticated request entirely inside this test's two loopback origins.
    *request.url_mut() = first.parse().unwrap();
    assert!(
        github
            .client
            .execute(request)
            .unwrap()
            .status()
            .is_success()
    );
    assert!(github.bytes(&destination, 4096).unwrap().is_empty());
    assert_eq!(server.join().unwrap(), [true, false, false]);
}
