use super::{Resolution, add_alias, project, source, store};
use std::{collections::BTreeMap, fs, path::Path};

const PROJECT: &str =
    "return {package = {name = 'app', version = '0.2.0'}, neoc = {entry = 'start.luau'}}";
const FOLDER: &str = "colour@v1";

fn resolution() -> Resolution {
    Resolution {
        root: "colour".into(),
        source: source::Source {
            repo: "team/colour".into(),
            rev: "v1".into(),
        },
        folders: vec![FOLDER.into()],
        aliases: BTreeMap::from([("colour".into(), format!("./Packages/{FOLDER}"))]),
    }
}

fn stage_package(stage: &Path) {
    store(
        &stage.join(FOLDER),
        &BTreeMap::from([("src/init.luau".into(), b"return true".to_vec())]),
    )
    .unwrap();
}

#[test]
fn runtime_mounts_are_reserved_and_conflicting_case_variants_do_not_replace_an_alias() {
    let mut aliases = BTreeMap::new();
    for name in ["LuTe", "std", "NEOC", "neocloud", "self"] {
        add_alias(&mut aliases, name, "./project").unwrap();
    }
    assert!(aliases.is_empty());
    add_alias(&mut aliases, "Batteries", "./original").unwrap();
    assert!(
        add_alias(&mut aliases, "batteries", "./other")
            .unwrap_err()
            .contains("two different packages")
    );
    assert_eq!(
        aliases,
        BTreeMap::from([("Batteries".into(), "./original".into())])
    );
}

#[test]
fn a_retry_preserves_loom_metadata_and_detects_same_size_local_edits() {
    let root = tempfile::tempdir().unwrap();
    let project = root.path();
    let original = "return {package={name='app',version='0.2.0',dependencies={ink={source='https://github.com/team/ink',rev='blue',sourceKind='github'}}},neoc={entry='start.luau'}}";
    fs::write(project.join("loom.config.luau"), original).unwrap();
    let config = "local name = 'mine'\nreturn {luau = {aliases = {[name] = './src'}}, callback = function() end}";
    fs::write(project.join(".config.luau"), config).unwrap();
    let mut staged = tempfile::tempdir().unwrap();
    stage_package(staged.path());
    project::commit(project, &mut staged, &resolution()).unwrap();
    let manifest = fs::read_to_string(project.join("loom.config.luau")).unwrap();
    let values = crate::manifest::evaluate(&manifest, "loom.config.luau").unwrap();
    assert_eq!(values["package"]["version"], "0.2.0");
    assert_eq!(values["neoc"]["entry"], "start.luau");
    assert_eq!(values["package"]["dependencies"]["ink"]["rev"], "blue");
    assert_eq!(values["package"]["dependencies"]["colour"]["rev"], "v1");
    let aliases = fs::read_to_string(project.join(".config.luau")).unwrap();
    assert_eq!(
        project::luau_settings(&aliases, ".config.luau").unwrap()["aliases"]["mine"],
        "./src"
    );
    assert!(!project.join(".luaurc").exists());

    stage_package(staged.path());
    let installed = project.join("Packages").join(FOLDER);
    fs::write(installed.join(".gitignore"), "target/").unwrap();
    project::commit(project, &mut staged, &resolution()).unwrap();
    fs::write(installed.join("src/init.luau"), "return mine").unwrap();
    assert!(
        project::commit(project, &mut staged, &resolution())
            .unwrap_err()
            .contains("different contents")
    );
    assert_eq!(
        fs::read_to_string(installed.join("src/init.luau")).unwrap(),
        "return mine"
    );
    assert_eq!(
        fs::read_to_string(project.join("loom.config.luau")).unwrap(),
        manifest
    );
    assert_eq!(
        fs::read_to_string(project.join(".config.luau")).unwrap(),
        aliases
    );
}

