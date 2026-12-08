use super::{
    fixtures::{EXPORTS, elf, elf_split, elf_with, macho, macho_with, pe},
    label::scan_files,
    requires::{calls, scan},
    seal::encode_tar,
    target::linked_libraries,
    *,
};
use neoc_vm_core::resolve::ModuleSource as _;
use std::collections::{BTreeMap, BTreeSet};

const ABI: &str = "neoc-module/1 luau/740 mlua/0.12.2";
const RUNTIME: &str = "0.3.0";
const LIB: &str = "Packages/fast_hash@v0.1.0/fast_hash/native/fast_hash.so";
const BASE: [&str; 3] = ["libc.so.6", "libm.so.6", "ld-linux-x86-64.so.2"];
const MACOS_ARM64: u32 = 0x0100_000c;

// ---------------------------------------------------------------- native libraries

fn good_lib() -> Vec<u8> {
    elf(0x3e, &BASE, Some(ABI))
}

// ---------------------------------------------------------------- inputs

/// A change to make to a good input, to see it refused.
type Edit<T> = Box<dyn Fn(&mut T)>;

fn file(path: &str, text: &str) -> (String, Vec<u8>) {
    (path.to_owned(), text.as_bytes().to_vec())
}

fn native(library: Option<Vec<u8>>) -> NativeInput {
    NativeInput {
        owner: "fast_hash@v0.1.0".into(),
        path: LIB.into(),
        library,
        sha256: None,
        has: vec![Target::LinuxX64],
    }
}

fn spec(target: Target) -> AppSpec {
    AppSpec {
        name: "hasher".into(),
        version: "1.0.0".into(),
        target,
        runtime: RUNTIME.into(),
        abi: ABI.into(),
        entry: "main.luau".into(),
        allow: vec!["net".into(), "fast_hash".into(), "net".into()],
        files: vec![
            file("main.luau", "local h = require(\"@neoc/hex\")\nlocal k = require(\"@hashkit\")\nreturn k"),
            file(".luaurc", "{\"aliases\":{\"hashkit\":\"./Packages/hashkit@v1.0.0\"}}"),
            file("loom.config.luau", "local _ = require(\"@lute/pkg\")\nreturn {}"),
            file("lib/a.luau", "return 1"),
            file("Packages/hashkit@v1.0.0/init.luau", "local c = require(\"@lute/crypto\")\nreturn c"),
        ],
        natives: Vec::new(),
        deprecated: BTreeSet::new(),
        compression: Compression::None,
    }
}

fn with_native(mut spec: AppSpec, library: Vec<u8>) -> AppSpec {
    spec.natives.push(native(Some(library)));
    spec
}

