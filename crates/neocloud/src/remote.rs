//! The commands that talk to a running node: `deploy`, `apps`, `logs`, `secret` and `rollback`.

#![allow(clippy::print_stdout)]

use crate::{
    cli::SecretAction,
    client::{Client, Grant},
    terminal::{paint, print_line},
};
use serde_json::json;
use std::{
    io::{BufRead as _, IsTerminal as _, Read as _, Write as _},
    path::Path,
    time::Duration,
};

pub async fn deploy(
    client: &Client,
    url: &str,
    dir: &Path,
    label: &str,
    grant: Grant,
    app: Option<&str>,
) -> anyhow::Result<()> {
    let deployed = client.deploy(dir, label, grant, app).await?;
    println!("{} {} is live as {}", paint("32", "✓"), deployed.app, deployed.revision);
    print_live_url(client, url, &deployed.app).await;
    if !deployed.pending.is_empty() {
        offer_grants(client, &deployed.app, &deployed.pending).await?;
    }
    Ok(())
}

/// Deploy a sealed `.app.ntar`: read and checked here, admitted by the node before any of the app runs.
pub async fn deploy_ntar(
    client: &Client,
    url: &str,
    file: &Path,
    label: &str,
    grant: Grant,
    app: Option<&str>,
    modules: &[String],
) -> anyhow::Result<()> {
    let (bytes, name) = crate::package::read_ntar(file)?;
    let app = app.map_or(name, str::to_owned);
    let app = client.app(&app).map_err(|e| anyhow::anyhow!("{e}: pass --app"))?;
    let deployed = client.deploy_ntar(&app, bytes, label, grant, modules).await?;
    println!("{} {} is live as {}", paint("32", "✓"), deployed.app, deployed.revision);
    print_live_url(client, url, &deployed.app).await;
    if !deployed.pending.is_empty() {
        println!(
            "{} {} declares modules that aren't granted: {}",
            paint("33", "!"),
            deployed.app,
            deployed.pending.join(", ")
        );
        println!("  grant them with --grant <name> or --grant-declared, or in the console (Environment)");
    }
    Ok(())
}

/// The app declares modules it hasn't been granted, so it can't use them yet: ask once (when there is a person to ask)
/// whether to grant them, otherwise say how.
async fn offer_grants(client: &Client, app: &str, pending: &[String]) -> anyhow::Result<()> {
    let list = pending.join(", ");
    println!("{} {app} declares modules that aren't granted: {list}", paint("33", "!"));
    if std::io::stdin().is_terminal() {
        print!("  Grant them to {app}? [y/N] ");
        std::io::stdout().flush()?;
        let mut answer = String::new();
        std::io::stdin().lock().read_line(&mut answer)?;
        if matches!(answer.trim().to_lowercase().as_str(), "y" | "yes") {
            client
                .send(
                    "POST",
                    &format!("/api/apps/{app}/grants"),
                    Some(json!({ "modules": pending, "by": "cli" })),
                )
                .await?;
            println!("{} granted {list} to {app}", paint("32", "✓"));
            return Ok(());
        }
    }
    println!("  grant them with `neocloud deploy --grant-declared`, or in the console (Environment)");
    Ok(())
}

