pub(crate) fn crowded_aliases(kib: usize) -> String {
    let mut json = String::from(r#"{"aliases":{"mine":"./existing-code""#);
    for n in 0.. {
        let field = format!(r#","local-{n}":"./src/local-{n}""#);
        if json.len() + field.len() + 2 > kib * 1024 {
            break;
        }
        json.push_str(&field);
    }
    json.push_str("}}");
    json
}

pub(crate) fn long_manifest(kib: usize) -> String {
    let body = "\nreturn {package={name='consumer'}}";
    let prefix = "-- ";
    format!(
        "{prefix}{}{body}",
        "a".repeat(kib * 1024 - prefix.len() - body.len())
    )
}
#[cfg(unix)]
pub(crate) mod unix {
    use std::{
        fs,
        os::unix::{
            fs::{MetadataExt, PermissionsExt, chown},
            process::CommandExt,
        },
        path::{Path, PathBuf},
        process::Command,
    };

    /// Exercise ordinary owner permissions even when a container happens to run the tests as root.
    pub(crate) fn project() -> tempfile::TempDir {
        let root = tempfile::tempdir_in("/tmp").unwrap();
        for name in ["home", "work"] {
            let dir = root.path().join(name);
            fs::create_dir(&dir).unwrap();
            give_to_owner(&dir);
        }
        fs::set_permissions(root.path(), fs::Permissions::from_mode(0o711)).unwrap();
        root
    }

    fn give_to_owner(path: &Path) {
        if fs::metadata(path).unwrap().uid() == 0 {
            chown(path, Some(65534), Some(65534)).unwrap();
        }
    }

    pub(crate) fn command(root: &Path, program: &Path) -> Command {
        let mut cmd = Command::new(program);
        if fs::metadata(root).unwrap().uid() == 0 {
            // The original binary may be under root's private home. Use only this fixture's copy.
            let copy = root.join("installer-under-test");
            if !copy.exists() {
                fs::copy(program, &copy).unwrap();
                fs::set_permissions(&copy, fs::Permissions::from_mode(0o755)).unwrap();
            }
            cmd = Command::new(copy);
            cmd.gid(65534).uid(65534);
        }
        cmd.current_dir(root.join("work"))
            .env("HOME", root.join("home"));
        cmd
    }

    pub(crate) struct Restricted {
        path: PathBuf,
        before: fs::Permissions,
    }

    impl Drop for Restricted {
        fn drop(&mut self) {
            fs::set_permissions(&self.path, self.before.clone()).unwrap();
        }
    }

    pub(crate) fn prepare_download(project: &Path, obstacle: &str) {
        let lock = project.join(".neoc-install.lock");
        fs::write(&lock, "").unwrap();
        give_to_owner(&lock);
        if obstacle == "refusing the new manifest" {
            let packages = project.join("Packages");
            fs::create_dir(&packages).unwrap();
            give_to_owner(&packages);
            fs::write(packages.join("owner-note.txt"), "kept").unwrap();
        }
    }

    pub(crate) fn unreadable_package(
        project: &Path,
        folder: &str,
        entry: &str,
        contents: &str,
    ) -> Restricted {
        let packages = project.join("Packages");
        let installed = packages.join(folder);
        let file = installed.join(entry);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        give_to_owner(&packages);
        give_to_owner(&installed);
        fs::write(file, contents).unwrap();
        let before = fs::metadata(&installed).unwrap().permissions();
        fs::set_permissions(&installed, fs::Permissions::from_mode(0o111)).unwrap();
        Restricted {
            path: installed,
            before,
        }
    }

    pub(crate) fn restrict(project: &Path, obstacle: &str) -> Restricted {
        let (path, mode) = match obstacle {
            "a read-only project"
            | "refusing a new Packages directory"
            | "refusing the new manifest" => (project.to_owned(), 0o555),
            "denying access to project settings" => (project.to_owned(), 0o600),
            "a read-only installer lock" => {
                let lock = project.join(".neoc-install.lock");
                fs::write(&lock, "").unwrap();
                give_to_owner(&lock);
                (lock, 0o444)
            }
            "an unsearchable Packages" | "a read-only Packages" => {
                let packages = project.join("Packages");
                fs::create_dir(&packages).unwrap();
                give_to_owner(&packages);
                (
                    packages,
                    if obstacle.starts_with("an unsearchable") {
                        0o600
                    } else {
                        0o555
                    },
                )
            }
            other => panic!("unknown filesystem fixture {other}"),
        };
        let before = fs::metadata(&path).unwrap().permissions();
        fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
        Restricted { path, before }
    }
}
#[cfg(unix)]
pub(crate) fn padded_aliases() -> String {
    format!(
        r#"{}{{"aliases":{{"mine":"./existing-code"}}}}"#,
        " ".repeat(220 * 1024)
    )
}

/// Limit the installer subprocess to 192 KiB per file; the input fixtures have already been written.
#[cfg(unix)]
pub(crate) fn limit_args(program: &Path, args: &[&str]) -> Vec<String> {
    let script = "import os,resource,signal,sys; signal.signal(signal.SIGXFSZ,signal.SIG_IGN); resource.setrlimit(resource.RLIMIT_FSIZE,(196608,196608)); os.execv(sys.argv[1],sys.argv[1:])";
    [
        "-c".to_owned(),
        script.to_owned(),
        program.display().to_string(),
    ]
    .into_iter()
    .chain(args.iter().map(|s| (*s).to_owned()))
    .collect()
}

#[cfg(unix)]
use std::path::Path;