#[test]
fn a_manifest_or_alias_conflict_keeps_the_original_files_and_package_tree() {
    let pinned = "return {package = {name = 'app', dependencies = {colour = {rev = 'v2', source = 'https://github.com/team/colour', sourceKind = 'github'}}}}";
    for (manifest, config, expected) in [
        (pinned, "{}", "already names another dependency"),
        (
            "return {package={name='app',dependencies={colour={name='ink',rev='v1',source='https://github.com/team/colour',sourceKind='github'}}}}",
            "{}",
            "already names another dependency",
        ),
        (
            PROJECT,
            r#"{"aliases":{"Colour":"./handwritten"}}"#,
            "already points elsewhere",
        ),
    ] {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path();
        fs::write(dir.join("loom.config.luau"), manifest).unwrap();
        fs::write(dir.join(".luaurc"), config).unwrap();
        let mut staged = tempfile::tempdir().unwrap();
        stage_package(staged.path());
        assert!(
            project::commit(dir, &mut staged, &resolution())
                .unwrap_err()
                .contains(expected)
        );
        assert_eq!(
            fs::read_to_string(dir.join("loom.config.luau")).unwrap(),
            manifest
        );
        assert_eq!(fs::read_to_string(dir.join(".luaurc")).unwrap(), config);
        assert!(!dir.join("Packages").exists());
    }
}

#[test]
fn a_failed_second_move_restores_the_first_staged_package() {
    let root = tempfile::tempdir().unwrap();
    let mut staged = tempfile::tempdir().unwrap();
    stage_package(staged.path());
    let mut packages = resolution();
    packages.folders.push("missing@v2".into());
    fs::write(root.path().join("loom.config.luau"), PROJECT).unwrap();
    let error = project::commit(root.path(), &mut staged, &packages).unwrap_err();
    assert!(error.contains("missing@v2"));
    assert!(staged.path().join(FOLDER).join("src/init.luau").is_file());
    assert!(!root.path().join("Packages").exists());
    assert_eq!(
        fs::read_to_string(root.path().join("loom.config.luau")).unwrap(),
        PROJECT
    );
    assert!(!root.path().join(".luaurc").exists());
}

#[test]
fn a_preexisting_packages_directory_survives_rollback() {
    let root = tempfile::tempdir().unwrap();
    let mut staged = tempfile::tempdir().unwrap();
    let packages = root.path().join("Packages");
    fs::create_dir(&packages).unwrap();
    let mut graph = resolution();
    graph.folders.push("missing@v2".into());
    stage_package(staged.path());
    assert!(project::commit(root.path(), &mut staged, &graph).is_err());
    assert_eq!(fs::read_dir(packages).unwrap().count(), 0);
    assert!(staged.path().join(FOLDER).is_dir());
}

#[test]
fn shared_pins_reuse_the_staged_root_and_keep_the_authors_repository_spelling() {
    let project = tempfile::tempdir().unwrap();
    let mut stage = tempfile::tempdir().unwrap();
    let original = "return {package={name='app', dependencies={colour={sourceKind='github',source='https://github.com/Team/Colour.git/',rev='v1'}}}}";
    fs::write(project.path().join("loom.config.luau"), original).unwrap();
    let package = source::Download {
        name: "colour".into(),
        source: resolution().source,
        files: BTreeMap::from([("init.luau".into(), b"return true".to_vec())]),
        entry: String::new(),
        children: Vec::new(),
    };
    let resolved = Resolution::resolve(stage.path(), project.path(), package, |_| {
        Err("unexpected second download of the same package".into())
    })
    .unwrap();
    project::commit(project.path(), &mut stage, &resolved).unwrap();
    let manifest = fs::read_to_string(project.path().join("loom.config.luau")).unwrap();
    assert!(manifest.contains(original));
    assert_eq!(resolved.folders, [FOLDER]);
}

#[test]
fn the_entry_budget_applies_to_the_combined_graph_before_it_is_committed() {
    let root = tempfile::tempdir().unwrap();
    let stage = tempfile::tempdir().unwrap();
    let package = |name: &str, files, children| source::Download {
        name: name.into(),
        source: source::Source {
            repo: format!("team/{name}"),
            rev: "v1".into(),
        },
        files,
        entry: String::new(),
        children,
    };
    // Both archives are individually within the entry limit.
    let files = (0..neoc_package::MAX_ENTRIES)
        .map(|n| (format!("item-{n}.luau"), b"return 1".to_vec()))
        .collect();
    let mut library = Some(package("palette", files, Vec::new()));
    let child = source::Child {
        name: "palette".into(),
        alias: "palette".into(),
        source: source::Source {
            repo: "team/palette".into(),
            rev: "v1".into(),
        },
    };
    let direct = package(
        "paint",
        BTreeMap::from([("init.luau".into(), b"return 1".to_vec())]),
        vec![child],
    );
    let error = Resolution::resolve(stage.path(), root.path(), direct, |_| {
        Ok(library.take().expect("one lookup for the only dependency"))
    })
    .err()
    .unwrap();
    assert!(error.contains("dependency graph exceeds"), "{error}");
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
}

