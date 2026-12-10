//! `neoc module`: what a native module's build and CI ask of the `neoc` they test with. `abi` prints the ABI string
//! this neoc loads, which is what a module's `neoc-module` must be built for; `check` reads a built library and says
//! whether this neoc would load it, without opening it.

use std::path::Path;

use clap::{Args, Subcommand};

#[derive(Debug, Args)]
pub struct Module {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Print the native module ABI this neoc loads (`neoc-module/<n> luau/<release> mlua/<version>`). A library must
    /// be built against the `neoc-module` of this neoc's release, with `mlua` pinned to the version named here.
    Abi,
    /// Check that a built library is a native module this neoc loads, by reading the file: it exports
    /// `neoc_module_abi` and `luaopen_<name>` and carries this neoc's ABI string. Nothing in the library runs. Prints
    /// the ABI string and exits 0, or says what is wrong and exits 1.
    Check {
        /// The library: `libmy_lib.so`, `my_lib.dylib`, ...
        library: String,
        /// The module's name (what `require` and `--allow` take). By default the file's name without a leading
        /// `lib` and its extension.
        #[arg(long)]
        name: Option<String>,
        /// Check the library's architecture, format and system linkage for this release runner as well.
        #[arg(long)]
        for_release: bool,
    },
}

/// The module name a library file is required as: `libmy_lib.so` and `my_lib.so` are both `my_lib`.
fn module_name(library: &str) -> Option<String> {
    let stem = Path::new(library).file_stem()?.to_str()?;
    let name = stem
        .strip_prefix("lib")
        .filter(|rest| !rest.is_empty())
        .unwrap_or(stem);
    Some(name.to_owned())
}

/// Runs `neoc module ...`: what to print on success.
pub fn run(args: &Module) -> Result<String, String> {
    match &args.command {
        Command::Abi => Ok(neoc_abi::ABI.to_owned()),
        Command::Check {
            library,
            name,
            for_release,
        } => {
            let name = match name {
                Some(name) => name.clone(),
                None => module_name(library).ok_or_else(|| {
                    format!("{library}: cannot tell the module's name; pass --name")
                })?,
            };
            if *for_release {
                use neoc_package::ntar::{Target, native_problem};
                let target = Target::current().ok_or("unsupported native release target")?;
                let bytes = std::fs::read(library).map_err(|e| format!("{library}: {e}"))?;
                if let Some(problem) = native_problem(
                    &name,
                    target,
                    env!("CARGO_PKG_VERSION"),
                    neoc_abi::ABI,
                    &bytes,
                ) {
                    return Err(problem);
                }
            }
            neoc_native::inspect(library, &name)
        }
    }
}

/// What `neoc --version` prints after `neoc`: the version, the commit and the native module ABI.
pub fn long_version() -> String {
    let rev = env!("NEOC_GIT_REV");
    let commit = if rev.is_empty() { "unknown" } else { rev };
    format!(
        "{}\ncommit: {commit}\nmodule ABI: {}",
        env!("CARGO_PKG_VERSION"),
        neoc_abi::ABI
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_library_is_named_for_its_file_without_lib_and_the_extension() {
        assert_eq!(
            module_name("target/release/libtoml.dylib").as_deref(),
            Some("toml")
        );
        assert_eq!(module_name("/opt/mods/toml.so").as_deref(), Some("toml"));
        assert_eq!(module_name("lib.so").as_deref(), Some("lib"));
    }

    #[test]
    fn the_long_version_names_the_abi() {
        assert!(long_version().ends_with(&format!("module ABI: {}", neoc_abi::ABI)));
    }
}
