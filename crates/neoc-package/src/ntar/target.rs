//! Targets, and the check every native library passes: format, architecture, ABI and linkage, for the target it is
//! shipped for.

use object::{
    Architecture, Endianness, FileKind, Object, ObjectKind, ObjectSection, SectionKind, elf, macho,
    read::{
        elf::{Dyn as _, FileHeader as _, ProgramHeader as _},
        macho::MachHeader as _,
    },
};
use serde::{Deserialize, Serialize};
use std::fmt;

/// A platform an app is built for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    LinuxX64,
    LinuxArm64,
    MacosArm64,
    WindowsX64,
}

/// The binary formats a native library may be in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Elf,
    MachO,
    Pe,
}

impl Format {
    fn name(self) -> &'static str {
        match self {
            Self::Elf => "elf",
            Self::MachO => "macho",
            Self::Pe => "pe",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Arch {
    X64,
    Arm64,
    Other,
}

impl Arch {
    fn name(self) -> &'static str {
        match self {
            Self::X64 => "x64",
            Self::Arm64 => "arm64",
            Self::Other => "an unsupported architecture",
        }
    }
}

/// Libraries every Linux system has: all a native library may link.
const LINUX_BASE: &[&str] =
    &["libc.so.6", "libm.so.6", "libgcc_s.so.1", "libpthread.so.0", "libdl.so.2", "librt.so.1"];

impl Target {
    /// Every target, in name order.
    pub const ALL: [Self; 4] = [Self::LinuxArm64, Self::LinuxX64, Self::MacosArm64, Self::WindowsX64];

    /// The name the manifest, the label and the file name use.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LinuxX64 => "linux_x64",
            Self::LinuxArm64 => "linux_arm64",
            Self::MacosArm64 => "macos_arm64",
            Self::WindowsX64 => "windows_x64",
        }
    }

    /// The target named `name`.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|target| target.as_str() == name)
    }

    /// The target this build runs on, when it is one an app can be built for.
    #[must_use]
    pub const fn current() -> Option<Self> {
        if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
            Some(Self::LinuxX64)
        } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
            Some(Self::LinuxArm64)
        } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
            Some(Self::MacosArm64)
        } else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
            Some(Self::WindowsX64)
        } else {
            None
        }
    }

    /// The extension of this target's native libraries.
    #[must_use]
    pub const fn library_extension(self) -> &'static str {
        match self {
            Self::LinuxX64 | Self::LinuxArm64 => "so",
            Self::MacosArm64 => "dylib",
            Self::WindowsX64 => "dll",
        }
    }

    /// Whether native modules run here: not on Windows (decision 009).
    #[must_use]
    pub const fn supports_native(self) -> bool {
        !matches!(self, Self::WindowsX64)
    }

    /// What a native library for this target must be; `None` where there are none.
    fn expects(self) -> Option<Expects> {
        let (format, arch, base) = match self {
            Self::LinuxX64 => (Format::Elf, Arch::X64, Base::Elf("ld-linux-x86-64.so.2")),
            Self::LinuxArm64 => (Format::Elf, Arch::Arm64, Base::Elf("ld-linux-aarch64.so.1")),
            Self::MacosArm64 => (Format::MachO, Arch::Arm64, Base::MachO),
            Self::WindowsX64 => return None,
        };
        Some(Expects { format, arch, base })
    }
}

/// What a target's native libraries are.
struct Expects {
    format: Format,
    arch: Arch,
    base: Base,
}

