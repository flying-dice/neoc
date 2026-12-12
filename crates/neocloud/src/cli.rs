//! The command line: `serve` and `dev` run a node; `init` writes an app from a template; `deploy`, `install`, `apps`,
//! `logs`, `secret` and `rollback` talk to a node's control API (`--url`/`NEOCLOUD_URL`, `--token`/`NEOCLOUD_TOKEN`).
//! They name an app by its name, `<namespace>~<app>` for one in a namespace, or by its bare name with
//! `--namespace`/`NEOCLOUD_NAMESPACE`.
//!
//! An app is a directory: its `.luau` modules, everything under `public/` (served as static files), and an optional
//! `neocloud.json` with `app` (the name; the directory's name otherwise), `entry`, `apis` (the modules the app
//! `require`s), `vars`, `crons` and `queues`.

use crate::{
    client::{Client, Grant},
    config::{Config, NodeArgs},
    dev, init, remote,
};
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "neocloud",
    version,
    about = "Hot-deploy Luau apps onto the neoc VM: one binary from a laptop to a multi-node cluster",
    after_help = "Run with no command to serve a node. Start an app with `neocloud init my-app && neocloud dev my-app`."
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Run a node: the console, control API, MCP and every app (the default command)
    Serve(NodeArgs),
    /// Run a local node (embedded Postgres in ./.neocloud), deploy app directories and redeploy them on every save
    Dev {
        #[command(flatten)]
        args: NodeArgs,
        /// App directories [default: the current directory, when it holds a main.luau]
        dirs: Vec<PathBuf>,
    },
    /// Write a new app directory from a template
    Init {
        /// The directory to create; its name is the app's name
        dir: PathBuf,
        /// The template (an example bundled in the binary)
        #[arg(short, long, default_value = "hello")]
        template: String,
        /// Write into a directory that already has files
        #[arg(long)]
        force: bool,
    },
    /// Deploy an app directory and make it live on every node
    Deploy {
        /// The app: a directory, a .zip, a .tar.gz, a bundle file (`neoc bundle`) or a sealed `<name>-<version>-<target>.app.ntar`
        /// (`.gz` or not) [default: the current directory]
        dir: Option<PathBuf>,
        /// The app to deploy to, `<namespace>~<app>` for one in a namespace (default: the manifest's `app`, the folder's
        /// or file's name, or for an .app.ntar the name in its label)
        #[arg(long)]
        app: Option<String>,
        /// For an .app.ntar: grant these as well, naming a module the node offers or a native library the archive
        /// carries (repeatable, or comma-separated). Nothing the archive asks for is granted without this or
        /// --grant-declared.
        #[arg(long, value_delimiter = ',')]
        grant: Vec<String>,
        /// A label for this revision
        #[arg(short, long, default_value = "deploy")]
        label: String,
        /// Grant the app the modules its neocloud.json declares in "apis" (otherwise they stay pending, and you are
        /// asked when this is a terminal)
        #[arg(long)]
        grant_declared: bool,
        #[command(flatten)]
        remote: Remote,
    },
    /// Install a configured release by name, or a package into an existing app
    Install {
        name: String,
        /// Target app for a neoc package dependency
        #[arg(long)]
        app: Option<String>,
        /// App source project used to resolve and seal the dependency (default: current directory)
        #[arg(long, requires = "app")]
        dir: Option<PathBuf>,
        #[command(flatten)]
        remote: Remote,
    },
    /// List the apps and their live revisions (`apps rm <app>` deletes one)
    Apps {
        #[command(subcommand)]
        action: Option<AppsAction>,
        #[command(flatten)]
        remote: Remote,
    },
    /// Print an app's logs
    Logs {
        app: String,
        /// Keep printing new lines
        #[arg(short, long)]
        follow: bool,
        #[command(flatten)]
        remote: Remote,
    },
    /// Manage an app's secrets (write-only: values are never read back)
    Secret {
        #[command(subcommand)]
        action: SecretAction,
    },
    /// Make an earlier revision live again
    Rollback {
        app: String,
        revision: String,
        /// Grant the modules the revision needs when it is held for approval, and roll back
        #[arg(long)]
        accept: bool,
        #[command(flatten)]
        remote: Remote,
    },
}

#[derive(Subcommand, Debug)]
pub enum AppsAction {
    /// Delete an app and everything it owns: revisions, grants, logs, KV, its SQL schema and role, queues, its source
    Rm {
        app: String,
        /// Delete even while other apps bind what it shares (their bindings then fail when used)
        #[arg(long)]
        force: bool,
        #[command(flatten)]
        remote: Remote,
    },
}

#[derive(Subcommand, Debug)]
pub enum SecretAction {
    /// Set a secret (the value from the argument, or from stdin)
    Set {
        app: String,
        name: String,
        value: Option<String>,
        #[command(flatten)]
        remote: Remote,
    },
    /// List the secret names
    List {
        app: String,
        #[command(flatten)]
        remote: Remote,
    },
    /// Delete a secret
    Delete {
        app: String,
        name: String,
        #[command(flatten)]
        remote: Remote,
    },
}

