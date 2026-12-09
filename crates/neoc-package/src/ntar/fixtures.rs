//! Small native libraries built byte by byte for the tests: complete enough for an object reader (sections, dynamic
//! symbols, load commands), carrying nothing that runs.

/// What a test library exports unless it says otherwise: the module's ABI function and its entry.
pub const EXPORTS: [&str; 2] = ["neoc_module_abi", "luaopen_fast_hash"];

fn put16(out: &mut Vec<u8>, value: u16) {
    out.extend(value.to_le_bytes());
}
fn put32(out: &mut Vec<u8>, value: u32) {
    out.extend(value.to_le_bytes());
}
fn put64(out: &mut Vec<u8>, value: u64) {
    out.extend(value.to_le_bytes());
}

/// An ELF64 little-endian shared object for `machine` that needs `needed`, exports `exports` and carries `abi` in its
/// read-only data.
pub fn elf_with(machine: u16, needed: &[&str], abi: Option<&str>, exports: &[&str]) -> Vec<u8> {
    elf_split(machine, needed, needed, abi, exports)
}

/// Like [`elf_with`], with the libraries the loader is asked for (the `PT_DYNAMIC` segment) and the ones the section
/// table's `.dynamic` lists given apart: only the first are what links.
#[allow(clippy::too_many_lines)] // one layout, written out in order
pub fn elf_split(
    machine: u16,
    loader_needed: &[&str],
    section_needed: &[&str],
    abi: Option<&str>,
    exports: &[&str],
) -> Vec<u8> {
    let mut dynstr = vec![0u8];
    let mut add = |name: &str| {
        let at = u32::try_from(dynstr.len()).unwrap();
        dynstr.extend(name.as_bytes());
        dynstr.push(0);
        at
    };
    let loader_at: Vec<u32> = loader_needed.iter().map(|name| add(name)).collect();
    let section_at: Vec<u32> = section_needed.iter().map(|name| add(name)).collect();
    let export_at: Vec<u32> = exports.iter().map(|name| add(name)).collect();

    let mut dynsym = vec![0u8; 24];
    for at in export_at {
        put32(&mut dynsym, at);
        dynsym.extend([0x12, 0]); // global function
        put16(&mut dynsym, 4); // defined in .rodata, which is enough
        put64(&mut dynsym, 0x1000);
        put64(&mut dynsym, 8);
    }
    let mut rodata = abi.unwrap_or("not an abi").as_bytes().to_vec();
    rodata.push(0);
    let names = b"\0.dynsym\0.dynstr\0.dynamic\0.rodata\0.shstrtab\0";
    let name_of = |wanted: &str| {
        u32::try_from(names.windows(wanted.len()).position(|w| w == wanted.as_bytes()).unwrap()).unwrap()
    };

    // the ELF header and two program headers come first: the whole file as one loadable segment, and the dynamic one
    let mut out = vec![0u8; 64 + 2 * 56];
    let place = |out: &mut Vec<u8>, bytes: &[u8]| {
        let at = out.len() as u64;
        out.extend(bytes);
        (at, bytes.len() as u64)
    };
    let dynsym_at = place(&mut out, &dynsym);
    let dynstr_at = place(&mut out, &dynstr);
    let dynamic_of = |needed_at: &[u32]| {
        let mut dynamic = Vec::new();
        for at in needed_at {
            put64(&mut dynamic, 1); // DT_NEEDED
            put64(&mut dynamic, u64::from(*at));
        }
        put64(&mut dynamic, 5); // DT_STRTAB: an address, which is the offset here
        put64(&mut dynamic, dynstr_at.0);
        put64(&mut dynamic, 10); // DT_STRSZ
        put64(&mut dynamic, dynstr_at.1);
        dynamic.extend([0u8; 16]);
        dynamic
    };
    let dynamic_at = place(&mut out, &dynamic_of(&loader_at));
    let section_dynamic_at = place(&mut out, &dynamic_of(&section_at));
    let rodata_at = place(&mut out, &rodata);
    let names_at = place(&mut out, names);
    let section_headers = out.len() as u64;
    let header = |out: &mut Vec<u8>,
                  name: &str,
                  kind: u32,
                  flags: u64,
                  at: (u64, u64),
                  link: u32,
                  info: u32,
                  entsize: u64| {
        put32(out, if name.is_empty() { 0 } else { name_of(name) });
        put32(out, kind);
        put64(out, flags);
        put64(out, 0);
        put64(out, at.0);
        put64(out, at.1);
        put32(out, link);
        put32(out, info);
        put64(out, 1);
        put64(out, entsize);
    };
    header(&mut out, "", 0, 0, (0, 0), 0, 0, 0);
    header(&mut out, ".dynsym", 11, 2, dynsym_at, 2, 1, 24);
    header(&mut out, ".dynstr", 3, 2, dynstr_at, 0, 0, 0);
    header(&mut out, ".dynamic", 6, 3, section_dynamic_at, 2, 0, 16);
    header(&mut out, ".rodata", 1, 2, rodata_at, 0, 0, 0);
    header(&mut out, ".shstrtab", 3, 0, names_at, 0, 0, 0);

    let total = out.len() as u64;
    for (n, (kind, at, size)) in
        [(1u32, 0u64, total), (2, dynamic_at.0, dynamic_at.1)].into_iter().enumerate()
    {
        let base = 64 + n * 56;
        out[base..base + 4].copy_from_slice(&kind.to_le_bytes());
        out[base + 8..base + 16].copy_from_slice(&at.to_le_bytes());
        out[base + 16..base + 24].copy_from_slice(&at.to_le_bytes()); // the address is the offset
        out[base + 32..base + 40].copy_from_slice(&size.to_le_bytes());
        out[base + 40..base + 48].copy_from_slice(&size.to_le_bytes());
    }
    out[32..40].copy_from_slice(&64u64.to_le_bytes());
    out[56..58].copy_from_slice(&2u16.to_le_bytes());
    out[..4].copy_from_slice(b"\x7fELF");
    out[4] = 2; // 64-bit
    out[5] = 1; // little-endian
    out[6] = 1;
    out[16..18].copy_from_slice(&3u16.to_le_bytes()); // a shared object
    out[18..20].copy_from_slice(&machine.to_le_bytes());
    out[20..24].copy_from_slice(&1u32.to_le_bytes());
    out[40..48].copy_from_slice(&section_headers.to_le_bytes());
    out[52..54].copy_from_slice(&64u16.to_le_bytes());
    out[54..56].copy_from_slice(&56u16.to_le_bytes());
    out[58..60].copy_from_slice(&64u16.to_le_bytes());
    out[60..62].copy_from_slice(&6u16.to_le_bytes());
    out[62..64].copy_from_slice(&5u16.to_le_bytes());
    out
}

