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
    fs::write(project.join("loom.config.luau"), PROJECT).unwrap();
    let config = "local name = 'mine'\nreturn {luau = {aliases = {[name] = './src'}}, callback = function() end}";
    fs::write(project.join(".config.luau"), config).unwrap();
    let staged = tempfile::tempdir().unwrap();
    stage_package(staged.path());
    project::commit(project, staged.path(), &resolution()).unwrap();
    let manifest = fs::read_to_string(project.join("loom.config.luau")).unwrap();
    let values = crate::manifest::evaluate(&manifest, "loom.config.luau").unwrap();
    assert_eq!(values["package"]["version"], "0.2.0");
    assert_eq!(values["neoc"]["entry"], "start.luau");
    let aliases = fs::read_to_string(project.join(".config.luau")).unwrap();
    assert_eq!(
        project::luau_settings(&aliases, ".config.luau").unwrap()["aliases"]["mine"],
        "./src"
    );
    assert!(!project.join(".luaurc").exists());

    stage_package(staged.path());
    let installed = project.join("Packages").join(FOLDER);
    fs::write(installed.join(".gitignore"), "target/").unwrap();
    project::commit(project, staged.path(), &resolution()).unwrap();
    fs::write(installed.join("src/init.luau"), "return mine").unwrap();
    assert!(
        project::commit(project, staged.path(), &resolution())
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
            PROJECT,
            r#"{"aliases":{"Colour":"./handwritten"}}"#,
            "already points elsewhere",
        ),
    ] {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path();
        fs::write(dir.join("loom.config.luau"), manifest).unwrap();
        fs::write(dir.join(".luaurc"), config).unwrap();
        let staged = tempfile::tempdir().unwrap();
        stage_package(staged.path());
        assert!(
            project::commit(dir, staged.path(), &resolution())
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
    let staged = tempfile::tempdir().unwrap();
    stage_package(staged.path());
    let mut packages = resolution();
    packages.folders.push("missing@v2".into());
    fs::write(root.path().join("loom.config.luau"), PROJECT).unwrap();
    let error = project::commit(root.path(), staged.path(), &packages).unwrap_err();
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
    let staged = tempfile::tempdir().unwrap();
    let packages = root.path().join("Packages");
    fs::create_dir(&packages).unwrap();
    let mut graph = resolution();
    graph.folders.push("missing@v2".into());
    stage_package(staged.path());
    assert!(project::commit(root.path(), staged.path(), &graph).is_err());
    assert_eq!(fs::read_dir(packages).unwrap().count(), 0);
    assert!(staged.path().join(FOLDER).is_dir());
}

#[test]
fn shared_pins_reuse_the_staged_root_and_keep_the_authors_repository_spelling() {
    let project = tempfile::tempdir().unwrap();
    let stage = tempfile::tempdir().unwrap();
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
    project::commit(project.path(), stage.path(), &resolved).unwrap();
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
        let staged = tempfile::tempdir().unwrap();
        let original = root.path().join(path);
        fs::create_dir_all(original.parent().unwrap()).unwrap();
        fs::write(&original, &content).unwrap();
        if path.ends_with("extra.luau") {
            fs::write(original.with_file_name("init.luau"), "return true").unwrap();
        }
        stage_package(staged.path());
        let error = project::commit(root.path(), staged.path(), &resolution()).unwrap_err();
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
        let stage = tempfile::tempdir().unwrap();
        let config = root.path().join(".luaurc");
        let original = project_fixture::crowded_aliases(kib);
        fs::write(&config, &original).unwrap();
        stage_package(stage.path());
        let install = || project::commit(root.path(), stage.path(), &resolution());
        if kib == 256 {
            assert!(
                install()
                    .unwrap_err()
                    .contains("adding package aliases would exceed 256 KiB")
            );
            assert_eq!(fs::read_to_string(&config).unwrap(), original);
            assert!(!root.path().join("Packages").exists());
            assert!(!root.path().join("loom.config.luau").exists());
        } else {
            install().unwrap();
            let updated = fs::read_to_string(&config).unwrap();
            let mut aliases: serde_json::Value = serde_json::from_str(&original).unwrap();
            aliases["aliases"]["colour"] = format!("./Packages/{FOLDER}").into();
            assert_eq!(
                serde_json::from_str::<serde_json::Value>(&updated).unwrap(),
                aliases
            );
            stage_package(stage.path());
            install().unwrap();
            assert_eq!(fs::read_to_string(&config).unwrap(), updated);
        }
    }
}

#[test]
fn generated_loom_manifests_fit_the_next_install_or_the_original_survives() {
    for kib in [255, 256] {
        let root = tempfile::tempdir().unwrap();
        let stage = tempfile::tempdir().unwrap();
        let manifest = root.path().join("loom.config.luau");
        let original = project_fixture::long_manifest(kib);
        fs::write(&manifest, &original).unwrap();
        stage_package(stage.path());
        let install = || project::commit(root.path(), stage.path(), &resolution());
        if kib == 256 {
            assert!(install().unwrap_err().contains("256 KiB"));
            assert_eq!(fs::read_to_string(&manifest).unwrap(), original);
            assert!(!root.path().join("Packages").exists());
            assert!(!root.path().join(".luaurc").exists());
        } else {
            install().unwrap();
            let updated = fs::read_to_string(&manifest).unwrap();
            assert!(updated.contains(&original));
            stage_package(stage.path());
            install().unwrap();
            assert_eq!(fs::read_to_string(&manifest).unwrap(), updated);
        }
    }
}
