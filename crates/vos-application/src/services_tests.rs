//! Use-case tests for `AppService` against the in-memory port fakes.

use crate::{
    ports::{InstalledApp, InstalledAppStore, ServerEvent},
    services::AppStatus,
    testing::Fakes,
    AppError,
};
use serde_json::json;
use vos_domain::{Actor, AgentId, AgentIdentity, AppId, DomainError, QualifiedToolName, ToolGrant};

fn agent(grants: Vec<ToolGrant>) -> AgentIdentity {
    AgentIdentity { id: AgentId("claude".into()), name: "Claude".into(), grants }
}

#[tokio::test]
async fn install_verifies_files_then_wires_data_runtime_tools_and_announces() {
    let f = Fakes::new();
    let url = f.add_app("notes", &[("add_note", "x")]);
    let svc = f.service();
    let id = svc.install_from_url(&url).await.unwrap();
    assert_eq!(id.as_str(), "notes");
    assert_eq!(f.registry.names(), vec!["notes__add_note".to_string()]);
    assert_eq!(f.events.take(), vec![ServerEvent::AppInstalled(id.clone())]);
    assert_eq!(f.store.opened_with_migrations("notes"), Some(1));
    assert!(matches!(svc.install_from_url(&url).await, Err(AppError::AlreadyInstalled(_))));
    let rec = f.installed.records();
    assert_eq!(
        (rec[0].source_url.as_str(), rec[0].enabled, rec[0].installed_at_ms),
        (url.as_str(), true, 1_000)
    );
}

#[tokio::test]
async fn the_package_carries_only_the_bundled_entry() {
    let f = Fakes::new();
    let url =
        f.add_app_with("calc", &[("t", "x")], &[("lib/calc.lua", "return 1"), ("notes.txt", "not lua")]);
    f.service().install_from_url(&url).await.unwrap();
    let package = f.runtime.package("calc").unwrap();
    assert_eq!(package.entry, "main.lua");
    // the app is one file: other files the ref lists are not fetched or handed to the runtime
    assert_eq!(package.files.keys().collect::<Vec<_>>(), vec!["main.lua"]);
}

#[tokio::test]
async fn tampered_file_is_rejected_before_any_state_changes() {
    let f = Fakes::new();
    let url = f.add_app("notes", &[("t", "x")]);
    f.tamper("notes");
    let err = f.service().install_from_url(&url).await.unwrap_err();
    assert!(matches!(err, AppError::Domain(DomainError::ChecksumMismatch { .. })), "{err:?}");
    assert!(f.registry.names().is_empty());
    assert_eq!(f.store.opened_with_migrations("notes"), None);
    assert!(f.installed.records().is_empty());
}

#[tokio::test]
async fn an_app_that_fails_to_load_is_not_recorded_and_nothing_is_published() {
    let f = Fakes::new();
    let url = f.add_app("notes", &[("t", "x")]);
    f.runtime.fail_load("notes", true);
    let err = f.service().install_from_url(&url).await.unwrap_err();
    assert!(err.to_string().contains("notes/app.lua:3"), "{err}");
    assert!(f.registry.names().is_empty() && f.installed.records().is_empty());
}

#[tokio::test]
async fn uninstall_retracts_tools_unloads_vm_forgets_the_record_and_optionally_purges() {
    let f = Fakes::new();
    let url = f.add_app("notes", &[("add_note", "x")]);
    let svc = f.service();
    let id = svc.install_from_url(&url).await.unwrap();
    svc.uninstall(&id, true).await.unwrap();
    assert!(f.registry.names().is_empty());
    assert_eq!(f.runtime.loaded(), Vec::<String>::new());
    assert!(f.store.purged("notes"));
    assert!(f.files.purged("notes"), "its managed files go with its database");
    assert!(f.installed.records().is_empty(), "an uninstalled app is not restored at the next start");
    assert!(matches!(svc.uninstall(&id, false).await, Err(AppError::NotInstalled(_))));

    let kept = svc.install_from_url(&f.add_app("todo", &[("add_task", "x")])).await.unwrap();
    svc.uninstall(&kept, false).await.unwrap();
    assert!(
        !f.store.purged("todo") && !f.files.purged("todo"),
        "without purge a reinstall finds its data and files"
    );
}

