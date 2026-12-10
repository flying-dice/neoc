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
    assert!(!root.path().join("Packages").join(FOLDER).exists());
    assert_eq!(
        fs::read_to_string(root.path().join("loom.config.luau")).unwrap(),
        PROJECT
    );
    assert!(!root.path().join(".luaurc").exists());
}
