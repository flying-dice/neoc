use super::*;

fn variables(pairs: &[(&str, &str)]) -> ProxyVariables {
    ProxyVariables(Some(Arc::new(pairs.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect())))
}

fn chosen(variables: &ProxyVariables, url: &str) -> Option<String> {
    let url = url::Url::parse(url).unwrap();
    variables.proxy_for(&url).unwrap().map(|proxy| format!("{proxy:?}"))
}

/// A connection that cannot be made reads as curl's error buffer: the host as the URL names it (an IPv6 address
/// without its brackets), the port it names or the scheme's, and how long the attempt took.
#[test]
fn a_failed_connection_is_worded_as_curl_words_it() {
    let words = |url: &str, reason: &str| {
        curl_connect_error(&url::Url::parse(url).unwrap(), reason, Duration::from_millis(7))
    };
    assert_eq!(
        words("http://127.0.0.1:1/", "tcp connect error: Connection refused (os error 61)"),
        "Failed to connect to 127.0.0.1 port 1 after 7 ms: Could not connect to server"
    );
    assert_eq!(
        words("https://[::1]/x", "tcp connect error"),
        "Failed to connect to ::1 port 443 after 7 ms: Could not connect to server"
    );
    assert_eq!(
        words("http://nothere.invalid/", "dns error: failed to lookup address information"),
        "Could not resolve host: nothere.invalid"
    );
}

/// A request to a port nothing listens on fails with curl's words, after `network request failed: `.
#[test]
fn a_refused_request_fails_with_curls_words() {
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let lua = neoc_vm_core::make_engine().unwrap();
    set_proxy_variables(&lua, BTreeMap::new());
    lua.globals().set("client", open(&lua).unwrap()).unwrap();
    let main = lua
        .load(format!(
            "local ok, e = pcall(client.request, 'http://127.0.0.1:{port}/')\nrefused = string.gsub(e, '%d+ ms', 'n ms')"
        ))
        .into_function()
        .unwrap();
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(neoc_vm_core::scheduler::Scheduler::run(&lua, main))
        .unwrap();
    let refused: String = lua.globals().get("refused").unwrap();
    assert_eq!(
        refused,
        format!(
            "network request failed: Failed to connect to 127.0.0.1 port {port} after n ms: Could not connect to server"
        )
    );
}

#[test]
fn the_proxy_is_chosen_as_curl_chooses_it() {
    let env = variables(&[("http_proxy", "h:1"), ("HTTPS_PROXY", "s:2"), ("ALL_PROXY", "a:3")]);
    assert!(chosen(&env, "http://x.example/").unwrap().contains("h:1"));
    assert!(chosen(&env, "https://x.example/").unwrap().contains("s:2"));
    assert!(chosen(&env, "ws://x.example/").unwrap().contains("a:3"));
    // curl never reads HTTP_PROXY in upper case
    let upper = variables(&[("HTTP_PROXY", "h:1")]);
    assert_eq!(chosen(&upper, "http://x.example/"), None);
    // lower case wins, and an empty value is unset
    let both = variables(&[("https_proxy", "lower:1"), ("HTTPS_PROXY", "upper:2"), ("all_proxy", "")]);
    assert!(chosen(&both, "https://x.example/").unwrap().contains("lower:1"));
    assert_eq!(chosen(&both, "http://x.example/"), None);
    // a proxy that is not http:// is refused, not silently skipped
    let socks = variables(&[("http_proxy", "socks5://s:1")]);
    assert!(socks.proxy_for(&url::Url::parse("http://x.example/").unwrap()).is_err());
}

/// A proxy address that is not valid is reported by the variable that holds it, never by its value.
#[test]
fn a_bad_proxy_is_named_by_its_variable_not_its_value() {
    for (name, spec) in [
        ("http_proxy", "socks5://user:s3cr3t@s:1"),
        ("HTTPS_PROXY", "http://user:s3cr3t@proxy.example:99999"),
        ("ALL_PROXY", "http://user:s3cr3t@"),
    ] {
        let env = variables(&[(name, spec)]);
        let url = if name == "HTTPS_PROXY" { "https://x.example/" } else { "http://x.example/" };
        let error = env.proxy_for(&url::Url::parse(url).unwrap()).err().unwrap().to_string();
        assert!(error.contains(&format!("`{name}`")), "{error}");
        assert!(!error.contains("s3cr3t") && !error.contains("user"), "{error}");
    }
}

#[test]
fn no_proxy_covers_names_subdomains_addresses_and_ranges() {
    let covers = |list: &str, url: &str| {
        let url = url::Url::parse(url).unwrap();
        no_proxy_covers(list, &url.host().unwrap())
    };
    assert!(covers("*", "http://anything.example/"));
    // as curl: `*` bypasses only as the whole list; among other entries it matches nothing
    assert!(!covers("localhost,*", "http://anything.example/"));
    assert!(!covers("* localhost", "http://10.0.0.1/"));
    assert!(covers("localhost,*", "http://localhost/"));
    assert!(covers("example.com", "http://example.com/"));
    assert!(covers("example.com", "http://www.EXAMPLE.com/"));
    assert!(covers(".example.com", "http://www.example.com/"));
    assert!(!covers("example.com", "http://notexample.com/"));
    assert!(covers("a.invalid, example.com", "http://example.com./"));
    assert!(covers("a.invalid example.com", "http://example.com/"));
    assert!(covers("127.0.0.1", "http://127.0.0.1:8080/"));
    assert!(!covers("127.0.0.1", "http://127.0.0.2/"));
    assert!(covers("10.0.0.0/8", "http://10.1.2.3/"));
    assert!(!covers("10.0.0.0/8", "http://11.1.2.3/"));
    assert!(covers("::1", "http://[::1]/"));
    assert!(covers("[fd00::]/8", "http://[fd12::1]/"));
    assert!(!covers("example.com", "http://127.0.0.1/"));
    let env = variables(&[("http_proxy", "h:1"), ("NO_PROXY", "skip.example")]);
    assert_eq!(chosen(&env, "http://a.skip.example/"), None);
    assert!(chosen(&env, "http://other.example/").is_some());
}