#[tokio::test]
async fn shutdown_unloads_every_app_keeps_data_and_records() {
    let f = Fakes::new();
    let svc = f.service();
    svc.install_from_url(&f.add_app("notes", &[("add_note", "x")])).await.unwrap();
    svc.install_from_url(&f.add_app("todo", &[("add_task", "x")])).await.unwrap();
    f.events.take();

    svc.shutdown().await;
    assert!(f.registry.names().is_empty());
    assert!(f.runtime.loaded().is_empty());
    assert!(!f.store.purged("notes"), "shutdown keeps app data");
    assert!(!f.files.purged("notes"), "and its files");
    assert_eq!(f.installed.records().len(), 2, "and remembers the installs");
    assert!(f.events.take().is_empty(), "clients are not told the apps were uninstalled");
    assert!(svc.installed_apps().is_empty());
}

#[tokio::test]
async fn tool_calls_are_permission_checked_per_agent_and_run_as_that_agent() {
    let f = Fakes::new();
    let url = f.add_app("notes", &[("add_note", "x")]);
    let svc = f.service();
    let id = svc.install_from_url(&url).await.unwrap();
    let name = QualifiedToolName::parse("notes__add_note").unwrap();

    f.clock.advance(500);
    let ok =
        svc.call_tool(&agent(vec![ToolGrant::CallTools(id.clone())]), &name, json!({"a":1})).await.unwrap();
    assert_eq!(ok, json!({"app": "notes", "method": "add_note", "args": {"a": 1}}));
    let ctx = f.runtime.last_ctx().unwrap();
    assert_eq!((ctx.actor, ctx.now_ms), (Actor::agent("claude", "Claude"), 1_500));
    let denied = svc.call_tool(&agent(vec![]), &name, json!({})).await.unwrap_err();
    assert!(matches!(denied, AppError::Domain(DomainError::PermissionDenied { .. })));
    assert_eq!(f.runtime.calls(), 1, "a denied call must never reach the VM");
}

// ---- persistence across restarts --------------------------------------------------------------------

#[tokio::test]
async fn installed_apps_come_back_after_a_restart() {
    let f = Fakes::new();
    let first = f.service();
    first.install_from_url(&f.add_app("notes", &[("add_note", "x")])).await.unwrap();
    first.shutdown().await;
    assert!(f.registry.names().is_empty());

    let second = f.service(); // a new process over the same system database
    let apps = second.restore_installed().await.unwrap();
    assert_eq!(apps.len(), 1);
    assert_eq!(apps[0].status, AppStatus::Running);
    assert_eq!(f.registry.names(), vec!["notes__add_note".to_string()]);
    assert_eq!(f.runtime.loads("notes"), 2);
    assert_eq!(second.restore_installed().await.unwrap().len(), 1, "restoring twice changes nothing");
    assert_eq!(f.runtime.loads("notes"), 2);
}

#[tokio::test]
async fn a_failing_app_is_marked_failed_and_the_others_still_start() {
    let f = Fakes::new();
    let first = f.service();
    first.install_from_url(&f.add_app("notes", &[("a", "x")])).await.unwrap();
    first.install_from_url(&f.add_app("todo", &[("b", "x")])).await.unwrap();
    first.shutdown().await;
    f.events.take();

    f.runtime.fail_load("notes", true);
    let second = f.service();
    let apps = second.restore_installed().await.unwrap();
    let by_id = |id: &str| apps.iter().find(|a| a.id.as_str() == id).unwrap().status.clone();
    assert!(matches!(by_id("notes"), AppStatus::Failed(m) if m.contains("boom")));
    assert_eq!(by_id("todo"), AppStatus::Running);
    assert_eq!(f.registry.names(), vec!["todo__b".to_string()], "the failed app publishes no tools");
    assert!(
        matches!(f.events.take().as_slice(), [ServerEvent::AppFailed { app, .. }] if app.as_str() == "notes")
    );

    let name = QualifiedToolName::parse("notes__a").unwrap();
    let err = second.call_tool(&agent(vec![ToolGrant::CallAnyTool]), &name, json!({})).await.unwrap_err();
    assert!(matches!(err, AppError::NotRunning { .. }), "{err:?}");

    // fixed: a reload brings it back
    f.runtime.fail_load("notes", false);
    second.reload(&AppId::parse("notes").unwrap()).await.unwrap();
    assert_eq!(second.status(&AppId::parse("notes").unwrap()), Some(AppStatus::Running));
    assert!(f.registry.names().contains(&"notes__a".to_string()));
}