/// The libraries a native library may link: the target's system base.
#[derive(Clone, Copy)]
enum Base {
    /// [`LINUX_BASE`] and this dynamic loader.
    Elf(&'static str),
    /// A library under `/usr/lib/` or `/System/Library/`, where macOS keeps its own.
    MachO,
}

impl Base {
    fn allows(self, name: &str) -> bool {
        match self {
            Self::Elf(loader) => name == loader || LINUX_BASE.contains(&name),
            Self::MachO => name.starts_with("/usr/lib/") || name.starts_with("/System/Library/"),
        }
    }
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The length of the ABI string `neoc-module/<n> luau/<n> mlua/<version>` that `bytes` starts with.
fn abi_prefix(bytes: &[u8]) -> Option<usize> {
    let mut at = 0;
    for (label, version) in [(&b"neoc-module/"[..], false), (b" luau/", false), (b" mlua/", true)] {
        bytes.get(at..)?.starts_with(label).then_some(())?;
        at += label.len();
        let rest = bytes.get(at..)?;
        let run = rest.iter().take_while(|b| b.is_ascii_digit() || (version && **b == b'.')).count();
        // a full stop that ends a sentence is not part of the version
        let run = rest[..run].iter().rposition(u8::is_ascii_digit).map_or(0, |last| last + 1);
        if run == 0 || rest[0] == b'.' {
            return None;
        }
        at += run;
    }
    Some(at)
}

/// Every ABI string in `data` (`neoc-module/1 luau/740 mlua/0.12.2`), in order: a dependency's own may be among them.
fn abis_in(data: &[u8]) -> Vec<String> {
    const MARK: &[u8] = b"neoc-module/";
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = data[from..].windows(MARK.len()).position(|window| window == MARK) {
        let start = from + at;
        from = start + MARK.len();
        if let Some(len) = abi_prefix(&data[start..]) {
            found.extend(String::from_utf8(data[start..start + len].to_vec()));
            from = start + len;
        }
    }
    found
}

/// The first native ABI string in `data`.
#[must_use]
pub fn abi_in(data: &[u8]) -> Option<String> {
    abis_in(data).into_iter().next()
}

/// Whether `text` is exactly an ABI string.
#[must_use]
pub(crate) fn is_abi(text: &str) -> bool {
    abi_prefix(text.as_bytes()) == Some(text.len())
}

/// What kind of object file `data` is, by its header alone.
fn format_of(data: &[u8]) -> Option<Format> {
    match FileKind::parse(data).ok()? {
        FileKind::Elf32 | FileKind::Elf64 => Some(Format::Elf),
        FileKind::MachO32 | FileKind::MachO64 | FileKind::MachOFat32 | FileKind::MachOFat64 => {
            Some(Format::MachO)
        }
        FileKind::Pe32 | FileKind::Pe64 => Some(Format::Pe),
        _ => None,
    }
}

/// Whether a file is a native library: it is named like one (`.so`, `.so.N`, `.dylib`, `.dll`) or its object header says
/// so (ELF, Mach-O, PE), whatever it is called: an alias may point at a library with no extension.
#[must_use]
pub fn looks_native(path: &str, data: &[u8]) -> bool {
    let lower = path.to_ascii_lowercase();
    let named = [".so", ".dylib", ".dll"].iter().any(|ext| lower.ends_with(ext))
        || lower.rsplit('/').next().is_some_and(|name| name.contains(".so."));
    named || format_of(data).is_some()
}

fn architecture(file: &object::File<'_>) -> Arch {
    match file.architecture() {
        Architecture::X86_64 => Arch::X64,
        Architecture::Aarch64 => Arch::Arm64,
        _ => Arch::Other,
    }
}

/// The names the object exports, without the `_` Mach-O puts before a C name.
fn exports_of(file: &object::File<'_>) -> Vec<String> {
    let macho = file.format() == object::BinaryFormat::MachO;
    let Ok(exports) = file.exports() else { return Vec::new() };
    exports
        .filter_map(|export| {
            let export = export.ok()?;
            let named = export.name();
            let name = std::str::from_utf8(named.name()?).ok()?;
            Some(if macho { name.strip_prefix('_').unwrap_or(name) } else { name }.to_owned())
        })
        .collect()
}

/// The ABI strings in the object's data sections (where a literal lives), not its code or its names.
fn abis_of(file: &object::File<'_>) -> Vec<String> {
    file.sections()
        .filter(|section| {
            matches!(
                section.kind(),
                SectionKind::ReadOnlyData
                    | SectionKind::ReadOnlyDataWithRel
                    | SectionKind::ReadOnlyString
                    | SectionKind::Data
            )
        })
        .filter_map(|section| section.data().ok())
        .flat_map(abis_in)
        .collect()
}

/// The libraries an ELF64 file asks the loader for (`DT_NEEDED`): read from the `PT_DYNAMIC` program header and the string
/// table its `DT_STRTAB` and `DT_STRSZ` name, which is what the loader reads; the section table is not consulted, as
/// it is not loaded and can say anything.
fn elf_needed(data: &[u8]) -> Result<Vec<String>, String> {
    let bad = |e: object::Error| e.to_string();
    let header = elf::FileHeader64::<Endianness>::parse(data).map_err(bad)?;
    let endian = header.endian().map_err(bad)?;
    let segments = header.program_headers(endian, data).map_err(bad)?;
    let dynamic = segments
        .iter()
        .find_map(|segment| segment.dynamic(endian, data).transpose())
        .transpose()
        .map_err(bad)?
        .ok_or_else(|| "it has no dynamic segment".to_owned())?;
    let value_of = |wanted: elf::DynamicTag| {
        dynamic
            .iter()
            .take_while(|entry| entry.tag(endian) != elf::DT_NULL)
            .find(|entry| entry.tag(endian) == wanted)
            .map(|entry| entry.d_val(endian))
    };
    let (Some(address), Some(size)) = (value_of(elf::DT_STRTAB), value_of(elf::DT_STRSZ)) else {
        return Err("its dynamic segment names no string table".to_owned());
    };
    let table = segments
        .iter()
        .filter(|segment| segment.p_type(endian) == elf::PT_LOAD)
        .find_map(|segment| segment.data_range(endian, data, address, size).ok().flatten())
        .ok_or_else(|| "its string table is not inside a loadable segment".to_owned())?;
    let strings = object::read::StringTable::new(table, 0, table.len() as u64);
    let mut needed = Vec::new();
    for entry in dynamic.iter().take_while(|entry| entry.tag(endian) != elf::DT_NULL) {
        if entry.tag(endian) == elf::DT_NEEDED {
            needed.push(String::from_utf8_lossy(entry.string(endian, strings).map_err(bad)?).into_owned());
        }
    }
    Ok(needed)
}

/// The libraries a 64-bit Mach-O file links (its own install name is not one), from its load commands.
fn macho_linked(data: &[u8]) -> Result<Vec<String>, String> {
    let bad = |e: object::Error| e.to_string();
    let header = macho::MachHeader64::<Endianness>::parse(data, 0).map_err(bad)?;
    let endian = header.endian().map_err(bad)?;
    let mut commands = header.load_commands(endian, data, 0).map_err(bad)?;
    let mut linked = Vec::new();
    while let Some(command) = commands.next().map_err(bad)? {
        if let Some(dylib) = command.dylib().map_err(bad)? {
            let name = command.string(endian, dylib.dylib.name).map_err(bad)?;
            linked.push(String::from_utf8_lossy(name).into_owned());
        }
    }
    Ok(linked)
}

/// The libraries a native library links, read from the file alone (nothing is opened or run): ELF `DT_NEEDED` and Mach-O
/// load commands.
pub(crate) fn linked_libraries(data: &[u8]) -> Result<Vec<String>, String> {
    match FileKind::parse(data).map_err(|e| e.to_string())? {
        FileKind::Elf64 => elf_needed(data),
        FileKind::MachO64 => macho_linked(data),
        _ => Err("only 64-bit ELF and Mach-O libraries are read".to_owned()),
    }
}

/// The refusal of any native library on Windows (decision 009).
pub(crate) fn unsupported(owner: &str) -> String {
    format!("{owner}: native modules are not supported on Windows (decision 009)")
}

/// Why `library`, shipped by `owner` for `target`, may not go in an app of the release whose ABI is `abi`; `None` when
/// it may. The messages name the package and the target (design 009). The file is read, never opened: nothing in it runs.
///
/// What is checked, in order: the target takes native modules at all; the object format and then the architecture are
/// the target's; it is a shared library that exports `neoc_module_abi` and a `luaopen_` function; a data section carries
/// the ABI `abi`; and it links nothing outside the target's system base (ELF `DT_NEEDED`, Mach-O dylibs under
/// `/usr/lib` and `/System/Library`).
#[must_use]
pub fn native_problem(
    owner: &str,
    target: Target,
    runtime: &str,
    abi: &str,
    library: &[u8],
) -> Option<String> {
    let Some(expects) = target.expects() else {
        return Some(unsupported(owner));
    };
    let who = format!("{owner} {target}");
    let needs = expects.format.name();
    let Some(format) = format_of(library) else {
        return Some(format!("{who}: binary is not a native library, {target} needs {needs}"));
    };
    if format != expects.format {
        return Some(format!("{who}: binary is {}, {target} needs {needs}", format.name()));
    }
    let wrong_arch = |arch: Arch| {
        format!("{who}: binary is built for {}, {target} needs {}", arch.name(), expects.arch.name())
    };
    // a fat Mach-O is several architectures: a target takes one
    let file = match object::File::parse(library) {
        Ok(file) => file,
        Err(_) if matches!(FileKind::parse(library), Ok(FileKind::MachOFat32 | FileKind::MachOFat64)) => {
            return Some(wrong_arch(Arch::Other));
        }
        Err(e) => return Some(format!("{who}: binary cannot be read as {needs}: {e}")),
    };
    let arch = architecture(&file);
    if arch != expects.arch {
        return Some(wrong_arch(arch));
    }
    if file.kind() != ObjectKind::Dynamic {
        return Some(format!("{who}: binary is not a shared library"));
    }
    let exports = exports_of(&file);
    if !exports.iter().any(|name| name == neoc_abi::SYMBOL) {
        return Some(format!(
            "{who}: binary is not a neoc module (it does not export `{}`)",
            neoc_abi::SYMBOL
        ));
    }
    if !exports.iter().any(|name| name.starts_with("luaopen_")) {
        return Some(format!("{who}: binary exports no `luaopen_` function: is it a module?"));
    }
    let carried = abis_of(&file);
    match carried.iter().find(|found| *found == abi).or(carried.first()) {
        None => {
            return Some(format!("{who}: binary carries no neoc module ABI (is it built on neoc-module?)"));
        }
        Some(built) if built != abi => {
            return Some(format!("{who}: built for '{built}', NeoC {runtime} is '{abi}'"));
        }
        Some(_) => {}
    }
    let linked = match linked_libraries(library) {
        Ok(linked) => linked,
        Err(e) => return Some(format!("{who}: the library's linkage cannot be read: {e}")),
    };
    let outside: Vec<&str> =
        linked.iter().map(String::as_str).filter(|name| !expects.base.allows(name)).collect();
    (!outside.is_empty()).then(|| format!("{who}: not self-contained, links {}", outside.join(", ")))
}