#[test]
fn incompatible_existing_project_paths_are_preserved() {
    for (path, content, expected) in [
        (".luaurc", vec![0xff], ".luaurc"),
        (".luaurc", vec![b' '; 256 * 1024 + 1], "at most 256 KiB"),
        ("Packages", b"mine".to_vec(), "project-local directory"),
        (
            ".neoc-install.lock/mine",
            b"mine".to_vec(),
            "expected a regular",
        ),
        ("Packages/colour@v1", b"mine".to_vec(), "different contents"),
        (
            "Packages/colour@v1/src/extra.luau",
            b"mine".to_vec(),
            "different contents",
        ),
        (
            "Packages/colour@v1/renamed.luau",
            b"mine".to_vec(),
            "different contents",
        ),
    ] {
        let root = tempfile::tempdir().unwrap();
        let mut staged = tempfile::tempdir().unwrap();
        let original = root.path().join(path);
        fs::create_dir_all(original.parent().unwrap()).unwrap();
        fs::write(&original, &content).unwrap();
        if path.ends_with("extra.luau") {
            fs::write(original.with_file_name("init.luau"), "return true").unwrap();
        }
        stage_package(staged.path());
        let error = project::commit(root.path(), &mut staged, &resolution()).unwrap_err();
        assert!(error.contains(expected), "{path}: {error}");
        assert_eq!(fs::read(original).unwrap(), content);
        assert!(!root.path().join("loom.config.luau").exists());
        assert!(staged.path().join(FOLDER).is_dir());
    }
}
#[path = "../../tests/support/package_project.rs"]
mod project_fixture;

#[test]
fn alias_updates_stay_readable_on_retry_or_leave_the_original_file_intact() {
    for kib in [220, 256] {
        let root = tempfile::tempdir().unwrap();
        let mut stage = tempfile::tempdir().unwrap();
        let config = root.path().join(".luaurc");
        let original = project_fixture::crowded_aliases(kib);
        fs::write(&config, &original).unwrap();
        stage_package(stage.path());
        let install =
            |stage: &mut tempfile::TempDir| project::commit(root.path(), stage, &resolution());
        if kib == 256 {
            assert!(
                install(&mut stage)
                    .unwrap_err()
                    .contains("adding package aliases would exceed 256 KiB")
            );
            assert_eq!(fs::read_to_string(&config).unwrap(), original);
            assert!(!root.path().join("Packages").exists());
            assert!(!root.path().join("loom.config.luau").exists());
        } else {
            install(&mut stage).unwrap();
            let updated = fs::read_to_string(&config).unwrap();
            let mut aliases: serde_json::Value = serde_json::from_str(&original).unwrap();
            aliases["aliases"]["colour"] = format!("./Packages/{FOLDER}").into();
            assert_eq!(
                serde_json::from_str::<serde_json::Value>(&updated).unwrap(),
                aliases
            );
            stage_package(stage.path());
            install(&mut stage).unwrap();
            assert_eq!(fs::read_to_string(&config).unwrap(), updated);
        }
    }
}

#[test]
fn generated_loom_manifests_fit_the_next_install_or_the_original_survives() {
    for kib in [255, 256] {
        let root = tempfile::tempdir().unwrap();
        let mut stage = tempfile::tempdir().unwrap();
        let manifest = root.path().join("loom.config.luau");
        let original = project_fixture::long_manifest(kib);
        fs::write(&manifest, &original).unwrap();
        stage_package(stage.path());
        let install =
            |stage: &mut tempfile::TempDir| project::commit(root.path(), stage, &resolution());
        if kib == 256 {
            assert!(install(&mut stage).unwrap_err().contains("256 KiB"));
            assert_eq!(fs::read_to_string(&manifest).unwrap(), original);
            assert!(!root.path().join("Packages").exists());
            assert!(!root.path().join(".luaurc").exists());
        } else {
            install(&mut stage).unwrap();
            let updated = fs::read_to_string(&manifest).unwrap();
            assert!(updated.contains(&original));
            stage_package(stage.path());
            install(&mut stage).unwrap();
            assert_eq!(fs::read_to_string(&manifest).unwrap(), updated);
        }
    }
}