#[tokio::test]
async fn a_source_that_is_gone_fails_the_app_not_the_host() {
    let f = Fakes::new();
    let first = f.service();
    first.install_from_url(&f.add_app("notes", &[("a", "x")])).await.unwrap();
    first.shutdown().await;
    f.fetcher.0.lock().unwrap().remove("mem://notes/app-ref.json");
    let apps = f.service().restore_installed().await.unwrap();
    assert!(matches!(apps[0].status, AppStatus::Failed(_)));
}

// ---- enable / disable / delete data -----------------------------------------------------------------

#[tokio::test]
async fn disable_hides_the_app_from_agents_keeps_data_and_survives_a_restart() {
    let f = Fakes::new();
    let svc = f.service();
    let id = svc.install_from_url(&f.add_app("notes", &[("add_note", "x")])).await.unwrap();
    f.events.take();

    svc.disable(&id).await.unwrap();
    assert!(f.registry.names().is_empty(), "agent access is blocked");
    assert!(f.runtime.loaded().is_empty(), "the VM is unloaded");
    assert!(!f.store.purged("notes"), "data is kept");
    assert_eq!(svc.status(&id), Some(AppStatus::Disabled));
    assert!(!f.installed.records()[0].enabled);
    assert_eq!(f.events.take(), vec![ServerEvent::AppDisabled(id.clone())]);
    svc.disable(&id).await.unwrap(); // idempotent

    let name = QualifiedToolName::parse("notes__add_note").unwrap();
    let err = svc.call_tool(&agent(vec![ToolGrant::CallAnyTool]), &name, json!({})).await.unwrap_err();
    assert!(matches!(err, AppError::NotRunning { state, .. } if state == "disabled"));

    svc.shutdown().await;
    let again = f.service();
    assert_eq!(again.restore_installed().await.unwrap()[0].status, AppStatus::Disabled);
    assert!(f.runtime.loaded().is_empty(), "a disabled app is not loaded at start");

    again.enable(&id).await.unwrap();
    assert_eq!(f.registry.names(), vec!["notes__add_note".to_string()]);
    assert!(f.installed.records()[0].enabled);
    assert_eq!(again.status(&id), Some(AppStatus::Running));
    again.enable(&id).await.unwrap(); // idempotent
    assert_eq!(f.runtime.loads("notes"), 2);
}

#[tokio::test]
async fn enabling_an_app_that_no_longer_loads_marks_it_failed_and_keeps_its_record() {
    let f = Fakes::new();
    let svc = f.service();
    let id = svc.install_from_url(&f.add_app("notes", &[("a", "x")])).await.unwrap();
    svc.disable(&id).await.unwrap();
    f.runtime.fail_load("notes", true);
    assert!(svc.enable(&id).await.is_err());
    assert!(matches!(svc.status(&id), Some(AppStatus::Failed(_))));
    assert_eq!(f.installed.records().len(), 1);
}

#[tokio::test]
async fn delete_data_purges_and_reloads_a_running_app_on_an_empty_database() {
    let f = Fakes::new();
    let svc = f.service();
    let id = svc.install_from_url(&f.add_app("notes", &[("add_note", "x")])).await.unwrap();
    svc.delete_data(&id).await.unwrap();
    assert!(f.store.purged("notes"));
    assert!(f.files.purged("notes"), "deleting the data deletes the files too");
    assert_eq!(f.runtime.loads("notes"), 2, "reloaded so its migrations run on the fresh database");
    assert_eq!(f.store.opened_with_migrations("notes"), Some(1));
    assert_eq!(svc.status(&id), Some(AppStatus::Running));
    assert_eq!(f.registry.names(), vec!["notes__add_note".to_string()]);

    svc.disable(&id).await.unwrap();
    svc.delete_data(&id).await.unwrap();
    assert_eq!(f.runtime.loads("notes"), 2, "a disabled app stays unloaded");
    assert!(matches!(svc.delete_data(&AppId::parse("ghost").unwrap()).await, Err(AppError::NotInstalled(_))));
}

#[tokio::test]
async fn a_files_purge_that_fails_still_finishes_uninstall_and_delete_data() {
    let f = Fakes::new();
    f.files.fail_purges();
    let svc = f.service();
    let id = svc.install_from_url(&f.add_app("notes", &[("add_note", "x")])).await.unwrap();
    svc.delete_data(&id).await.unwrap();
    assert!(f.files.purged("notes"), "the purge was tried");
    assert_eq!(svc.status(&id), Some(AppStatus::Running), "and the app was reloaded on its empty database");
    assert_eq!(f.runtime.loads("notes"), 2);
    assert_eq!(f.registry.names(), vec!["notes__add_note".to_string()]);

    f.events.take();
    svc.uninstall(&id, true).await.unwrap();
    assert!(f.store.purged("notes"));
    assert!(f.installed.records().is_empty() && svc.installed_apps().is_empty());
    assert!(
        f.events.take().iter().any(|e| matches!(e, ServerEvent::AppUninstalled(a) if a == &id)),
        "clients are told the app is gone"
    );
}