fn refused(result: Result<Sealed, NtarError>) -> Vec<String> {
    match result {
        Err(NtarError::Refused(refusal)) => refusal.problems,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn malformed(result: Result<impl std::fmt::Debug, NtarError>) -> String {
    match result {
        Err(NtarError::Malformed(message)) => message,
        other => panic!("expected a malformed app, got {other:?}"),
    }
}

fn sealed() -> Sealed {
    seal(with_native(spec(Target::LinuxX64), good_lib())).unwrap()
}

// ---------------------------------------------------------------- hostile archives

/// A tar of `entries` whose headers are canonical except for what `tweak` changes on each.
fn raw_tar(entries: &[(&str, &[u8])], tweak: impl Fn(&mut tar::Header)) -> Vec<u8> {
    let mut out = Vec::new();
    for (name, body) in entries {
        let mut header = tar::Header::new_gnu();
        header.as_old_mut().name[..name.len()].copy_from_slice(name.as_bytes());
        header.set_size(body.len() as u64);
        header.set_mode(0o644);
        header.set_mtime(0);
        header.set_uid(0);
        header.set_gid(0);
        tweak(&mut header);
        header.set_cksum();
        out.extend_from_slice(header.as_bytes());
        out.extend_from_slice(body);
        out.resize(out.len().div_ceil(512) * 512, 0);
    }
    out.extend([0u8; 1024]);
    out
}

/// The files and label of a sealed app, to edit and write again.
fn parts(sealed: &Sealed) -> (Label, BTreeMap<String, Vec<u8>>) {
    let app = App::from_bytes(&sealed.bytes).unwrap();
    (app.label().clone(), app.files().clone())
}

/// A canonical archive of `files` under `label`, which may disagree with them.
fn forge(label: &Label, files: &BTreeMap<String, Vec<u8>>) -> Vec<u8> {
    let mut all = files.clone();
    all.insert(LABEL.to_owned(), label.to_bytes());
    encode_tar(&all).unwrap()
}

/// `label` with `files` hashed again, as a forger who wants it to agree would write it.
fn relabel(mut label: Label, files: &BTreeMap<String, Vec<u8>>) -> Label {
    label.files = files.iter().map(|(path, bytes)| (path.clone(), sha256_hex(bytes))).collect();
    label
}

fn refused_on_read(bytes: &[u8]) -> Vec<String> {
    match App::from_bytes(bytes) {
        Err(NtarError::Refused(refusal)) => refusal.problems,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

// ---------------------------------------------------------------- writing

#[test]
fn the_same_inputs_give_the_same_bytes_whatever_order_they_come_in() {
    let first = sealed();
    assert_eq!(sealed().bytes, first.bytes);
    let mut reversed = with_native(spec(Target::LinuxX64), good_lib());
    reversed.files.reverse();
    reversed.allow.reverse();
    assert_eq!(seal(reversed).unwrap().bytes, first.bytes);
    assert_eq!(first.file_name, "hasher-1.0.0-linux_x64.app.ntar");
    assert_eq!(first.digest, sha256_hex(&first.bytes));
}

#[test]
fn the_bytes_are_pinned_so_a_change_to_the_format_is_seen_on_every_host() {
    // the same on Windows, Linux and macOS: nothing in the tar depends on the machine
    let pure = seal(spec(Target::WindowsX64)).unwrap();
    assert_eq!(
        pure.digest, "31d47f30dce5d2b2fe2362c1343fea991b84f744773a84e8070923c5daae07ff",
        "{}",
        pure.digest
    );
}

#[test]
fn the_archive_is_a_tar_in_name_order_with_fixed_metadata_and_the_label_among_the_files() {
    let bytes = sealed().bytes;
    let mut archive = tar::Archive::new(bytes.as_slice());
    let mut names = Vec::new();
    for entry in archive.entries().unwrap() {
        let entry = entry.unwrap();
        let header = entry.header();
        assert_eq!(
            (header.mtime().unwrap(), header.uid().unwrap(), header.gid().unwrap(), header.mode().unwrap()),
            (0, 0, 0, 0o644)
        );
        assert_eq!(header.entry_type(), tar::EntryType::Regular);
        names.push(entry.path().unwrap().to_string_lossy().into_owned());
    }
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted);
    assert_eq!(
        names,
        [
            ".luaurc",
            LIB,
            "Packages/hashkit@v1.0.0/init.luau",
            "lib/a.luau",
            "loom.config.luau",
            "main.luau",
            "ntar.json"
        ]
    );
}

#[test]
fn the_label_records_the_release_the_entry_the_grants_the_builtins_and_every_files_hash() {
    let sealed = sealed();
    let label = &sealed.label;
    assert_eq!((label.format, label.name.as_str(), label.version.as_str()), (1, "hasher", "1.0.0"));
    assert_eq!(
        (label.target, label.runtime.as_str(), label.abi.as_str(), label.entry.as_str()),
        (Target::LinuxX64, RUNTIME, ABI, "main.luau")
    );
    assert_eq!(label.allow, ["fast_hash", "net"]);
    // loom.config.luau requires @lute/pkg but is a manifest, not code the app runs
    assert_eq!(
        label.builtins,
        BTreeMap::from([
            ("@lute/crypto".to_owned(), vec!["hashkit@v1.0.0".to_owned()]),
            ("@neoc/hex".to_owned(), vec!["app".to_owned()]),
        ])
    );
    assert_eq!(label.files.len(), 6);
    assert_eq!(label.files["lib/a.luau"], sha256_hex(b"return 1"));
    assert_eq!(label.files[LIB], sha256_hex(&good_lib()));
    let json = String::from_utf8(label.to_bytes()).unwrap();
    assert!(json.starts_with("{\n  \"format\": 1,\n  \"name\": \"hasher\""), "{json}");
    assert_eq!(Label::from_bytes(json.as_bytes()).unwrap(), *label);
}

#[test]
fn a_gzip_copy_is_the_same_app_and_is_itself_deterministic() {
    let plain = seal(spec(Target::WindowsX64)).unwrap();
    let gzipped = || {
        let mut s = spec(Target::WindowsX64);
        s.compression = Compression::Gzip;
        seal(s).unwrap()
    };
    let gz = gzipped();
    assert_eq!(gz.file_name, "hasher-1.0.0-windows_x64.app.ntar.gz");
    assert_eq!(gz.digest, plain.digest);
    assert!(gz.bytes.starts_with(&[0x1f, 0x8b]));
    assert_eq!(gzipped().bytes, gz.bytes);
    let (from_gz, from_tar) = (App::from_bytes(&gz.bytes).unwrap(), App::from_bytes(&plain.bytes).unwrap());
    assert_eq!(from_gz.digest(), from_tar.digest());
    assert_eq!(from_gz.files(), from_tar.files());
}

#[test]
fn a_pure_luau_app_builds_for_every_target() {
    for target in Target::ALL {
        let sealed = seal(spec(target)).unwrap();
        assert_eq!(sealed.file_name, format!("hasher-1.0.0-{target}.app.ntar"));
        assert_eq!(App::from_bytes(&sealed.bytes).unwrap().label().target, target);
    }
}

#[test]
fn paths_are_cleaned_and_confined_to_the_archive() {
    let mut s = spec(Target::LinuxX64);
    s.files.push(file(".\\lib\\\\b.luau", "return 2"));
    s.files.push(file("./c//./d.luau", "return 3"));
    let label = seal(s).unwrap().label;
    assert!(label.files.contains_key("lib/b.luau") && label.files.contains_key("c/d.luau"));

    for (raw, why) in [
        ("../x.luau", "outside the app"),
        ("lib/../../x.luau", "outside the app"),
        ("a/../b.luau", "outside the app"),
        ("/etc/passwd", "absolute"),
        ("\\\\server\\share", "absolute"),
        ("C:\\x.luau", "cannot be in a file name"),
        ("", "empty"),
        (".", "empty"),
        ("a\0b", "cannot be in a file name"),
        ("CON.luau", "reserved on Windows"),
        ("lib/nul", "reserved on Windows"),
        ("a/name.", "ending in a dot"),
        ("a/b?.luau", "cannot be in a file name"),
        ("ntar.json", "the archive's own label"),
    ] {
        let mut s = spec(Target::LinuxX64);
        s.files.push(file(raw, "x"));
        let message = malformed(seal(s));
        assert!(message.contains(why), "{raw:?}: {message}");
    }
    let mut s = spec(Target::LinuxX64);
    s.files.push(file(&"a/".repeat(crate::MAX_PATH), "x"));
    assert!(malformed(seal(s)).contains("over 240"));
    let mut s = spec(Target::LinuxX64);
    s.files.push(file(&"n".repeat(256), "x"));
    assert!(malformed(seal(s)).contains("over 255 bytes"));
}

#[test]
fn files_that_cannot_be_unpacked_side_by_side_are_refused() {
    for (extra, why) in [
        (file("LIB/A.luau", "x"), "differs only in case"),
        (file("lib", "x"), "both a file and a folder"),
        (file("lib/a.luau", "x"), "given twice"),
        (file("./lib/a.luau", "x"), "given twice"),
    ] {
        let mut s = spec(Target::LinuxX64);
        s.files.push(extra);
        let message = malformed(seal(s));
        assert!(message.contains(why), "{message}");
    }
}

#[test]
fn what_cannot_be_written_is_malformed() {
    let cases: [(Edit<AppSpec>, &str); 7] = [
        (Box::new(|s| s.entry = "missing.luau".into()), "not one of the app's files"),
        (Box::new(|s| s.entry = "../main.luau".into()), "outside the app"),
        (Box::new(|s| s.name = "bad/name".into()), "not a plain name"),
        (Box::new(|s| s.version = String::new()), "not a plain name"),
        (Box::new(|s| s.abi = "luau/740".into()), "not 'neoc-module/N"),
        (Box::new(|s| s.allow = vec!["has space".into()]), "not a plain name"),
        (Box::new(|s| s.runtime = "-1".into()), "not a plain name"),
    ];
    for (edit, why) in cases {
        let mut s = spec(Target::LinuxX64);
        edit(&mut s);
        let message = malformed(seal(s));
        assert!(message.contains(why), "{message}");
    }
}

#[test]
fn the_limits_are_the_packages() {
    let mut s = spec(Target::LinuxX64);
    s.files.push(("big.bin".into(), vec![0u8; crate::MAX_FILES]));
    assert!(malformed(seal(s)).contains("over 32 MiB"));
    let mut s = spec(Target::LinuxX64);
    s.files.extend((0..=crate::MAX_ENTRIES).map(|n| (format!("f/{n}"), Vec::new())));
    assert!(malformed(seal(s)).contains("more than 2000 entries"));
}

#[test]
fn a_deprecated_builtin_is_warned_about_naming_who_uses_it() {
    let mut s = spec(Target::LinuxX64);
    s.deprecated = BTreeSet::from(["@lute/crypto".to_owned(), "@neoc/unused".to_owned()]);
    let sealed = seal(s).unwrap();
    assert_eq!(sealed.warnings, ["@lute/crypto is deprecated; used by hashkit@v1.0.0"]);
    assert!(sealed.label.builtins.contains_key("@lute/crypto"));
}

// ---------------------------------------------------------------- native libraries

#[test]
fn a_native_library_for_the_target_ships_where_its_alias_points() {
    let app = App::from_bytes(&sealed().bytes).unwrap();
    assert_eq!(app.files()[LIB], good_lib());
    // arm64 needs an arm64 ELF with the arm64 loader; macOS a thin arm64 Mach-O
    let arm =
        with_native(spec(Target::LinuxArm64), elf(0xb7, &["libc.so.6", "ld-linux-aarch64.so.1"], Some(ABI)));
    seal(arm).unwrap();
    seal(with_native(spec(Target::MacosArm64), macho(MACOS_ARM64, ABI))).unwrap();
}

#[test]
fn a_package_with_no_binary_for_the_target_is_named() {
    let mut s = spec(Target::MacosArm64);
    s.natives.push(native(None));
    assert_eq!(refused(seal(s)), ["fast_hash@v0.1.0 has no binary for macos_arm64 (it has: linux_x64)"]);
    let mut s = spec(Target::MacosArm64);
    let mut none = native(None);
    none.has.clear();
    s.natives.push(none);
    assert_eq!(refused(seal(s)), ["fast_hash@v0.1.0 has no binary for macos_arm64 (it has: none)"]);
}

#[test]
fn windows_takes_no_native_package_but_a_pure_app_builds() {
    let problems = refused(seal(with_native(spec(Target::WindowsX64), pe(0x8664, ABI))));
    assert_eq!(problems, ["fast_hash@v0.1.0: native modules are not supported on Windows (decision 009)"]);
    let mut none = spec(Target::WindowsX64);
    none.natives.push(native(None));
    assert_eq!(refused(seal(none)), problems);
    // and a library smuggled in as a plain file is refused all the same
    let mut hidden = spec(Target::WindowsX64);
    hidden.files.push(("native/x.dll".into(), pe(0x8664, ABI)));
    assert_eq!(refused(seal(hidden)), ["app: native modules are not supported on Windows (decision 009)"]);
}

#[test]
fn a_checksum_other_than_the_one_given_is_refused() {
    let library = good_lib();
    let mut s = spec(Target::LinuxX64);
    let mut input = native(Some(library.clone()));
    input.sha256 = Some(sha256_hex(&library).to_uppercase());
    s.natives.push(input);
    seal(s).unwrap();
    let mut s = spec(Target::LinuxX64);
    let mut input = native(Some(library));
    input.sha256 = Some("0".repeat(64));
    s.natives.push(input);
    assert_eq!(
        refused(seal(s)),
        ["fast_hash@v0.1.0 linux_x64: checksum does not match the sha256 given for it"]
    );
}

#[test]
fn a_library_of_the_wrong_format_architecture_or_abi_is_refused_with_its_package_and_target() {
    let other_abi = "neoc-module/1 luau/741 mlua/0.12.2";
    let cases: [(Vec<u8>, String); 7] = [
        (macho(MACOS_ARM64, ABI), "binary is macho, linux_x64 needs elf".into()),
        (pe(0x8664, ABI), "binary is pe, linux_x64 needs elf".into()),
        (b"plain text".to_vec(), "binary is not a native library, linux_x64 needs elf".into()),
        (elf(0xb7, &BASE, Some(ABI)), "binary is built for arm64, linux_x64 needs x64".into()),
        (
            elf(0x03, &BASE, Some(ABI)),
            "binary is built for an unsupported architecture, linux_x64 needs x64".into(),
        ),
        (elf(0x3e, &BASE, None), "binary carries no neoc module ABI (is it built on neoc-module?)".into()),
        (elf(0x3e, &BASE, Some(other_abi)), format!("built for '{other_abi}', NeoC {RUNTIME} is '{ABI}'")),
    ];
    for (library, why) in cases {
        let problems = refused(seal(with_native(spec(Target::LinuxX64), library)));
        assert_eq!(problems, [format!("fast_hash@v0.1.0 linux_x64: {why}")]);
    }
    // a fat Mach-O is not one architecture
    let fat = [&[0xca, 0xfe, 0xba, 0xbe][..], ABI.as_bytes()].concat();
    let problems = refused(seal(with_native(spec(Target::MacosArm64), fat)));
    assert!(
        problems[0].contains("binary is built for an unsupported architecture, macos_arm64 needs arm64"),
        "{problems:?}"
    );
    // a Mach-O for Intel is not arm64, and one for another CPU is no architecture a target takes
    let problems = refused(seal(with_native(spec(Target::MacosArm64), macho(0x0100_0007, ABI))));
    assert!(problems[0].contains("binary is built for x64, macos_arm64 needs arm64"), "{problems:?}");
    let problems = refused(seal(with_native(spec(Target::MacosArm64), macho(0x12, ABI))));
    assert!(problems[0].contains("an unsupported architecture, macos_arm64"), "{problems:?}");
    // a 32-bit ELF is not x64 either
    let mut thirty_two = good_lib();
    thirty_two[4] = 1;
    let problem = &refused(seal(with_native(spec(Target::LinuxX64), thirty_two)))[0];
    assert!(problem.starts_with("fast_hash@v0.1.0 linux_x64: binary "), "{problem}");
    // an x64 PE is not an arm64 one, and a PE with a bad signature is no PE
    let mut pe_arm = pe(0xaa64, ABI);
    assert_eq!(
        native_problem("p", Target::LinuxX64, RUNTIME, ABI, &pe_arm).unwrap(),
        "p linux_x64: binary is pe, linux_x64 needs elf"
    );
    pe_arm[0x40] = b'X';
    assert!(looks_native("x.dll", &pe_arm) && !looks_native("x", &pe_arm));
}

#[test]
fn a_linux_library_linking_outside_the_system_base_is_refused() {
    let leaky = elf(0x3e, &["libc.so.6", "libssl.so.3", "libcrypto.so.3"], Some(ABI));
    let problems = refused(seal(with_native(spec(Target::LinuxX64), leaky)));
    assert_eq!(
        problems,
        ["fast_hash@v0.1.0 linux_x64: not self-contained, links libssl.so.3, libcrypto.so.3"]
    );
    // the arm64 loader is not the x64 loader
    let wrong_loader = elf(0xb7, &["libc.so.6", "ld-linux-x86-64.so.2"], Some(ABI));
    let problems = refused(seal(with_native(spec(Target::LinuxArm64), wrong_loader)));
    assert!(problems[0].contains("links ld-linux-x86-64.so.2"), "{problems:?}");
    // a library cut short cannot be read as an object, and one with no dynamic section cannot be shown self-contained
    let mut cut = good_lib();
    cut.truncate(200);
    assert!(refused(seal(with_native(spec(Target::LinuxX64), cut)))[0].contains("elf"));
    let mut no_dynamic = good_lib();
    no_dynamic[64 + 56..64 + 56 + 4].copy_from_slice(&0u32.to_le_bytes()); // the second program header is no longer PT_DYNAMIC
    let problem = &refused(seal(with_native(spec(Target::LinuxX64), no_dynamic)))[0];
    assert!(problem.contains("linkage cannot be read: it has no dynamic segment"), "{problem}");
}

#[test]
fn every_problem_in_every_package_is_given_not_only_the_first() {
    let mut s = spec(Target::LinuxX64);
    s.natives.push(native(Some(macho(MACOS_ARM64, ABI))));
    s.natives.push(NativeInput {
        owner: "simd_json@v0.1.0".into(),
        path: "native/simd_json.so".into(),
        library: None,
        sha256: None,
        has: vec![Target::LinuxArm64, Target::MacosArm64],
    });
    let problems = refused(seal(s));
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(
        problems[1]
            .starts_with("simd_json@v0.1.0 has no binary for linux_x64 (it has: linux_arm64, macos_arm64)")
    );
    let text = Refusal { problems }.to_string();
    assert!(
        text.starts_with("  - fast_hash@v0.1.0 linux_x64: binary is macho")
            && text.contains("\n  - simd_json@v0.1.0"),
        "{text}"
    );
}

#[test]
fn a_library_is_known_by_its_header_not_only_its_name() {
    // an alias may point at a library with no extension, and an extension may hide nothing
    let mut s = spec(Target::LinuxX64);
    s.files.push(("native/fast_hash".into(), macho(MACOS_ARM64, ABI)));
    assert_eq!(refused(seal(s)), ["app linux_x64: binary is macho, linux_x64 needs elf"]);
    let mut s = spec(Target::LinuxX64);
    s.files.push(("native/libfoo.so.1".into(), b"not a library".to_vec()));
    assert!(refused(seal(s))[0].contains("binary is not a native library"));
    assert!(looks_native("a/b.DLL", b"") && looks_native("lib.dylib", b"") && looks_native("x", &good_lib()));
    // a header that is only a few bytes of a magic number is not a library
    assert!(!looks_native("x", b"\x7fELF"));
    assert!(
        !looks_native("a.luau", b"return 1")
            && !looks_native("x", b"MZ not a pe")
            && !looks_native("so", b"")
    );
    // an undeclared library that is good is let through, and read back
    let mut s = spec(Target::LinuxX64);
    s.files.push(("native/ok".into(), good_lib()));
    assert!(App::from_bytes(&seal(s).unwrap().bytes).is_ok());
}

#[test]
fn the_abi_is_found_among_other_strings_and_must_be_whole() {
    assert_eq!(abi_in(b"junk neoc-module/1 luau/740 mlua/0.12.2\0more").as_deref(), Some(ABI));
    assert_eq!(
        abi_in(b"neoc-module/1 luau/740 mlua/0.12.2neoc-module/9 luau/9 mlua/9").as_deref(),
        Some(ABI)
    );
    assert_eq!(
        abi_in(b"neoc-module/x neoc-module/2 luau/741 mlua/0.13.0.").as_deref(),
        Some("neoc-module/2 luau/741 mlua/0.13.0")
    );
    for bad in [
        &b"neoc-module/1 luau/ mlua/1"[..],
        b"neoc-module/1 luau/7",
        b"neoc-module/1 luau/7 mlua/.1",
        b"neoc-module/",
        b"",
    ] {
        assert_eq!(abi_in(bad), None, "{}", String::from_utf8_lossy(bad));
    }
}

#[test]
fn linkage_is_read_from_a_real_binary_and_from_the_fixtures_alike() {
    // this test binary is a real native executable of the host: what it links is what the loader will ask for
    let exe = std::fs::read(std::env::current_exe().unwrap()).unwrap();
    assert!(looks_native("test", &exe));
    if cfg!(all(target_os = "linux", target_env = "gnu")) {
        let linked = linked_libraries(&exe).unwrap();
        assert!(linked.iter().any(|name| name == "libc.so.6"), "{linked:?}");
    } else if cfg!(target_os = "macos") {
        let linked = linked_libraries(&exe).unwrap();
        assert!(linked.iter().any(|name| name == "/usr/lib/libSystem.B.dylib"), "{linked:?}");
    }
    assert_eq!(linked_libraries(&elf(0x3e, &["a.so", "b.so.1"], None)).unwrap(), ["a.so", "b.so.1"]);
    assert_eq!(linked_libraries(&macho(MACOS_ARM64, ABI)).unwrap(), ["/usr/lib/libSystem.B.dylib"]);
    assert!(linked_libraries(b"ELF").is_err());
    assert!(linked_libraries(&pe(0x8664, ABI)).is_err());
}

// ---------------------------------------------------------------- reading

#[test]
fn what_is_written_is_read_back_and_written_again_to_the_same_bytes() {
    let sealed = sealed();
    let app = App::from_bytes(&sealed.bytes).unwrap();
    assert_eq!(app.label(), &sealed.label);
    assert_eq!(app.digest(), sealed.digest);
    assert!(!app.files().contains_key(LABEL));
    let rewritten = seal(AppSpec {
        files: app
            .files()
            .iter()
            .filter(|(path, _)| *path != LIB)
            .map(|(p, b)| (p.clone(), b.clone()))
            .collect(),
        natives: vec![native(Some(app.files()[LIB].clone()))],
        allow: app.label().allow.clone(),
        ..spec(Target::LinuxX64)
    })
    .unwrap();
    assert_eq!(rewritten.bytes, sealed.bytes);
}

#[test]
fn an_app_is_run_from_memory_through_its_package() {
    let package = App::from_bytes(&sealed().bytes).unwrap().into_package();
    assert!(package.exists("lib/a.luau") && package.is_dir("Packages/hashkit@v1.0.0"));
    assert_eq!(package.read("main.luau").unwrap(), spec(Target::LinuxX64).files[0].1);
}

#[test]
fn an_app_unpacks_once_into_a_private_folder_and_a_folder_already_there_must_be_the_app() {
    let app = App::from_bytes(&sealed().bytes).unwrap();
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join(app.digest());
    assert!(app.unpack(&dir).unwrap());
    assert_eq!(std::fs::read(dir.join(LIB)).unwrap(), good_lib());
    assert_eq!(std::fs::read_to_string(dir.join("lib/a.luau")).unwrap(), "return 1");
    assert!(!dir.join(LABEL).exists());
    // once: unpacking again checks the folder, writes nothing, and leaves no staging folder
    assert!(!app.unpack(&dir).unwrap());
    assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 1);
    // a folder that has been changed, added to or cut down is not the app: refused, and left as it is
    let file = dir.join("lib/a.luau");
    std::fs::write(&file, "changed").unwrap();
    assert!(app.unpack(&dir).unwrap_err().to_string().contains("lib/a.luau has been changed"));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "changed");
    std::fs::write(&file, "return 1").unwrap();
    std::fs::write(dir.join("extra.luau"), "x").unwrap();
    assert!(app.unpack(&dir).unwrap_err().to_string().contains("extra.luau is not one of its files"));
    std::fs::remove_file(dir.join("extra.luau")).unwrap();
    std::fs::remove_file(&file).unwrap();
    assert!(app.unpack(&dir).unwrap_err().to_string().contains("lib/a.luau is missing"));
    // a file where the folder should be is not the app either
    let other = root.path().join("not-a-folder");
    std::fs::write(&other, "x").unwrap();
    assert!(app.unpack(&other).unwrap_err().to_string().contains("it is not a folder"));
    // a cache folder that cannot be made is an error and leaves nothing behind
    let blocked = root.path().join("file");
    std::fs::write(&blocked, "x").unwrap();
    assert!(app.unpack(&blocked.join("inside")).is_err());
    assert!(
        std::fs::read_dir(root.path()).unwrap().all(|e| !e
            .unwrap()
            .file_name()
            .to_string_lossy()
            .ends_with(".partial"))
    );
}

#[cfg(unix)]
#[test]
fn a_link_where_the_app_folder_or_a_file_of_it_should_be_is_never_followed() {
    use std::os::unix::fs::{PermissionsExt as _, symlink};
    let app = App::from_bytes(&sealed().bytes).unwrap();
    let root = tempfile::tempdir().unwrap();
    // a link in place of the folder, to a folder that holds the right files
    let real = root.path().join("real");
    assert!(app.unpack(&real).unwrap());
    let link = root.path().join(app.digest());
    symlink(&real, &link).unwrap();
    assert!(app.unpack(&link).unwrap_err().to_string().contains("it is not a folder"));
    // a link in place of a file
    std::fs::remove_file(real.join("lib/a.luau")).unwrap();
    symlink(real.join("main.luau"), real.join("lib/a.luau")).unwrap();
    assert!(app.unpack(&real).unwrap_err().to_string().contains("a link or another kind of entry"));
    // a cache folder others can write to is refused
    let shared = root.path().join("shared");
    std::fs::create_dir(&shared).unwrap();
    std::fs::set_permissions(&shared, std::fs::Permissions::from_mode(0o777)).unwrap();
    assert!(app.unpack(&shared.join("x")).unwrap_err().to_string().contains("writable by others"));
    // what is written is private to the user
    let private = root.path().join("private");
    assert!(app.unpack(&private).unwrap());
    assert_eq!(std::fs::metadata(&private).unwrap().permissions().mode() & 0o077, 0);
    assert_eq!(std::fs::metadata(private.join("main.luau")).unwrap().permissions().mode() & 0o077, 0);
}

#[test]
fn unpacking_in_two_threads_leaves_one_verified_folder() {
    let app = std::sync::Arc::new(App::from_bytes(&sealed().bytes).unwrap());
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join(app.digest());
    let handles: Vec<_> = (0..4)
        .map(|_| {
            let (app, dir) = (app.clone(), dir.clone());
            std::thread::spawn(move || app.unpack(&dir))
        })
        .collect();
    let wrote: Vec<bool> = handles.into_iter().map(|h| h.join().unwrap().unwrap()).collect();
    assert_eq!(wrote.iter().filter(|w| **w).count(), 1, "{wrote:?}");
    assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 1);
}