pub async fn rollback(client: &Client, app: &str, revision: &str, accept: bool) -> anyhow::Result<()> {
    let body = json!({ "revision": revision, "accept": accept, "by": "cli" });
    let result = client.send("POST", &format!("/api/apps/{app}/rollback"), Some(body)).await?;
    if result["held"] == true {
        let extra = result["extra"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| m.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        println!(
            "{} {revision} needs {extra}, which {app} isn't granted: it waits for approval and the live revision keeps serving",
            paint("33", "!")
        );
        println!("  grant them and roll back with `neocloud rollback {app} {revision} --accept`");
    } else {
        println!("{} {app} is live as {revision}", paint("32", "✓"));
    }
    Ok(())
}

/// Every app, by its qualified name; with `--namespace`, only that namespace's.
pub async fn apps(client: &Client) -> anyhow::Result<()> {
    let result = client.send("GET", "/api/projects", None).await?;
    let projects: Vec<_> = result["projects"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        // a node from before namespaces sends no `namespace` and no `app`: its apps are the default namespace's
        .filter(|p| {
            client
                .namespace()
                .is_none_or(|namespace| p["namespace"].as_str().unwrap_or_default() == namespace)
        })
        .collect();
    if projects.is_empty() {
        match client.namespace() {
            Some(namespace) => {
                println!(
                    "no apps in the {namespace} namespace yet: `neocloud deploy <dir> --namespace {namespace}`"
                );
            }
            None => println!("no apps yet: `neocloud deploy <dir>`"),
        }
    }
    for project in projects {
        let name = project["app"].as_str().or_else(|| project["name"].as_str()).unwrap_or_default();
        let revision = project["revision"].as_str().unwrap_or("not deployed");
        let label = project["label"].as_str().unwrap_or_default();
        println!("{:<24} {}  {}", paint("1", name), revision, paint("2", label));
    }
    Ok(())
}

pub async fn delete_app(client: &Client, app: &str, force: bool) -> anyhow::Result<()> {
    let result = client.send("DELETE", &format!("/api/apps/{app}?force={force}"), None).await?;
    println!("deleted {app}");
    for binder in result["unbound"].as_array().into_iter().flatten().filter_map(|b| b.as_str()) {
        println!("{}", paint("2", &format!("  forced past: {binder}")));
    }
    Ok(())
}

pub async fn logs(client: &Client, app: &str, follow: bool) -> anyhow::Result<()> {
    let mut after = 0;
    loop {
        for line in client.log_lines(app, after, 200).await? {
            print_line(None, &line);
            after = line["id"].as_i64().unwrap_or(after);
        }
        if !follow {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(700)).await;
    }
}

pub async fn secret(action: SecretAction) -> anyhow::Result<()> {
    match action {
        SecretAction::Set { app, name, value, remote } => {
            let app = remote.client()?.app(&app)?;
            let value = if let Some(value) = value {
                value
            } else {
                let mut value = String::new();
                std::io::stdin().read_to_string(&mut value)?;
                value.trim_end_matches(['\n', '\r']).to_owned()
            };
            remote
                .client()?
                .send("PUT", &format!("/api/apps/{app}/secrets/{name}"), Some(json!({ "value": value })))
                .await?;
            println!("{} set {name} on {app}", paint("32", "✓"));
        }
        SecretAction::List { app, remote } => {
            let app = remote.client()?.app(&app)?;
            let result = remote.client()?.send("GET", &format!("/api/apps/{app}/secrets"), None).await?;
            for name in result["secrets"].as_array().into_iter().flatten() {
                println!("{}", name.as_str().unwrap_or_default());
            }
        }
        SecretAction::Delete { app, name, remote } => {
            let app = remote.client()?.app(&app)?;
            remote.client()?.send("DELETE", &format!("/api/apps/{app}/secrets/{name}"), None).await?;
            println!("{} deleted {name} from {app}", paint("32", "✓"));
        }
    }
    Ok(())
}

/// Print where `app` (qualified) answers once deployed: on its namespace's own listener when the node has one (its
/// public URL, or plain HTTP at the node's host and the listener's port, by the bare name), so the app's own absolute
/// links stay in its namespace; otherwise `/apps/<app>/` on the node at `url`. When the node can't say which listeners
/// it has, no URL is printed: the main listener's could send the app's links to another namespace.
async fn print_live_url(client: &Client, url: &str, app: &str) {
    // printed, so never with the control API's credentials
    let shown = without_credentials(url);
    let base = shown.trim_end_matches('/');
    let (namespace, name) = (neocloud_domain::app::namespace_of(app), neocloud_domain::app::bare(app));
    if namespace.is_empty() {
        println!("  {base}/apps/{app}/");
        return;
    }
    // the error isn't repeated: it names the control URL, which may carry credentials
    let Ok(platform) = client.send("GET", "/api/platform", None).await else {
        println!(
            "{} the node didn't say where the {namespace} namespace is served: open the app on that namespace's listener",
            paint("33", "!")
        );
        return;
    };
    // only a node that lists its listeners can say this namespace has none (a proxy's fallback page says nothing)
    let Some(listeners) = platform["namespaces"].as_object() else {
        println!(
            "{} the node didn't list where its namespaces are served: open the app on the {namespace} namespace's listener",
            paint("33", "!")
        );
        return;
    };
    let listener = listeners.get(namespace).unwrap_or(&serde_json::Value::Null);
    if let Some(public) = listener["url"].as_str() {
        println!("  {public}/apps/{name}/");
    } else if let Some(port) = listener["port"].as_u64().and_then(|port| u16::try_from(port).ok())
        && let Ok(mut node) = reqwest::Url::parse(base)
        && node.set_scheme("http").is_ok()
        && node.set_port(Some(port)).is_ok()
        // only the host and the listener's port: never the control API's credentials
        && node.set_username("").is_ok()
        && node.set_password(None).is_ok()
    {
        node.set_path(&format!("/apps/{name}/"));
        println!("  {node}");
    } else {
        println!("  {base}/apps/{app}/");
    }
}

/// `url` with any user and password taken out, for printing.
fn without_credentials(url: &str) -> String {
    match reqwest::Url::parse(url) {
        Ok(mut parsed) if !parsed.username().is_empty() || parsed.password().is_some() => {
            let _ = parsed.set_username("");
            let _ = parsed.set_password(None);
            parsed.to_string()
        }
        _ => url.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::without_credentials;

    #[test]
    fn a_printed_url_never_carries_credentials() {
        assert_eq!(without_credentials("http://admin:s3cret@node:8080"), "http://node:8080/");
        assert_eq!(without_credentials("http://node:8080"), "http://node:8080");
    }
}