#[derive(clap::Args, Debug, Clone)]
pub struct Remote {
    /// The node (or load balancer) to talk to [default: `NEOCLOUD_URL`, else `http://127.0.0.1:8080`]
    #[arg(long)]
    pub url: Option<String>,
    /// The control API token [default: `NEOCLOUD_TOKEN`]
    #[arg(long)]
    pub token: Option<String>,
    /// The namespace of the app the command names: a bare name is the app in it (`<namespace>~<app>`). Without the
    /// flag, `NEOCLOUD_NAMESPACE` (read once both places this flag can go are known, so a flag always wins)
    #[arg(long, value_parser = namespace)]
    pub namespace: Option<String>,
}

/// A namespace: 1-16 lowercase letters and digits, starting with a letter (empty: none).
/// A namespace given with `--namespace`: never empty, so a script's empty variable can't send a command to the default
/// namespace's app.
fn namespace(text: &str) -> Result<String, String> {
    if neocloud_domain::app::valid_namespace(text) {
        Ok(text.to_owned())
    } else {
        Err("use a namespace of 1-16 lowercase letters and digits, starting with a letter".to_owned())
    }
}

impl Remote {
    /// These settings, with what the parent command was given (`apps --url … --namespace dev rm notes`) wherever this
    /// one gives nothing: the node, the token and the namespace. Two different values for one setting are refused, so
    /// a destructive command never falls back to another node or the default namespace.
    pub fn with_settings_of(mut self, parent: &Self) -> anyhow::Result<Self> {
        fn merged(name: &str, own: &mut Option<String>, parent: Option<&String>) -> anyhow::Result<()> {
            match (own.as_ref(), parent) {
                (Some(mine), Some(theirs)) if mine != theirs => {
                    anyhow::bail!("--{name} is given twice, with two values: give one")
                }
                (None, Some(theirs)) => *own = Some(theirs.clone()),
                _ => {}
            }
            Ok(())
        }
        merged("url", &mut self.url, parent.url.as_ref())?;
        merged("token", &mut self.token, parent.token.as_ref())?;
        merged("namespace", &mut self.namespace, parent.namespace.as_ref())?;
        Ok(self)
    }

    /// The node to talk to: `--url`, else `NEOCLOUD_URL` (read once both command levels are known, so a flag always
    /// wins), else `http://127.0.0.1:8080` only when that variable is absent: a blank or unreadable one is refused, so
    /// a script's unset variable never sends a command to whatever node answers on this machine.
    pub fn url(&self) -> anyhow::Result<String> {
        if let Some(url) = &self.url {
            anyhow::ensure!(!url.trim().is_empty(), "--url is blank: give the node's URL");
            return Ok(url.clone());
        }
        match std::env::var("NEOCLOUD_URL") {
            Ok(url) if url.trim().is_empty() => {
                anyhow::bail!("NEOCLOUD_URL is blank: unset it, or give the node's URL")
            }
            Ok(url) => Ok(url),
            Err(std::env::VarError::NotPresent) => Ok("http://127.0.0.1:8080".to_owned()),
            Err(std::env::VarError::NotUnicode(_)) => anyhow::bail!("NEOCLOUD_URL isn't text"),
        }
    }

    /// The client for these settings: the namespace flag, else `NEOCLOUD_NAMESPACE`, checked as the flag is (an empty
    /// value, one that isn't a namespace or one that isn't text is refused rather than read as the default namespace;
    /// only an absent variable means the default namespace).
    pub fn client(&self) -> anyhow::Result<Client> {
        let namespace = match &self.namespace {
            Some(flag) => Some(flag.clone()),
            None => match std::env::var("NEOCLOUD_NAMESPACE") {
                // empty is refused rather than unset: a CI job exporting an unset variable must not reach production
                Ok(value) if value.is_empty() => {
                    anyhow::bail!("NEOCLOUD_NAMESPACE is empty: unset it for the default namespace")
                }
                Ok(value) => Some(namespace(&value).map_err(|e| anyhow::anyhow!("NEOCLOUD_NAMESPACE: {e}"))?),
                Err(std::env::VarError::NotPresent) => None,
                Err(std::env::VarError::NotUnicode(_)) => anyhow::bail!("NEOCLOUD_NAMESPACE isn't text"),
            },
        };
        let token =
            self.token.clone().or_else(|| std::env::var("NEOCLOUD_TOKEN").ok().filter(|v| !v.is_empty()));
        Ok(Client::new(&self.url()?, token).in_namespace(namespace))
    }
}

