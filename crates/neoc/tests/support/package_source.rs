//! Installer errors at the package source and HTTP client boundaries.
use super::{Cli, fixtures, serve};
use cucumber::given;

#[given(regex = r"^the package host has (a source manifest|a native checksum) with invalid UTF-8$")]
fn undecodable_document(cli: &mut Cli, document: String) {
    serve(cli, fixtures::undecodable(&document));
}

#[given("the GitHub API credential cannot form an HTTP header")]
fn unusable_api_credential(cli: &mut Cli) {
    cli.env.push(("GH_TOKEN".into(), "fixture\nonly".into()));
}

#[cfg(target_os = "linux")]
#[cucumber::when("I install a package with four available file descriptors")]
fn unavailable_client(cli: &mut Cli) {
    cli.run_path(
        "/bin/sh".into(),
        &[
            "-c".into(),
            fixtures::LIMIT_OPEN_FILES.into(),
            "sh".into(),
            super::super::neoc_binary().display().to_string(),
            "install".into(),
            "example/ink".into(),
        ],
    );
}