/// A good Linux library for `machine` linking `needed`, carrying `abi`.
pub fn elf(machine: u16, needed: &[&str], abi: Option<&str>) -> Vec<u8> {
    elf_with(machine, needed, abi, &EXPORTS)
}

/// A 64-bit Mach-O dynamic library for `cpu` that links `dylibs`, exports `exports` (their C names, which it writes
/// with the underscore) and carries `abi` in `__TEXT,__cstring`.
pub fn macho_with(cpu: u32, abi: &str, dylibs: &[&str], exports: &[&str]) -> Vec<u8> {
    let mut commands = Vec::new();
    let commands_size = 152
        + 24
        + dylib_command_size("/usr/lib/libx.dylib")
        + dylibs.iter().map(|d| dylib_command_size(d)).sum::<usize>();
    let data_at = 32 + commands_size;
    let mut cstring = abi.as_bytes().to_vec();
    cstring.push(0);
    let symbols_at = data_at + cstring.len();
    let mut strings = vec![0u8];
    let mut nlist = Vec::new();
    for name in exports {
        put32(&mut nlist, u32::try_from(strings.len()).unwrap());
        nlist.extend([0x0f, 1]); // external, in section 1
        put16(&mut nlist, 0);
        put64(&mut nlist, 0x1000);
        strings.push(b'_');
        strings.extend(name.as_bytes());
        strings.push(0);
    }
    let strings_at = symbols_at + nlist.len();
    let total = strings_at + strings.len();

    // the segment holding one section, `__TEXT,__cstring`
    put32(&mut commands, 0x19);
    put32(&mut commands, 152);
    commands.extend(b"__TEXT\0\0\0\0\0\0\0\0\0\0");
    put64(&mut commands, 0);
    put64(&mut commands, total as u64);
    put64(&mut commands, 0);
    put64(&mut commands, total as u64);
    put32(&mut commands, 5);
    put32(&mut commands, 5);
    put32(&mut commands, 1);
    put32(&mut commands, 0);
    commands.extend(b"__cstring\0\0\0\0\0\0\0");
    commands.extend(b"__TEXT\0\0\0\0\0\0\0\0\0\0");
    put64(&mut commands, data_at as u64);
    put64(&mut commands, cstring.len() as u64);
    put32(&mut commands, u32::try_from(data_at).unwrap());
    for _ in 0..2 {
        put32(&mut commands, 0);
    }
    put32(&mut commands, 0);
    put32(&mut commands, 2); // S_CSTRING_LITERALS
    for _ in 0..3 {
        put32(&mut commands, 0);
    }
    // the symbol table
    put32(&mut commands, 2);
    put32(&mut commands, 24);
    put32(&mut commands, u32::try_from(symbols_at).unwrap());
    put32(&mut commands, u32::try_from(exports.len()).unwrap());
    put32(&mut commands, u32::try_from(strings_at).unwrap());
    put32(&mut commands, u32::try_from(strings.len()).unwrap());
    // the library's own name (not a link), then what it links
    dylib_command(&mut commands, 0x0d, "/usr/lib/libx.dylib");
    for dylib in dylibs {
        dylib_command(&mut commands, 0x0c, dylib);
    }

    let mut out = Vec::new();
    put32(&mut out, 0xfeed_facf);
    put32(&mut out, cpu);
    put32(&mut out, 0);
    put32(&mut out, 6); // MH_DYLIB
    put32(&mut out, u32::try_from(3 + dylibs.len()).unwrap());
    put32(&mut out, u32::try_from(commands_size).unwrap());
    put32(&mut out, 0);
    put32(&mut out, 0);
    out.extend(commands);
    out.extend(cstring);
    out.extend(nlist);
    out.extend(strings);
    out
}