#[test]
fn something_that_is_not_an_app_is_malformed() {
    assert!(malformed(App::from_bytes(b"")).contains("no ntar.json"));
    assert!(malformed(App::from_bytes(&[0x28, 0xb5, 0x2f, 0xfd, 0])).contains(".zst is reserved"));
    assert!(malformed(App::from_bytes(&[0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 255, 1, 2])).contains("broken .gz"));
    let junk = App::from_bytes(&[7u8; 600]);
    assert!(malformed(junk).contains("broken tar"));
    let no_label = raw_tar(&[("main.luau", b"return 1")], |_| {});
    assert!(malformed(App::from_bytes(&no_label)).contains("no ntar.json"));
    let bad_label = raw_tar(&[("ntar.json", b"{\"format\":1}")], |_| {});
    assert!(malformed(App::from_bytes(&bad_label)).contains("not a valid label"));
}

#[test]
fn a_tar_that_is_not_canonical_is_refused() {
    let sealed = sealed();
    let (label, files) = parts(&sealed);
    let mut all = files;
    all.insert(LABEL.to_owned(), label.to_bytes());
    let entries: Vec<(&str, &[u8])> = all.iter().map(|(p, b)| (p.as_str(), b.as_slice())).collect();
    // the same files and a good label, written with a time, an owner, a mode: not the sealed form
    assert!(App::from_bytes(&raw_tar(&entries, |_| {})).is_ok());
    for tweak in [
        (|h: &mut tar::Header| h.set_mtime(1)) as fn(&mut tar::Header),
        |h| h.set_uid(1000),
        |h| h.set_gid(1000),
        |h| h.set_mode(0o755),
    ] {
        let message = malformed(App::from_bytes(&raw_tar(&entries, tweak)));
        assert!(message.contains("canonical sealed form"), "{message}");
    }
    // trailing bytes after the end of the archive
    let mut padded = sealed.bytes;
    padded.extend([0u8; 512]);
    assert!(malformed(App::from_bytes(&padded)).contains("canonical sealed form"));
}