#[cfg(unix)]
#[test]
fn the_owner_can_diagnose_and_correct_permission_failures() {
    const PHASE: &str = "NEOC_TEST_INSTALL_OWNER_OBSTACLE";
    if let Ok(obstacle) = std::env::var(PHASE) {
        verify_permission_failure(&obstacle);
        return;
    }
    for obstacle in [
        "a retired working directory",
        "an unreadable installed dependency",
        "a read-only project",
        "a read-only installer lock",
        "an unsearchable Packages",
        "a read-only Packages",
        "denying access to project settings",
        "refusing a new Packages directory",
        "refusing the new manifest",
    ] {
        let fixture = project_fixture::unix::project();
        let mut child =
            project_fixture::unix::command(fixture.path(), &std::env::current_exe().unwrap());
        let out = child
            .args(["--exact", std::thread::current().name().unwrap()])
            .env(PHASE, obstacle)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
}
#[cfg(unix)]
fn verify_permission_failure(obstacle: &str) {
    let root = std::env::current_dir().unwrap();
    if obstacle == "a retired working directory" {
        let retired = root.join("retired");
        fs::create_dir(&retired).unwrap();
        std::env::set_current_dir(&retired).unwrap();
        fs::remove_dir(&retired).unwrap();
        let error = super::run(&super::Install {
            name: "team/colour".into(),
            target: None,
        })
        .unwrap_err();
        std::env::set_current_dir(&root).unwrap();
        assert!(
            error.contains("locating the current project directory"),
            "{error}"
        );
        return;
    }
    let mut stage = tempfile::tempdir_in(&root).unwrap();
    stage_package(stage.path());
    let commit = |stage: &mut tempfile::TempDir| project::commit(&root, stage, &resolution());
    let (expected, during_download) = match obstacle {
        "a read-only project" => ("creating install staging", false),
        "a read-only installer lock" => (".neoc-install.lock", false),
        "an unsearchable Packages"
        | "a read-only Packages"
        | "an unreadable installed dependency" => (FOLDER, false),
        "denying access to project settings" | "refusing the new manifest" => {
            ("loom.config.luau", true)
        }
        "refusing a new Packages directory" => ("Packages", true),
        other => panic!("unknown obstacle {other}"),
    };
    if during_download {
        project_fixture::unix::prepare_download(&root, obstacle);
    }
    let error = {
        let _restricted = if obstacle == "an unreadable installed dependency" {
            project_fixture::unix::unreadable_package(&root, FOLDER, "src/init.luau", "return true")
        } else {
            project_fixture::unix::restrict(&root, obstacle)
        };
        match obstacle {
            "a read-only project" => super::run(&super::Install {
                name: "team/colour".into(),
                target: None,
            })
            .unwrap_err(),
            "denying access to project settings" => {
                project::optional_file(&root.join("loom.config.luau")).unwrap_err()
            }
            _ => commit(&mut stage).unwrap_err(),
        }
    };
    assert!(error.contains(expected), "{obstacle}: {error}");
    assert!(!root.join("loom.config.luau").exists());
    assert_eq!(
        root.join("Packages").join(FOLDER).exists(),
        obstacle == "an unreadable installed dependency"
    );
    assert!(stage.path().join(FOLDER).join("src/init.luau").is_file());
    commit(&mut stage).unwrap();
    assert!(
        root.join("Packages")
            .join(FOLDER)
            .join("src/init.luau")
            .is_file()
    );
}

#[cfg(unix)]
#[test]
fn config_write_and_backup_failures_preserve_the_existing_aliases() {
    const PHASE: &str = "NEOC_TEST_INSTALL_CONFIG_QUOTA";
    if let Ok(expected) = std::env::var(PHASE) {
        let mut stage = tempfile::tempdir_in(".").unwrap();
        stage_package(stage.path());
        let error = project::commit(Path::new("."), &mut stage, &resolution()).unwrap_err();
        assert!(error.contains(&expected), "{error}");
        return;
    }
    for (aliases, expected) in [
        (
            project_fixture::crowded_aliases(220),
            "writing the updated .luaurc",
        ),
        (project_fixture::padded_aliases(), "backing up .luaurc"),
    ] {
        let project = tempfile::tempdir().unwrap();
        let config = project.path().join(".luaurc");
        fs::write(&config, &aliases).unwrap();
        let args = project_fixture::limit_args(
            &std::env::current_exe().unwrap(),
            &["--exact", std::thread::current().name().unwrap()],
        );
        let out = std::process::Command::new("python3")
            .args(args)
            .env(PHASE, expected)
            .current_dir(project.path())
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(fs::read_to_string(config).unwrap(), aliases);
        assert!(!project.path().join("Packages").exists());
        assert!(!project.path().join("loom.config.luau").exists());
    }
}
#[cfg(windows)]
#[test]
fn a_locked_alias_file_restores_the_previous_manifest_and_published_packages() {
    use std::os::windows::fs::OpenOptionsExt;
    let root = tempfile::tempdir().unwrap();
    let mut stage = tempfile::tempdir_in(root.path()).unwrap();
    let manifest = root.path().join("loom.config.luau");
    let alias_file = root.path().join(".luaurc");
    fs::write(&manifest, PROJECT).unwrap();
    let aliases = r#"{"aliases":{"mine":"./local"}}"#;
    fs::write(&alias_file, aliases).unwrap();
    stage_package(stage.path());
    // An editor may have the alias file open for reading without sharing delete access.
    let editor = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&alias_file)
        .unwrap();
    let install =
        |stage: &mut tempfile::TempDir| project::commit(root.path(), stage, &resolution());
    assert!(install(&mut stage).unwrap_err().contains(".luaurc"));
    assert_eq!(fs::read_to_string(&manifest).unwrap(), PROJECT);
    assert_eq!(fs::read_to_string(&alias_file).unwrap(), aliases);
    assert!(!root.path().join("Packages").exists());
    assert!(stage.path().join(FOLDER).is_dir());
    drop(editor);
    install(&mut stage).unwrap();
    assert!(root.path().join("Packages").join(FOLDER).is_dir());
}
#[cfg(target_os = "linux")]
#[path = "../../tests/support/install_faults.rs"]
mod faults;