// ---- reload -------------------------------------------------------------------------------------------

#[tokio::test]
async fn reload_rebuilds_the_vm_and_keeps_the_database() {
    let f = Fakes::new();
    let svc = f.service();
    let url = f.add_app("notes", &[("old_tool", "x")]);
    let id = svc.install_from_url(&url).await.unwrap();

    f.add_app("notes", &[("new_tool", "x")]); // the developer saved a change
    svc.reload(&id).await.unwrap();
    assert_eq!(f.registry.names(), vec!["notes__new_tool".to_string()]);
    assert_eq!(f.runtime.loads("notes"), 2);
    assert!(!f.store.purged("notes"));
}

#[tokio::test]
async fn a_reload_that_does_not_load_keeps_the_running_version() {
    let f = Fakes::new();
    let svc = f.service();
    let id = svc.install_from_url(&f.add_app("notes", &[("good", "x")])).await.unwrap();
    f.runtime.fail_load("notes", true);
    let err = svc.reload(&id).await.unwrap_err();
    assert!(err.to_string().contains("boom"));
    assert_eq!(svc.status(&id), Some(AppStatus::Running), "the previous version keeps serving");
    assert_eq!(f.registry.names(), vec!["notes__good".to_string()]);
}

#[tokio::test]
async fn ensure_installed_installs_the_missing_and_skips_the_known() {
    let f = Fakes::new();
    let a = f.add_app("notes", &[("a", "x")]);
    let b = f.add_app("todo", &[("b", "x")]);
    let svc = f.service();
    svc.ensure_installed(std::slice::from_ref(&a)).await;
    svc.ensure_installed(&[a, b, "mem://missing/app-ref.json".into()]).await;
    assert_eq!(svc.installed_apps().iter().map(AppId::as_str).collect::<Vec<_>>(), vec!["notes", "todo"]);
    assert_eq!(f.runtime.loads("notes"), 1, "an installed app is not reinstalled");
}

#[tokio::test]
async fn preview_reads_the_app_ref_only_and_says_whether_it_is_installed() {
    let f = Fakes::new();
    let url = f.add_app("notes", &[("add_note", "x")]);
    let svc = f.service();
    let before = svc.preview(&url).await.unwrap();
    assert_eq!(
        (before.id.as_str(), before.name.as_str(), before.version.as_str()),
        ("notes", "notes", "1.0.0")
    );
    assert_eq!(before.source, "notes", "the host part of mem://notes/...");
    assert!(before.installed.is_none());
    assert_eq!(f.runtime.loads("notes"), 0, "nothing ran");
    assert!(f.installed.records().is_empty(), "nothing was installed");

    svc.install_from_url(&url).await.unwrap();
    let after = svc.preview(&url).await.unwrap();
    let installed = after.installed.unwrap();
    assert_eq!((installed.version.as_str(), installed.state), ("1.0.0", vos_domain::api::AppState::Running));
    assert!(svc.preview("mem://missing/app-ref.json").await.is_err());
}

#[tokio::test]
async fn the_catalog_lists_registry_apps_and_reports_what_it_could_not_read() {
    let f = Fakes::new();
    let notes = f.add_app("notes", &[("a", "x")]);
    f.add_app("todo", &[("b", "x")]);
    f.add_registry(
        "mem://registry/registry.json",
        &[&notes, "mem://todo/app-ref.json", "mem://gone/app-ref.json"],
    );
    let svc = f.service_with_registries(vec![
        "mem://registry/registry.json".into(),
        "mem://todo/app-ref.json".into(), // an app ref is a registry of one (and a duplicate here)
        "mem://nowhere/registry.json".into(),
    ]);
    svc.install_from_url(&notes).await.unwrap();
    let catalog = svc.catalog().await;
    let ids: Vec<&str> = catalog.apps.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(ids, ["notes", "todo"], "listed once each, in registry order");
    assert!(catalog.apps[0].installed.is_some() && catalog.apps[1].installed.is_none());
    assert_eq!(catalog.errors.len(), 2, "{:?}", catalog.errors);
    assert!(
        catalog.errors.iter().any(|e| e.contains("gone"))
            && catalog.errors.iter().any(|e| e.contains("nowhere"))
    );
}