#[test]
fn links_folders_devices_and_hostile_names_are_refused_before_anything_else() {
    for kind in
        [tar::EntryType::Symlink, tar::EntryType::Link, tar::EntryType::Directory, tar::EntryType::Char]
    {
        let tar = raw_tar(&[("main.luau", b"")], |h| h.set_entry_type(kind));
        assert!(malformed(App::from_bytes(&tar)).contains("not a regular file"), "{kind:?}");
    }
    for (name, why) in [
        ("../evil", "outside the app"),
        ("a/../../evil", "outside the app"),
        ("/etc/passwd", "absolute"),
        ("a\\b", "not a clean path"),
        ("./main.luau", "not a clean path"),
        ("a//b", "not a clean path"),
        ("C:evil", "cannot be in a file name"),
    ] {
        let message = malformed(App::from_bytes(&raw_tar(&[(name, b"x")], |_| {})));
        assert!(message.contains(why), "{name}: {message}");
    }
    let mut not_utf8 = raw_tar(&[("aXb", b"x")], |_| {});
    not_utf8[1] = 0xff;
    // the header checksum no longer matches, which the tar reader refuses first; either way it is refused
    assert!(matches!(App::from_bytes(&not_utf8), Err(NtarError::Malformed(_))));
    let mut not_utf8 = raw_tar(&[("aXb", b"x")], |_| {});
    not_utf8[1] = 0xff;
    let sum: u32 = not_utf8[..512]
        .iter()
        .enumerate()
        .map(|(i, b)| if (148..156).contains(&i) { 32 } else { u32::from(*b) })
        .sum();
    not_utf8[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    assert!(malformed(App::from_bytes(&not_utf8)).contains("not UTF-8"));
}

#[test]
fn entries_out_of_order_or_repeated_are_refused() {
    for entries in [vec![("b", &b"1"[..]), ("a", b"2")], vec![("a", b"1"), ("a", b"2")]] {
        let message = malformed(App::from_bytes(&raw_tar(&entries, |_| {})));
        assert!(message.contains("not in name order, or repeat"), "{message}");
    }
}

#[test]
fn an_archive_over_the_limits_is_refused_without_reading_it_all() {
    let many: Vec<(String, &[u8])> =
        (0..=crate::MAX_ENTRIES).map(|n| (format!("f{n:05}"), &b""[..])).collect();
    let many: Vec<(&str, &[u8])> = many.iter().map(|(p, b)| (p.as_str(), *b)).collect();
    assert!(malformed(App::from_bytes(&raw_tar(&many, |_| {}))).contains("more than 2000 entries"));
    // a file over the limit is read no further than the limit
    let big = vec![0u8; crate::MAX_FILES + 1];
    assert!(malformed(App::from_bytes(&raw_tar(&[("big", &big)], |_| {}))).contains("over 32 MiB"));
    // a bomb: tiny compressed, huge once decompressed
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    std::io::Write::write_all(&mut gz, &vec![0u8; crate::MAX_FILES * 2]).unwrap();
    let bomb = gz.finish().unwrap();
    assert!(bomb.len() < crate::MAX_ARCHIVE);
    assert!(malformed(App::from_bytes(&bomb)).contains("too big once decompressed"));
    assert!(malformed(App::from_bytes(&vec![1u8; crate::MAX_ARCHIVE + 1])).contains("over 64 MiB"));
}

#[test]
fn a_label_that_disagrees_with_the_files_is_refused() {
    let (label, files) = parts(&sealed());
    // a changed file, an added file, a removed file
    let mut changed = files.clone();
    changed.insert("lib/a.luau".into(), b"return 666".to_vec());
    assert!(
        malformed(App::from_bytes(&forge(&label, &changed)))
            .contains("lib/a.luau: does not match its sha256")
    );
    let mut added = files.clone();
    added.insert("extra.luau".into(), b"return 1".to_vec());
    assert!(
        malformed(App::from_bytes(&forge(&label, &added)))
            .contains("extra.luau is in the archive but not in ntar.json")
    );
    let mut removed = files.clone();
    removed.remove("lib/a.luau");
    assert!(
        malformed(App::from_bytes(&forge(&label, &removed)))
            .contains("lib/a.luau is in ntar.json but not in the archive")
    );
    // a forged label: an entry that is not a file, a bad hash, another format, the label itself, an unknown field,
    // grants out of order, a built-in no runtime has
    let edits: [(Edit<Label>, &str); 7] = [
        (Box::new(|l| l.entry = "gone.luau".into()), "not one of the app's files"),
        (Box::new(|l| l.entry = "./main.luau".into()), "not a clean path"),
        (
            Box::new(|l| drop(l.files.insert("lib/a.luau".into(), "XYZ".into()))),
            "not 64 lowercase hex digits",
        ),
        (Box::new(|l| l.format = 2), "format 2"),
        (
            Box::new(|l| drop(l.files.insert("ntar.json".into(), "0".repeat(64)))),
            "not a clean path of the app",
        ),
        (Box::new(|l| l.allow = vec!["z".into(), "a".into()]), "allow is not sorted"),
        (
            Box::new(|l| drop(l.builtins.insert("@nobody/x".into(), vec!["app".into()]))),
            "not a built-in module",
        ),
    ];
    for (edit, why) in edits {
        let mut bad = label.clone();
        edit(&mut bad);
        let message = malformed(App::from_bytes(&forge(&bad, &files)));
        assert!(message.contains(why), "{message}");
    }
    let json =
        String::from_utf8(label.to_bytes()).unwrap().replace("\"format\"", "\"extra\": 1,\n  \"format\"");
    assert!(malformed(Label::from_bytes(json.as_bytes())).contains("unknown field"));
}

#[test]
fn a_label_that_hides_a_builtin_the_files_require_is_refused() {
    let (label, mut files) = parts(&sealed());
    files.insert("lib/net.luau".into(), b"return require(\"@neocloud/http\")".to_vec());
    let mut label = relabel(label, &files);
    let message = malformed(App::from_bytes(&forge(&label, &files)));
    assert!(message.contains("@neocloud/http is required by app, which ntar.json does not say"), "{message}");
    // naming it, but for another package, is not naming it for this one
    label.builtins.insert("@neocloud/http".into(), vec!["hashkit@v1.0.0".into()]);
    assert!(malformed(App::from_bytes(&forge(&label, &files))).contains("required by app"));
    label.builtins.insert("@neocloud/http".into(), vec!["app".into()]);
    assert!(App::from_bytes(&forge(&label, &files)).is_ok());
}

#[test]
fn a_forged_archive_cannot_smuggle_a_library_the_build_would_refuse() {
    let (label, mut files) = parts(&sealed());
    // a library of another format, hashed into a label that agrees with it
    files.insert(LIB.into(), macho(MACOS_ARM64, ABI));
    let forged = relabel(label, &files);
    assert_eq!(
        refused_on_read(&forge(&forged, &files)),
        ["fast_hash@v0.1.0 linux_x64: binary is macho, linux_x64 needs elf"]
    );
    // a native library in a Windows app
    let (label, mut files) = parts(&seal(spec(Target::WindowsX64)).unwrap());
    files.insert("native/x.dll".into(), pe(0x8664, ABI));
    let label = relabel(label, &files);
    assert_eq!(
        refused_on_read(&forge(&label, &files)),
        ["app: native modules are not supported on Windows (decision 009)"]
    );
}

// ---------------------------------------------------------------- admission

fn label_requiring(target: Target, modules: &[&str]) -> Label {
    let mut s = spec(target);
    let lines: Vec<String> = modules.iter().map(|m| format!("require(\"{m}\")")).collect();
    let source = lines.join(
        "
",
    );
    s.files = vec![file("main.luau", &source)];
    seal(s).unwrap().label
}

#[test]
fn an_app_for_another_target_is_refused_naming_both() {
    let label = label_requiring(Target::MacosArm64, &[]);
    let host = Host::neoc(Target::LinuxX64, RUNTIME, ABI);
    assert_eq!(
        host.admit_label(&label).unwrap_err().to_string(),
        "this is a macos_arm64 app; this machine is linux_x64"
    );
    assert!(Host::neoc(Target::MacosArm64, RUNTIME, ABI).admit_label(&label).is_ok());
}

#[test]
fn an_app_for_another_abi_is_refused() {
    let label = label_requiring(Target::LinuxX64, &[]);
    let host = Host::neoc(Target::LinuxX64, "0.4.0", "neoc-module/1 luau/741 mlua/0.12.2");
    assert_eq!(
        host.admit_label(&label).unwrap_err().to_string(),
        "this app needs native ABI 'neoc-module/1 luau/740 mlua/0.12.2'; this runtime is 'neoc-module/1 luau/741 mlua/0.12.2'"
    );
}

#[test]
fn a_builtin_this_runtime_does_not_provide_is_refused_and_neocloud_accepts_it() {
    let label = label_requiring(Target::LinuxX64, &["@neocloud/http", "@neoc/hex"]);
    let neoc = Host::neoc(Target::LinuxX64, RUNTIME, ABI);
    assert_eq!(
        neoc.admit_label(&label).unwrap_err().to_string(),
        "this app needs @neocloud/http (used by app), which only neocloud provides"
    );
    let cloud = Host::neocloud(Target::LinuxX64, RUNTIME, ABI);
    assert_eq!(cloud.admit_label(&label), Ok(()));
    // the same check, from the archive, by either host
    let mut s = spec(Target::LinuxX64);
    s.files.push(file("lib/http.luau", "return require(\"@neocloud/http\")"));
    let app = App::from_bytes(&seal(s).unwrap().bytes).unwrap();
    assert!(neoc.admit(&app).is_err());
    assert!(cloud.admit(&app).is_ok());
}

#[test]
fn every_reason_is_given_and_a_module_no_runtime_provides_says_so() {
    let mut label = label_requiring(Target::MacosArm64, &["@neoc/hex"]);
    label.builtins.insert("@neocloud/http".into(), vec!["a@v1".into(), "app".into()]);
    label.builtins.insert("@std/x".into(), vec!["app".into()]);
    let mut host = Host::neoc(Target::LinuxX64, RUNTIME, "neoc-module/1 luau/741 mlua/0.12.2");
    let refusal = host.admit_label(&label).unwrap_err();
    assert_eq!(refusal.problems.len(), 3, "{refusal}");
    assert!(refusal.to_string().contains("(used by a@v1, app), which only neocloud provides"));
    // a runtime the catalog does not know provides nothing, and neocloud's modules then have no provider here
    host.provider = "elsewhere".into();
    host.catalog.providers.retain(|p| p.name == "neoc");
    let refusal = host.admit_label(&label).unwrap_err();
    assert!(
        refusal.problems.iter().any(|p| p.contains("@neoc/hex (used by app), which only neoc provides")),
        "{refusal}"
    );
    assert!(
        refusal
            .problems
            .iter()
            .any(|p| p.contains("@neocloud/http (used by a@v1, app), which no runtime provides")),
        "{refusal}"
    );
}

#[test]
fn a_package_is_not_an_app_and_an_app_is_not_a_package() {
    assert_eq!(Kind::of("a/b\\hasher-1.0.0-linux_x64.APP.NTAR.GZ"), Some(Kind::App));
    assert_eq!(Kind::of("hasher-1.0.0.lib.ntar"), Some(Kind::Lib));
    assert_eq!(Kind::of("hasher.tar"), None);
    assert!(
        require_app("hasher-1.0.0-linux_x64.app.ntar").is_ok()
            && require_lib("hasher-1.0.0.lib.ntar.gz").is_ok()
    );
    assert_eq!(
        require_app("hasher-1.0.0.lib.ntar").unwrap_err().to_string(),
        "hasher-1.0.0.lib.ntar is a package to install, not an app to run"
    );
    assert_eq!(
        require_lib("hasher-1.0.0-linux_x64.app.ntar").unwrap_err().to_string(),
        "hasher-1.0.0-linux_x64.app.ntar is an app to run, not a package to install"
    );
    assert_eq!(require_app("x.zip").unwrap_err().to_string(), "x.zip is not an .app.ntar");
    assert_eq!(require_lib("x.zip").unwrap_err().to_string(), "x.zip is not a .lib.ntar");
}

#[test]
fn the_current_machine_is_a_target_and_targets_round_trip() {
    assert!(Target::current().is_some(), "this test machine is one of the four targets");
    for target in Target::ALL {
        assert_eq!(Target::parse(target.as_str()), Some(target));
        assert_eq!(serde_json::to_string(&target).unwrap(), format!("\"{target}\""));
    }
    assert_eq!(Target::parse("linux_x86"), None);
    assert!(Target::ALL.windows(2).all(|pair| pair[0].as_str() < pair[1].as_str()));
    assert_eq!(Target::LinuxArm64.library_extension(), "so");
    assert_eq!(Target::MacosArm64.library_extension(), "dylib");
    assert_eq!(Target::WindowsX64.library_extension(), "dll");
}

// ---------------------------------------------------------------- review follow-up

fn names_in(source: &str) -> Vec<String> {
    requires_of([("main.luau", source.as_bytes())]).builtins.into_keys().collect()
}

#[test]
fn requires_are_read_from_the_syntax_not_from_the_text() {
    // the forms Luau accepts, in any quoting, and the alias in any case as the runtime canonicalises it
    for source in [
        r#"local a = require("@neoc/hex")"#,
        "local a = require('@neoc/hex')",
        r#"local a = require "@neoc/hex""#,
        "local a = require[[@neoc/hex]]",
        "local a = require[==[@neoc/hex]==]",
        r#"local a = require("@NEOC/hex")"#,
        r#"local a = require("\x40neoc/hex")"#,
        r#"local a = require("\u{40}neoc\u{2f}hex")"#,
        r#"local a = require("\64neoc/hex")"#,
        "local a = require(\n  -- the hex module\n  \"@neoc/hex\"\n)",
        r#"print(`{require("@neoc/hex")}`)"#,
        r#"print(`x {{1}} {({ k = require("@neoc/hex") }).k} y`)"#,
    ] {
        assert_eq!(names_in(source), ["@neoc/hex"], "{source}");
    }
    // the alias is lower case but the module's own name keeps its case
    assert_eq!(names_in(r#"require("@LUTE/Process")"#), ["@lute/Process"]);
    // a mention that is not a call: comments, strings, fields and methods, definitions, other words
    for source in [
        r#"-- require("@neoc/hex")"#,
        "--[[ require(\"@neoc/hex\") ]]",
        "--[==[ require(\"@neoc/hex\") ]] ]==]",
        r#"local s = 'require("@neoc/hex")'"#,
        r#"local s = "require(\"@neoc/hex\")""#,
        "local s = [[ require(\"@neoc/hex\") ]]",
        r#"local s = `require("@neoc/hex")`"#,
        r#"obj.require("@neoc/hex")"#,
        r#"obj:require("@neoc/hex")"#,
        "local function require(name) return name end",
        r#"local requires = 1; myrequire("@neoc/hex"); require_("@neoc/hex")"#,
        "local r = require; return r",
        r#"local ok = require("@neoc/hex" .. "")"#,
    ] {
        assert!(names_in(source).is_empty(), "{source}: {:?}", names_in(source));
    }
    // code after a comment, a string and a long string on the same lines is still read, and lines are counted
    let source =
        "--[[\nline\n]] local s = [[\nx\n]] local m = require(\"@neoc/hex\")\nlocal c = require(name)\n";
    let found = requires_of([("lib/a.luau", source.as_bytes())]);
    assert_eq!(found.builtins.keys().collect::<Vec<_>>(), ["@neoc/hex"]);
    assert_eq!(found.computed, ["lib/a.luau:6"]);
    // a name over the bound, an unterminated string and deep nesting do not stop the scan
    let long = format!("require(\"{}\")\nrequire(\"@std/json\")", "a".repeat(5000));
    assert_eq!(names_in(&long), ["@std/json"]);
    assert_eq!(names_in("local s = \"@neoc/hex\nrequire(\"@std/json\")"), ["@std/json"]);
    assert_eq!(names_in(&format!("{}require(\"@std/json\"){}", "`{".repeat(100), "}`".repeat(100))).len(), 1);
}

#[test]
fn a_computed_require_is_reported_not_refused_and_the_bytes_do_not_change() {
    let mut s = spec(Target::WindowsX64);
    let plain = seal(spec(Target::WindowsX64)).unwrap();
    s.files.push(file("lib/dyn.luau", "local n = \"@neoc/\" .. name\nreturn require(n)"));
    let sealed = seal(s).unwrap();
    assert_eq!(
        sealed
            .warnings
            .iter()
            .filter(|w| w.starts_with("lib/dyn.luau:2: require of a computed name"))
            .count(),
        1,
        "{:?}",
        sealed.warnings
    );
    assert_eq!(sealed.label.builtins, plain.label.builtins);
}

#[test]
fn a_builtin_is_recorded_as_the_runtime_canonicalises_it() {
    let mut s = spec(Target::LinuxX64);
    s.files.push(file("lib/b.luau", "return require(\"@NeoC/json\")"));
    let sealed = seal(s).unwrap();
    assert!(
        sealed.label.builtins.contains_key("@neoc/json") && !sealed.label.builtins.contains_key("@NeoC/json")
    );
    // a label that spells it another way is not canonical, and is refused
    let (mut label, files) = parts(&sealed);
    let users = label.builtins.remove("@neoc/json").unwrap();
    label.builtins.insert("@NEOC/json".into(), users);
    assert!(malformed(App::from_bytes(&forge(&label, &files))).contains("not a built-in module"));
}

fn inventory(neoc: &[&str], cloud: &[&str]) -> Catalog {
    Catalog::exact(vec![
        Provider::exact("neoc", neoc.iter().copied()),
        Provider::exact("neocloud", cloud.iter().copied()),
    ])
}

#[test]
fn an_exact_inventory_refuses_what_a_runtime_does_not_list_before_the_app_runs() {
    let catalog = inventory(
        &["@neoc/hex", "@lute/process", "@lute/crypto"],
        &["@neoc/hex", "@lute/crypto", "@neocloud/http"],
    );
    let neoc = Host::with_catalog("neoc", Target::LinuxX64, RUNTIME, ABI, catalog.clone());
    let cloud = Host::with_catalog("neocloud", Target::LinuxX64, RUNTIME, ABI, catalog);
    // a module that does not exist anywhere: the prefix check would have let it through
    let typo = label_requiring(Target::LinuxX64, &["@neoc/typo"]);
    assert!(Host::neoc(Target::LinuxX64, RUNTIME, ABI).admit_label(&typo).is_ok(), "prefixes admit it");
    assert_eq!(
        neoc.admit_label(&typo).unwrap_err().to_string(),
        "this app needs @neoc/typo (used by app), which no runtime provides"
    );
    // a module one runtime offers and another does not
    let process = label_requiring(Target::LinuxX64, &["@lute/process"]);
    assert!(neoc.admit_label(&process).is_ok());
    assert_eq!(
        cloud.admit_label(&process).unwrap_err().to_string(),
        "this app needs @lute/process (used by app), which only neoc provides"
    );
    // the platform module is for the platform; the alias in any case is the same module
    let http = label_requiring(Target::LinuxX64, &["@neocloud/http", "@NEOC/hex"]);
    assert!(cloud.admit_label(&http).is_ok());
    assert!(
        neoc.admit_label(&http)
            .unwrap_err()
            .to_string()
            .contains("@neocloud/http (used by app), which only neocloud provides")
    );
    // the archive and the label are checked alike
    let mut s = spec(Target::LinuxX64);
    s.files.push(file("lib/p.luau", "return require(\"@lute/process\")"));
    let app = App::from_bytes(&seal(s).unwrap().bytes).unwrap();
    assert!(neoc.admit(&app).is_ok() && cloud.admit(&app).is_err());
    assert!(
        Provider::exact("x", ["@NEOC/hex"]).provides("@neoc/hex")
            && !Provider::exact("x", ["@neoc/hex"]).provides("@neoc/he")
    );
}

#[test]
fn a_file_and_a_folder_collide_in_any_case_and_a_wide_character_does_not_panic() {
    for (extra, why) in [
        (file("Lib", "x"), "both a file and a folder"),
        (file("LIB/b.luau", "x"), "folders that differ only in case"),
        (file("lib/A.luau", "x"), "differs only in case"),
        (file("lib/a.luau/x", "x"), "both a file and a folder"),
    ] {
        let mut s = spec(Target::LinuxX64);
        s.files.push(extra);
        let result = seal(s);
        if why == "ok" {
            assert!(result.is_ok());
        } else {
            let message = malformed(result);
            assert!(message.contains(why), "{message}");
        }
    }
    let mut s = spec(Target::LinuxX64);
    s.files.push(file("ǅ/a.luau", "x"));
    s.files.push(file("ǆ", "x"));
    s.files.push(file("İ/b.luau", "x"));
    s.files.push(file("i̇", "x"));
    let _ = seal(s);
}

#[test]
fn an_app_at_the_limits_with_long_names_is_written_and_read_back_plain_and_gzipped() {
    // the most entries, each with a path that needs a long-name entry and content that fills its last block but one
    let folder = "d".repeat(180);
    let size = 512 * 31 + 1;
    let mut s = spec(Target::WindowsX64);
    s.files = std::iter::once(file("main.luau", "return 1"))
        .chain((0..crate::MAX_ENTRIES - 2).map(|n| (format!("{folder}/f{n:04}.luau"), vec![b'x'; size])))
        .collect();
    let plain = seal(AppSpec { compression: Compression::None, ..s.clone() }).unwrap();
    assert!(plain.bytes.len() > crate::MAX_FILES, "the tar is over the files' own limit by its overhead");
    assert_eq!(App::from_bytes(&plain.bytes).unwrap().files().len(), crate::MAX_ENTRIES - 1);
    let gz = seal(AppSpec { compression: Compression::Gzip, ..s }).unwrap();
    assert_eq!(App::from_bytes(&gz.bytes).unwrap().digest(), plain.digest);
}

#[test]
fn a_library_must_be_a_shared_neoc_module_for_the_target_not_just_carry_a_string() {
    let owner = "fast_hash@v0.1.0 linux_x64";
    let problem = |library: Vec<u8>| refused(seal(with_native(spec(Target::LinuxX64), library))).remove(0);
    // no `neoc_module_abi` export, or no entry to call
    let none = problem(elf_with(0x3e, &BASE, Some(ABI), &[]));
    assert_eq!(none, format!("{owner}: binary is not a neoc module (it does not export `neoc_module_abi`)"));
    let no_entry = problem(elf_with(0x3e, &BASE, Some(ABI), &["neoc_module_abi"]));
    assert_eq!(no_entry, format!("{owner}: binary exports no `luaopen_` function: is it a module?"));
    // a program, not a library
    let mut program = good_lib();
    program[16..18].copy_from_slice(&2u16.to_le_bytes());
    assert_eq!(problem(program), format!("{owner}: binary is not a shared library"));
    // the ABI string is looked for in data, not in names: only the exported names carry it here
    let in_names = elf_with(0x3e, &BASE, None, &[EXPORTS[0], EXPORTS[1], ABI]);
    assert!(problem(in_names).contains("carries no neoc module ABI"));
    // a dependency's own string of the shape does not hide the module's
    let abi_of_a_dependency = "neoc-module/1 luau/700 mlua/0.11.4";
    let mut lib = elf(0x3e, &BASE, Some(abi_of_a_dependency));
    lib.extend(ABI.as_bytes());
    assert!(problem(lib).contains(abi_of_a_dependency), "the string in the data section is the one read");
    // macOS: a library under the system folders, and nothing else
    seal(with_native(
        spec(Target::MacosArm64),
        macho_with(
            MACOS_ARM64,
            ABI,
            &["/usr/lib/libSystem.B.dylib", "/System/Library/Frameworks/Security.framework/Security"],
            &EXPORTS,
        ),
    ))
    .unwrap();
    for outside in ["@rpath/libfoo.dylib", "/opt/homebrew/lib/libssl.3.dylib", "/usr/local/lib/libz.dylib"] {
        let leaky = macho_with(MACOS_ARM64, ABI, &["/usr/lib/libSystem.B.dylib", outside], &EXPORTS);
        let problems = refused(seal(with_native(spec(Target::MacosArm64), leaky)));
        assert_eq!(problems, [format!("fast_hash@v0.1.0 macos_arm64: not self-contained, links {outside}")]);
    }
    // the macOS library's own name is not a link, and its exports carry the underscore the format adds
    let own = macho_with(MACOS_ARM64, ABI, &[], &EXPORTS);
    assert_eq!(linked_libraries(&own).unwrap(), Vec::<String>::new());
    let missing = macho_with(MACOS_ARM64, ABI, &["/usr/lib/libSystem.B.dylib"], &["luaopen_x"]);
    assert!(
        refused(seal(with_native(spec(Target::MacosArm64), missing)))[0]
            .contains("does not export `neoc_module_abi`")
    );
}

#[test]
fn a_folder_spelt_two_ways_is_refused_when_written_and_when_read() {
    for (first, second) in
        [("LIB/b.luau", "lib/c.luau"), ("Lib/d/x.luau", "lib/d/y.luau"), ("a/B/x.luau", "a/b/y.luau")]
    {
        let mut s = spec(Target::LinuxX64);
        s.files.extend([file(first, "x"), file(second, "x")]);
        let message = malformed(seal(s));
        assert!(message.contains("folders that differ only in case"), "{first} {second}: {message}");
    }
    // one spelling is fine, whatever its case
    let mut s = spec(Target::LinuxX64);
    s.files.extend([file("Docs/a.luau", "x"), file("Docs/b.luau", "x"), file("Docs/sub/c.luau", "x")]);
    assert!(seal(s).is_ok());
    // and a label and archive that name both spellings are refused
    let (label, mut files) = parts(&sealed());
    files.insert("LIB/z.luau".into(), b"x".to_vec());
    let label = relabel(label, &files);
    assert!(malformed(App::from_bytes(&forge(&label, &files))).contains("folders that differ only in case"));
}

#[test]
fn a_long_bracket_loses_one_newline_after_its_opening_as_luau_reads_it() {
    for source in [
        "require[[\n@neoc/hex]]",
        "require[[\r\n@neoc/hex]]",
        "require[==[\r\n@neoc/hex]==]",
        "require(--[[ c ]] [[\n@neoc/hex]])",
    ] {
        assert_eq!(names_in(source), ["@neoc/hex"], "{source:?}");
    }
    // only one: a second newline is part of the name, which is then no module
    assert!(names_in("require[[\n\n@neoc/hex]]").is_empty());
    assert!(names_in("require[[\r\n\r\n@neoc/hex]]").is_empty());
    // a comment's long bracket is skipped the same way, and its end is still found
    assert_eq!(names_in("--[[\r\n require(\"@std/a\") ]] require(\"@std/b\")"), ["@std/b"]);
}

#[test]
fn batteries_is_the_apps_own_alias_not_a_builtin() {
    assert_eq!(names_in("require(\"@batteries/x\") require(\"@Std/json\")"), ["@std/json"]);
    let mut s = spec(Target::LinuxX64);
    s.files.push(file("lib/b.luau", "return require(\"@batteries/mine\")"));
    let sealed = seal(s).unwrap();
    assert!(sealed.label.builtins.keys().all(|name| !name.starts_with("@batteries")));
    assert!(!Catalog::standard().providers.iter().any(|p| p.provides("@batteries/x")));
    let (mut label, files) = parts(&sealed);
    label.builtins.insert("@batteries/x".into(), vec!["app".into()]);
    assert!(malformed(App::from_bytes(&forge(&label, &files))).contains("not a built-in module"));
}

#[test]
fn the_scan_holds_a_few_tokens_whatever_the_size_of_the_file_and_settles_at_its_end() {
    // a large file of ordinary code with a require at each end: both found, in order
    let filler = "local x = { a = 1, b = 'two', c = [[three]] } -- note\n".repeat(100_000);
    let source = format!("local a = require(\"@neoc/hex\")\n{filler}local b = require(\"@std/json\")");
    assert!(source.len() > 5_000_000);
    let found = calls(source.as_bytes());
    assert_eq!(found.len(), 2);
    assert!(matches!(&found[0], requires::Call::Literal(n, 1) if n == "@neoc/hex"));
    assert!(matches!(&found[1], requires::Call::Literal(n, 100_002) if n == "@std/json"));
    // a string over the bound is not kept whole, and does not stop the scan
    let huge = format!("require(\"{}\") require(\"@std/a\")", "z".repeat(2_000_000));
    assert_eq!(names_in(&huge), ["@std/a"]);
    // a call cut off by the end of the file, and one that is an argument of another
    assert!(matches!(calls(b"require(").as_slice(), [requires::Call::Computed(1)]));
    assert!(matches!(calls(b"require(\"x\"").as_slice(), [requires::Call::Computed(1)]));
    assert!(calls(b"require").is_empty());
    assert_eq!(names_in("require(require(\"@std/a\"))"), ["@std/a"]);
    assert_eq!(names_in("require require(\"@std/b\")"), ["@std/b"]);
}

#[test]
fn linkage_is_what_the_loader_reads_not_what_the_section_table_says() {
    let loader_links = elf_split(0x3e, &["libc.so.6", "libssl.so.3"], &["libc.so.6"], Some(ABI), &EXPORTS);
    let problems = refused(seal(with_native(spec(Target::LinuxX64), loader_links)));
    assert_eq!(problems, ["fast_hash@v0.1.0 linux_x64: not self-contained, links libssl.so.3"]);
    // a section table that lists a library the loader is never asked for does not count against it
    let table_only = elf_split(0x3e, &["libc.so.6"], &["libc.so.6", "libssl.so.3"], Some(ABI), &EXPORTS);
    seal(with_native(spec(Target::LinuxX64), table_only)).unwrap();
    // nor is the section table needed to read the linkage
    let mut stripped = elf_split(0x3e, &["libc.so.6"], &[], Some(ABI), &EXPORTS);
    stripped[40..48].fill(0);
    stripped[60..62].fill(0);
    assert_eq!(linked_libraries(&stripped).unwrap(), ["libc.so.6"]);
    // a dynamic segment with no string table, or one outside every loadable segment, is unreadable
    let mut no_table = good_lib();
    let mut cut_load = good_lib();
    cut_load[64 + 32..64 + 40].copy_from_slice(&16u64.to_le_bytes()); // the loadable segment now holds 16 bytes
    assert!(
        linked_libraries(&cut_load).unwrap_err().contains("string table is not inside a loadable segment")
    );
    no_table[64 + 56 + 32..64 + 56 + 40].copy_from_slice(&0u64.to_le_bytes()); // an empty dynamic segment
    assert!(linked_libraries(&no_table).unwrap_err().contains("names no string table"));
}

#[test]
fn the_cache_folder_is_vetted_before_an_app_already_in_it_is_accepted() {
    let app = App::from_bytes(&sealed().bytes).unwrap();
    let root = tempfile::tempdir().unwrap();
    let cache = root.path().join("cache");
    let dir = cache.join(app.digest());
    assert!(app.unpack(&dir).unwrap());
    assert!(!app.unpack(&dir).unwrap());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&cache, std::fs::Permissions::from_mode(0o777)).unwrap();
        // the app is there and intact, and still refused: the folder it sits in can be changed by others
        let error = app.unpack(&dir).unwrap_err();
        assert!(error.to_string().contains("writable by others"), "{error}");
    }
    // a cache path that is a file is refused whether or not the folder would have existed
    let file = root.path().join("file");
    std::fs::write(&file, "x").unwrap();
    assert!(app.unpack(&file.join(app.digest())).is_err());
}

/// A file of `computed` requires of a computed name and one of a built-in, after them.
fn many_computed(computed: usize) -> String {
    let calls: Vec<String> = (0..computed).map(|n| format!("require(names[{n}])")).collect();
    format!(
        "local names = {{}}
{}
local h = require(\"@neoc/hex\")
",
        calls.join(
            "
"
        )
    )
}

#[test]
fn computed_requires_are_counted_and_named_only_up_to_the_cap_and_the_inventory_stays_exact() {
    let source = many_computed(MAX_REPORTED_COMPUTED * 5);
    let found = requires_of([("main.luau", source.as_bytes()), ("lib/b.luau", source.as_bytes())]);
    assert_eq!(found.computed_total, MAX_REPORTED_COMPUTED * 10);
    assert_eq!(found.computed.len(), MAX_REPORTED_COMPUTED);
    assert_eq!(found.computed[0], "main.luau:2");
    assert_eq!(found.builtins, BTreeMap::from([("@neoc/hex".to_owned(), vec!["app".to_owned()])]));
    // under the cap, every one is named and the total is its length
    let few = requires_of([("main.luau", many_computed(3).as_bytes())]);
    assert_eq!((few.computed.len(), few.computed_total), (3, 3));
    // the build warns for the named ones, then says how many more there are
    let mut s = spec(Target::WindowsX64);
    s.files.push(file("lib/dyn.luau", &many_computed(MAX_REPORTED_COMPUTED + 5)));
    let sealed = seal(s).unwrap();
    let computed: Vec<_> =
        sealed.warnings.iter().filter(|w| w.contains("require of a computed name")).collect();
    assert_eq!(computed.len(), MAX_REPORTED_COMPUTED);
    assert_eq!(sealed.warnings.last().unwrap(), "and 5 more requires of a computed name");
    assert!(sealed.label.builtins.contains_key("@neoc/hex"));
}

#[test]
fn reading_an_archive_asks_for_no_computed_diagnostics_and_calls_stream_to_the_consumer() {
    let source = many_computed(1000);
    let files = [("main.luau", source.as_bytes())];
    // the scan hands each computed call to the consumer, which can drop it: nothing is built for it unless it builds it
    let mut asked = 0usize;
    let builtins = scan_files(files, |_, _| asked += 1);
    assert_eq!(asked, 1000);
    assert_eq!(builtins, builtins_of(files));
    assert_eq!(builtins, requires_of(files).builtins);
    // calls reach the sink one at a time, with no list in between
    let mut seen = 0usize;
    let mut longest_run = 0usize;
    scan(source.as_bytes(), |call| {
        seen += 1;
        longest_run = longest_run.max(usize::from(matches!(call, requires::Call::Literal(..))));
    });
    assert_eq!((seen, longest_run), (1001, 1));
    // and an archive with that many computed requires is read and admitted
    let mut s = spec(Target::WindowsX64);
    s.files.push(file("lib/dyn.luau", &source));
    assert!(App::from_bytes(&seal(s).unwrap().bytes).is_ok());
}