#[cfg(target_os = "linux")]
#[test]
#[ignore = "Linux qualification requiring strace syscall error injection"]
fn filesystem_faults_preserve_recoverable_data() {
    const CHILD: &str = "NEOC_INSTALL_FS_FAULT_CHILD";
    if std::env::var_os(CHILD).is_some() {
        let root = std::env::current_dir().unwrap();
        let mut stage = tempfile::Builder::new()
            .prefix(".neoc-install-")
            .tempdir_in(&root)
            .unwrap();
        let graph = Resolution {
            root: "paint".into(),
            source: source::Source {
                repo: "example/paint".into(),
                rev: "v1.2.3".into(),
            },
            folders: vec!["paint@v1.2.3".into(), "pigment@one".into()],
            aliases: BTreeMap::from([("paint".into(), "./Packages/paint@v1.2.3".into())]),
        };
        for folder in &graph.folders {
            store(
                &stage.path().join(folder),
                &BTreeMap::from([("init.luau".into(), b"return 42".to_vec())]),
            )
            .unwrap();
        }
        let error = project::commit(&root, &mut stage, &graph).unwrap_err();
        println!("{error}");
        return;
    }
    for fault in faults::CASES {
        let root = tempfile::tempdir().unwrap();
        faults::setup(root.path());
        let output = std::process::Command::new("strace")
            .args(faults::command(fault))
            .arg(std::env::current_exe().unwrap())
            .args([
                "--ignored",
                "--exact",
                std::thread::current().name().unwrap(),
                "--nocapture",
            ])
            .current_dir(root.path())
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{} {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        faults::verify(root.path(), fault, &String::from_utf8_lossy(&output.stdout));
    }
}