#[tokio::test]
async fn a_package_that_needs_a_newer_host_is_refused_at_preview_and_install() {
    let f = Fakes::new();
    let url = f.add_app("notes", &[("a", "x")]);
    let mut r: vos_domain::AppRef =
        serde_json::from_slice(&f.fetcher.0.lock().unwrap()[&url].clone()).unwrap();
    r.manifest.requires = Some(vos_domain::Requires { host: Some(">=9.0".into()) });
    f.fetcher.0.lock().unwrap().insert(url.clone(), serde_json::to_vec(&r).unwrap());
    let svc = f.service();
    assert!(svc.preview(&url).await.unwrap_err().to_string().contains("host API"));
    assert!(svc.install_from_url(&url).await.is_err());
}

// ---- what a reloaded or installed app ref is checked against ------------------------------------------

/// Edit the app ref published at `url` in place, as a remote author (or an attacker) could.
fn rewrite_ref(f: &Fakes, url: &str, edit: impl FnOnce(&mut vos_domain::AppRef)) {
    let mut fetcher = f.fetcher.0.lock().unwrap();
    let mut r: vos_domain::AppRef = serde_json::from_slice(&fetcher[url]).unwrap();
    edit(&mut r);
    fetcher.insert(url.to_owned(), serde_json::to_vec(&r).unwrap());
}

#[tokio::test]
async fn a_ref_installed_as_one_app_that_later_serves_another_id_is_refused() {
    let f = Fakes::new();
    let url = f.add_app("weather", &[("forecast", "x")]);
    let svc = f.service();
    let weather = svc.install_from_url(&url).await.unwrap();
    rewrite_ref(&f, &url, |r| r.manifest.id = AppId::parse("notes").unwrap());

    // a hot reload keeps the running app and says why
    let err = svc.reload(&weather).await.unwrap_err();
    assert!(
        matches!(&err, AppError::Domain(DomainError::AppIdChanged { installed, served })
            if (installed.as_str(), served.as_str()) == ("weather", "notes")),
        "{err:?}"
    );
    assert_eq!(svc.status(&weather), Some(AppStatus::Running));
    assert_eq!(f.store.opened_with_migrations("notes"), None, "the other app's database is never opened");

    // a restart marks it failed, and still never opens notes' database
    svc.shutdown().await;
    let apps = f.service().restore_installed().await.unwrap();
    assert!(matches!(&apps[0].status, AppStatus::Failed(m) if m.contains("installed as `weather`")));
    assert_eq!(f.store.opened_with_migrations("notes"), None);
    assert_eq!(f.runtime.loads("notes"), 0);
}

#[tokio::test]
async fn install_takes_the_digest_that_was_previewed() {
    let f = Fakes::new();
    let url = f.add_app_with("notes", &[("t", "x")], &[]);
    let svc = f.service();
    let previewed = svc.preview(&url).await.unwrap();
    assert_eq!(previewed.sha256.len(), 64);
    assert_eq!(svc.preview(&url).await.unwrap().sha256, previewed.sha256, "the digest is stable");

    // the ref changes between the preview and the install
    rewrite_ref(&f, &url, |r| r.manifest.description = Some("changed after the preview".into()));
    let err = svc.install_previewed(&url, &previewed.sha256).await.unwrap_err();
    assert!(
        matches!(&err, AppError::Domain(DomainError::RefChanged { expected, .. }) if *expected == previewed.sha256),
        "{err:?}"
    );
    assert!(f.installed.records().is_empty() && f.registry.names().is_empty());
    assert_eq!(f.store.opened_with_migrations("notes"), None, "nothing was set up");

    // the same digest installs, and is recorded
    let fresh = svc.preview(&url).await.unwrap();
    assert_ne!(fresh.sha256, previewed.sha256);
    svc.install_previewed(&url, &fresh.sha256.to_uppercase()).await.unwrap();
    let rec = f.installed.records();
    assert_eq!(rec[0].ref_sha256, fresh.sha256);
}