fn dylib_command_size(name: &str) -> usize {
    (24 + name.len() + 1).div_ceil(8) * 8
}

fn dylib_command(out: &mut Vec<u8>, cmd: u32, name: &str) {
    let size = dylib_command_size(name);
    put32(out, cmd);
    put32(out, u32::try_from(size).unwrap());
    put32(out, 24);
    for _ in 0..3 {
        put32(out, 0);
    }
    out.extend(name.as_bytes());
    out.resize(out.len() + size - 24 - name.len(), 0);
}

/// A good macOS library for `cpu` that links only the system and carries `abi`.
pub fn macho(cpu: u32, abi: &str) -> Vec<u8> {
    macho_with(cpu, abi, &["/usr/lib/libSystem.B.dylib"], &EXPORTS)
}

/// A PE32+ file for `machine` with no sections, carrying `abi` after its headers: a Windows library as far as a reader
/// that only has to tell what it is can see.
pub fn pe(machine: u16, abi: &str) -> Vec<u8> {
    let mut out = vec![0u8; 0x40];
    out[..2].copy_from_slice(b"MZ");
    out[0x3c..0x40].copy_from_slice(&0x40u32.to_le_bytes());
    out.extend(b"PE\0\0");
    put16(&mut out, machine);
    put16(&mut out, 0);
    for _ in 0..3 {
        put32(&mut out, 0);
    }
    put16(&mut out, 240);
    put16(&mut out, 0x2022);
    let mut optional = vec![0u8; 240];
    optional[..2].copy_from_slice(&0x20bu16.to_le_bytes());
    optional[108..112].copy_from_slice(&16u32.to_le_bytes());
    out.extend(optional);
    out.extend(abi.as_bytes());
    out
}
