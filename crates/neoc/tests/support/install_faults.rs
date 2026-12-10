use std::{fs, path::Path};
pub(crate) const MANIFEST: &str = "return {package={name='consumer'}}";
const RC: &str = r#"{"aliases":{"mine":"./mine"}}"#;
const SOURCE: &str = "return 123";

pub(crate) const CASES: [&str; 5] = [
    "an unavailable file lock",
    "a failed alias rename",
    "a failed manifest restore",
    "two failed restores",
    "a failed package directory cleanup",
];

pub(crate) fn setup(project: &Path) {
    fs::write(project.join("loom.config.luau"), MANIFEST).unwrap();
    fs::write(project.join(".luaurc"), RC).unwrap();
    fs::write(project.join("mine.luau"), SOURCE).unwrap();
}

pub(crate) fn command(fault: &str) -> Vec<String> {
    // Two verified package folders, the updated Loom manifest, then the alias file are published.
    // strace counts the real syscalls on the installing thread. It intercepts only the calls listed here.
    let faults = match fault {
        "an unavailable file lock" => vec!["flock:error=ENOLCK:when=1"],
        "a failed alias rename" => vec!["/^rename:error=EIO:when=4"],
        "a failed manifest restore" => vec!["/^rename:error=EIO:when=4..5"],
        "two failed restores" => vec!["/^rename:error=EIO:when=4..6"],
        "a failed package directory cleanup" => vec![
            "/^rename:error=EIO:when=4",
            "?rmdir,?unlinkat:error=EIO:when=1",
        ],
        _ => panic!("unknown Linux fault: {fault}"),
    };
    let mut args = vec![
        "-f".to_owned(),
        "-qq".into(),
        "-o".into(),
        "/dev/null".into(),
    ];
    for options in faults {
        args.extend(["-e".into(), format!("inject={options}")]);
    }
    args
}

pub(crate) fn verify(project: &Path, fault: &str, error: &str) {
    let packages = project.join("Packages");
    let read = |p: &str| fs::read_to_string(project.join(p)).unwrap();
    assert_eq!(read(".luaurc"), RC);
    assert_eq!(read("mine.luau"), SOURCE);
    let mut kept = fs::read_dir(project)
        .unwrap()
        .map(Result::unwrap)
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with(".neoc-install-")
        });
    if fault == "an unavailable file lock" || fault == "a failed alias rename" {
        let file = if fault == "an unavailable file lock" {
            ".neoc-install.lock"
        } else {
            ".luaurc"
        };
        assert!(
            error.contains(&project.join(file).display().to_string()),
            "{error}"
        );
        assert_eq!(read("loom.config.luau"), MANIFEST);
        assert!(!packages.exists());
        assert!(kept.next().is_none());
        return;
    }
    let recovery = kept
        .next()
        .expect("the recovery directory remains available")
        .path();
    assert!(kept.next().is_none());
    let retained = format!("recovery files retained in {}", recovery.display());
    assert!(error.contains(&retained), "{error}");
    assert!(
        error.contains(&project.join(".luaurc").display().to_string()),
        "{error}"
    );
    if fault == "a failed package directory cleanup" {
        assert_eq!(read("loom.config.luau"), MANIFEST);
        assert!(
            error.contains(&format!("removing {}", packages.display())),
            "{error}"
        );
        assert_eq!(fs::read_dir(packages).unwrap().count(), 0);
    } else {
        assert!(
            error.contains(&format!(
                "restoring {}",
                project.join("loom.config.luau").display()
            )),
            "{error}"
        );
        assert_ne!(read("loom.config.luau"), MANIFEST);
        assert_eq!(
            fs::read_to_string(recovery.join("loom.config.luau.original")).unwrap(),
            MANIFEST
        );
        assert!(!packages.join("paint@v1.2.3").exists());
        if fault == "two failed restores" {
            assert!(
                error.contains(&format!(
                    "restoring {}",
                    packages.join("pigment@one").display()
                )),
                "{error}"
            );
            assert!(
                error.contains(&format!("removing {}", packages.display())),
                "{error}"
            );
            assert!(packages.join("pigment@one/init.luau").is_file());
        } else {
            assert!(!packages.exists());
        }
    }
}