#[tokio::test]
async fn a_reload_records_the_digest_it_loaded() {
    // the digest is a record of the ref last loaded, not a pin: a dev `app.reload` legitimately changes files
    let f = Fakes::new();
    let url = f.add_app("notes", &[("t", "x")]);
    let svc = f.service();
    let id = svc.install_from_url(&url).await.unwrap();
    let installed = f.installed.records()[0].ref_sha256.clone();
    assert_eq!(installed.len(), 64);

    rewrite_ref(&f, &url, |r| r.manifest.version = "9.9.9".into());
    svc.reload(&id).await.unwrap();
    let after = f.installed.records()[0].clone();
    assert_ne!(after.ref_sha256, installed, "the ref changed, so the record says which one is now loaded");
    assert_eq!(after.ref_sha256, svc.preview(&url).await.unwrap().sha256);
    assert_eq!(after.version, "9.9.9");
}

#[tokio::test]
async fn a_record_from_before_digests_were_kept_adopts_the_one_it_loads() {
    let f = Fakes::new();
    let url = f.add_app("notes", &[("t", "x")]);
    let first = f.service();
    first.install_from_url(&url).await.unwrap();
    first.shutdown().await;
    let mut legacy = f.installed.records().remove(0);
    legacy.ref_sha256 = String::new();
    f.installed.save(&legacy).await.unwrap();

    let apps = f.service().restore_installed().await.unwrap();
    assert_eq!(apps[0].status, AppStatus::Running, "an existing install keeps working");
    let rec = f.installed.records();
    assert_eq!(rec[0].ref_sha256.len(), 64);
}

// ---- package limits ---------------------------------------------------------------------------------

#[tokio::test]
async fn an_app_ref_may_not_list_files_outside_its_own_origin_or_directory() {
    for foreign in
        ["file:///etc/passwd", "file:///dev/zero", "mem://evil/main.lua", "../main.lua", "/etc/passwd"]
    {
        let f = Fakes::new();
        let url = f.add_app("notes", &[("t", "x")]);
        rewrite_ref(&f, &url, |r| r.files[0].url = foreign.into());
        let svc = f.service();
        let err = svc.install_from_url(&url).await.unwrap_err();
        assert!(matches!(err, AppError::Domain(DomainError::UnsafeFileUrl { .. })), "{foreign}: {err:?}");
        assert!(svc.preview(&url).await.is_err(), "{foreign} is refused at preview too");
        assert!(f.installed.records().is_empty() && f.store.opened_with_migrations("notes").is_none());
    }
}

#[tokio::test]
async fn files_over_the_cap_and_packages_over_the_cap_are_refused() {
    use vos_domain::limits::{MAX_FILE_BYTES, MAX_PACKAGE_FILES};
    let big = |n: usize| "-- x\n".repeat(n / 5);
    // the entry just over the file cap
    let f = Fakes::new();
    let one = big(MAX_FILE_BYTES + 5);
    let url = f.add_app("notes", &[(one.as_str(), "x")]);
    let err = f.service().install_from_url(&url).await.unwrap_err();
    assert!(
        matches!(&err, AppError::Domain(DomainError::PackageTooLarge(m)) if m.contains("main.lua")),
        "{err:?}"
    );

    // several files, each under the cap, together over the package cap: the entry plus five migrations
    let f = Fakes::new();
    let part = big(MAX_FILE_BYTES);
    let url = f.add_app("notes", &[("t", "x")]);
    {
        let mut fetcher = f.fetcher.0.lock().unwrap();
        let mut r: vos_domain::AppRef = serde_json::from_slice(&fetcher[&url]).unwrap();
        r.manifest.migrations.clear();
        r.files.retain(|file| file.path == "main.lua" || file.path == "static/index.html");
        for i in 1..=5u32 {
            let path = format!("{i:03}_m.sql");
            let sha = {
                use sha2::Digest;
                format!("{:x}", sha2::Sha256::digest(part.as_bytes()))
            };
            r.manifest.migrations.push(vos_domain::MigrationSpec {
                version: i,
                name: format!("m{i}"),
                file: path.clone(),
            });
            r.files.push(vos_domain::FileRef {
                path: path.clone(),
                url: format!("mem://notes/{path}"),
                sha256: sha,
            });
            fetcher.insert(format!("mem://notes/{path}"), part.clone().into_bytes());
        }
        fetcher.insert(url.clone(), serde_json::to_vec(&r).unwrap());
    }
    let err = f.service().install_from_url(&url).await.unwrap_err();
    assert!(
        matches!(&err, AppError::Domain(DomainError::PackageTooLarge(m)) if m.contains("package")),
        "{err:?}"
    );
    assert!(f.installed.records().is_empty() && f.registry.names().is_empty());

    // an app ref that lists too many files
    let f = Fakes::new();
    let url = f.add_app("notes", &[("t", "x")]);
    rewrite_ref(&f, &url, |r| {
        let first = r.files[0].clone();
        r.files.resize(MAX_PACKAGE_FILES + 1, first);
    });
    let err = f.service().preview(&url).await.unwrap_err();
    assert!(matches!(err, AppError::Domain(DomainError::PackageTooLarge(_))), "{err:?}");
}