impl Cli {
    /// `neocloud` alone, or followed only by flags, means `neocloud serve`.
    pub fn parse_with_default() -> Self {
        let mut args: Vec<String> = std::env::args().collect();
        let first = args.get(1).map(String::as_str);
        let is_flag_for_serve =
            first.is_some_and(|a| a.starts_with("--") && !matches!(a, "--help" | "--version"));
        if first.is_none() || is_flag_for_serve {
            args.insert(1, "serve".to_owned());
        }
        Self::parse_from(args)
    }
}

pub async fn run(cli: Cli) -> anyhow::Result<()> {
    match cli.command {
        Command::Serve(args) => crate::serve(Config::from_args(args)?, None).await,
        Command::Dev { args, dirs } => dev::run(args, dirs).await,
        Command::Init { dir, template, force } => init::run(&dir, &template, force),
        Command::Deploy { dir, label, grant_declared, app, grant: modules, remote } => {
            let grant = if grant_declared { Grant::Declared("cli") } else { Grant::Nothing };
            if let Some(file) = dir.as_deref().filter(|path| crate::package::is_ntar(path)) {
                return remote::deploy_ntar(
                    &remote.client()?,
                    &remote.url()?,
                    file,
                    &label,
                    grant,
                    app.as_deref(),
                    &modules,
                )
                .await;
            }
            remote::deploy(
                &remote.client()?,
                &remote.url()?,
                &dir.unwrap_or_else(|| PathBuf::from(".")),
                &label,
                grant,
                app.as_deref(),
            )
            .await
        }
        Command::Install { name, app, dir, remote } => {
            let client = remote.client()?;
            // a configured release is installed by its app's name; a package goes into the app `--app` names
            let (name, app) = match app {
                Some(app) => (name, Some(client.app(&app)?)),
                None => (client.app(&name)?, None),
            };
            crate::install::run(&client, &name, app.as_deref(), dir.as_deref()).await
        }
        Command::Apps { action: None, remote } => remote::apps(&remote.client()?).await,
        Command::Apps { action: Some(AppsAction::Rm { app, force, remote }), remote: apps } => {
            // `apps --namespace dev rm notes` and `apps rm notes --namespace dev` both mean dev~notes
            let client = remote.with_settings_of(&apps)?.client()?;
            remote::delete_app(&client, &client.app(&app)?, force).await
        }
        Command::Logs { app, follow, remote } => {
            let client = remote.client()?;
            remote::logs(&client, &client.app(&app)?, follow).await
        }
        Command::Secret { action } => remote::secret(action).await,
        Command::Rollback { app, revision, accept, remote } => {
            let client = remote.client()?;
            remote::rollback(&client, &client.app(&app)?, &revision, accept).await
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rm_namespace(args: &[&str]) -> anyhow::Result<Option<String>> {
        let cli = Cli::try_parse_from(args)?;
        let Command::Apps { action: Some(AppsAction::Rm { remote, .. }), remote: apps } = cli.command else {
            anyhow::bail!("not apps rm")
        };
        Ok(remote.with_settings_of(&apps)?.namespace)
    }

    #[test]
    fn apps_rm_takes_the_namespace_before_or_after_rm() {
        assert_eq!(
            rm_namespace(&["neocloud", "apps", "--namespace", "dev", "rm", "notes"]).unwrap().as_deref(),
            Some("dev")
        );
        assert_eq!(
            rm_namespace(&["neocloud", "apps", "rm", "notes", "--namespace", "dev"]).unwrap().as_deref(),
            Some("dev")
        );
        assert_eq!(rm_namespace(&["neocloud", "apps", "rm", "notes"]).unwrap(), None);
        assert!(
            rm_namespace(&["neocloud", "apps", "--namespace", "qa", "rm", "notes", "--namespace", "dev"])
                .is_err()
        );
        // an empty flag (a script's unset variable) is refused, never read as the default namespace
        assert!(rm_namespace(&["neocloud", "apps", "rm", "notes", "--namespace", ""]).is_err());
    }

    #[test]
    fn apps_rm_talks_to_the_node_given_before_or_after_rm() {
        let node = |args: &[&str]| -> anyhow::Result<(String, Option<String>)> {
            let cli = Cli::try_parse_from(args)?;
            let Command::Apps { action: Some(AppsAction::Rm { remote, .. }), remote: apps } = cli.command
            else {
                anyhow::bail!("not apps rm")
            };
            let merged = remote.with_settings_of(&apps)?;
            Ok((merged.url()?, merged.token))
        };
        let before =
            node(&["neocloud", "apps", "--url", "http://dev:1", "--token", "t", "rm", "notes"]).unwrap();
        assert_eq!(before, ("http://dev:1".to_owned(), Some("t".to_owned())));
        let after = node(&["neocloud", "apps", "rm", "notes", "--url", "http://dev:1"]).unwrap();
        assert_eq!(after.0, "http://dev:1");
        assert!(
            node(&["neocloud", "apps", "--url", "http://a:1", "rm", "notes", "--url", "http://b:1"]).is_err()
        );
    }
}