#[tokio::test]
async fn an_app_keeps_the_verified_files_of_its_page_for_its_frame() {
    let f = Fakes::new();
    let url = f.add_client_app("tasks", &[], "<!doctype html>");
    let svc = f.service();
    let id = svc.install_from_url(&url).await.unwrap();

    let site = svc.static_site(&id).unwrap();
    let page = site.get(site.entry()).unwrap();
    assert_eq!(&*page.bytes, b"<!doctype html>");
    assert_eq!(page.sha256.len(), 64);
    assert!(site.get("nope.js").is_none(), "an exact path or nothing: there is no fallback page");
    assert!(site.get("static/index.html").is_none(), "paths are under the root");
    let package = f.runtime.package("tasks").unwrap();
    assert_eq!(
        package.files.keys().collect::<Vec<_>>(),
        vec!["main.lua"],
        "the client is not a runtime source"
    );

    let info = svc.apps().remove(0);
    assert_eq!(
        info.display.window.map(|w| (w.w, w.min_w)),
        Some((420, 320)),
        "the window comes from the manifest"
    );
}

#[tokio::test]
async fn a_tampered_page_is_refused_like_any_file_and_so_is_a_ref_without_its_entry_page() {
    let f = Fakes::new();
    let url = f.add_client_app("tasks", &[], "good");
    f.fetcher.0.lock().unwrap().insert("mem://tasks/static/index.html".into(), b"evil".to_vec());
    let err = f.service().install_from_url(&url).await.unwrap_err();
    assert!(matches!(err, AppError::Domain(DomainError::ChecksumMismatch { .. })), "{err:?}");
    assert!(f.installed.records().is_empty());

    // the manifest names a page the ref does not list
    let url = f.add_app("plain", &[("t", "x")]);
    f.edit_ref(&url, |app_ref| app_ref["manifest"]["ui"]["entry"] = json!("home.html"));
    let err = f.service().install_from_url(&url).await.unwrap_err().to_string();
    assert!(err.contains("ui.entry `home.html` is not among the app ref's files"), "{err}");
    assert!(f.installed.records().is_empty());
    assert!(f.runtime.loaded().is_empty(), "nothing ran");
}

/// The kind of app this host no longer runs: its manifest has no `ui` (it drew its windows as a view tree).
#[tokio::test]
async fn an_app_ref_without_a_page_is_refused_at_preview_and_install_and_says_why() {
    let f = Fakes::new();
    let url = f.add_app_without_page("oldnotes");
    let svc = f.service();
    for err in [svc.preview(&url).await.unwrap_err(), svc.install_from_url(&url).await.unwrap_err()] {
        let message = err.to_string();
        assert!(message.contains("app `oldnotes` has no `ui` in its manifest"), "{message}");
        assert!(message.contains("no longer supported"), "{message}");
    }
    assert!(f.installed.records().is_empty(), "nothing was recorded");
    assert!(f.runtime.loaded().is_empty(), "nothing ran");
    assert!(f.store.opened_with_migrations("oldnotes").is_none(), "no database was opened");
}

/// An app installed by an older host, whose ref still has no `ui`: the host starts, the app is listed as failed
/// with the reason, and the other apps run.
#[tokio::test]
async fn an_installed_app_without_a_page_is_failed_with_the_reason_at_start_and_the_others_run() {
    let f = Fakes::new();
    let good = f.add_app("calc", &[("add", "x")]);
    f.service().install_from_url(&good).await.unwrap();
    // the record an older host left: it installed the app when a manifest needed no `ui`
    let old = f.add_app_without_page("oldnotes");
    f.installed
        .save(&InstalledApp {
            id: AppId::parse("oldnotes").unwrap(),
            source_url: old,
            version: "1.0.0".into(),
            enabled: true,
            installed_at_ms: 1,
            ref_sha256: String::new(),
        })
        .await
        .unwrap();
    f.events.take();

    let svc = f.service();
    let apps = svc.restore_installed().await.unwrap();
    let status = |id: &str| apps.iter().find(|a| a.id.as_str() == id).map(|a| a.status.clone()).unwrap();
    assert_eq!(status("calc"), AppStatus::Running);
    let AppStatus::Failed(why) = status("oldnotes") else { panic!("{:?}", status("oldnotes")) };
    assert!(why.contains("app `oldnotes` has no `ui` in its manifest"), "{why}");
    assert_eq!(f.runtime.loads("oldnotes"), 0, "it was skipped: nothing of it ran");
    assert!(f
        .events
        .take()
        .iter()
        .any(|e| matches!(e, ServerEvent::AppFailed { app, .. } if app.as_str() == "oldnotes")));
    assert_eq!(f.installed.records().len(), 2, "its record stays, so it can be uninstalled");
    svc.uninstall(&AppId::parse("oldnotes").unwrap(), true).await.unwrap();
    assert_eq!(f.installed.records().len(), 1);
}

#[tokio::test]
async fn a_client_call_reaches_the_named_apps_handler_as_the_person() {
    let f = Fakes::new();
    let svc = f.service();
    let tasks = svc.install_from_url(&f.add_client_app("tasks", &[], "x")).await.unwrap();
    let notes = svc.install_from_url(&f.add_client_app("notes", &[], "x")).await.unwrap();

    let ada = Actor::user("7f3a", "Ada");
    let out = svc.call_handler(ada.clone(), &tasks, "add", json!({ "title": "milk" }), None).await.unwrap();
    assert_eq!(out, json!({ "app": "tasks", "method": "add", "args": { "title": "milk" } }));
    assert_eq!(f.runtime.last_ctx().unwrap().actor, ada, "the handler runs as the person who called");
    svc.call_handler(ada, &notes, "list", json!(null), None).await.unwrap();
    assert_eq!(
        f.runtime
            .handler_calls()
            .iter()
            .map(|(app, method, _)| (app.as_str(), method.as_str()))
            .collect::<Vec<_>>(),
        vec![("tasks", "add"), ("notes", "list")],
        "each call went to the app it named"
    );
}

#[tokio::test]
async fn a_client_call_to_an_app_that_is_not_running_is_an_error() {
    let f = Fakes::new();
    let svc = f.service();
    let id = svc.install_from_url(&f.add_client_app("tasks", &[], "x")).await.unwrap();
    svc.disable(&id).await.unwrap();
    let ada = || Actor::user("7f3a", "Ada");
    assert!(matches!(
        svc.call_handler(ada(), &id, "add", json!({}), None).await,
        Err(AppError::NotRunning { .. })
    ));
    let ghost = AppId::parse("ghost").unwrap();
    assert!(matches!(
        svc.call_handler(ada(), &ghost, "add", json!({}), None).await,
        Err(AppError::NotInstalled(_))
    ));
    assert!(f.runtime.handler_calls().is_empty());
}

#[tokio::test]
async fn an_app_is_installed_whatever_its_state_until_it_is_uninstalled() {
    let f = Fakes::new();
    let s = f.service();
    let notes = AppId::parse("notes").unwrap();
    assert!(!s.is_installed(&notes));
    s.install_from_url(&f.add_app("notes", &[])).await.unwrap();
    s.disable(&notes).await.unwrap();
    assert!(s.is_installed(&notes), "a disabled app still has its files");
    s.uninstall(&notes, false).await.unwrap();
    assert!(!s.is_installed(&notes));
}

#[test]
fn another_app_asking_an_app_that_is_not_there_is_a_debug_line_and_anyone_else_a_warning() {
    use crate::services::refusal_level;
    use tracing::Level;
    use vos_domain::ActorKind::{Agent, App, User};
    let absent = AppError::NotInstalled("keychain".into());
    let stopped = AppError::NotRunning { app: "skills".into(), state: "disabled".into() };
    assert_eq!(refusal_level(App, &absent), Level::DEBUG, "an app probing for an optional app");
    assert_eq!(refusal_level(App, &stopped), Level::DEBUG);
    for caller in [User, Agent] {
        assert_eq!(refusal_level(caller, &absent), Level::WARN, "{caller:?}");
        assert_eq!(refusal_level(caller, &stopped), Level::WARN, "{caller:?}");
    }
    let other = AppError::Domain(DomainError::InvalidMember("x".into()));
    assert_eq!(refusal_level(App, &other), Level::WARN, "a refusal that is a real problem stays a warning");
}
