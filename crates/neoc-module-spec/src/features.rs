//! The standard features, rendered for the module, and the parser that reads them with the module's own.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use cucumber::feature::Ext as _;
use cucumber::gherkin::{self, GherkinEnv};
use cucumber::parser::{self, Parser};

use crate::config;

/// Shipped with this crate: `{module}` stands for the module's name.
const STANDARD: &[(&str, &str)] = &[
    ("require.feature", include_str!("../features/require.feature")),
    ("types.feature", include_str!("../features/types.feature")),
];

/// The performance feature's file name; rendered from kit.toml and the bench report.
const PERFORMANCE: &str = "performance.feature";

/// Writes the standard features for the module into a scratch folder and returns it. Refuses a module feature of the
/// same name: the standard one is the one that runs, and a copy would drift. `performance.feature` is rendered only
/// with a bench report (its scenarios are `@kit`), one outline per reference over the operations it gates.
pub fn render(own: &Path, report: Option<&serde_json::Value>) -> PathBuf {
    let config = config();
    let copies: Vec<&str> = STANDARD
        .iter()
        .map(|(name, _)| *name)
        .chain([PERFORMANCE])
        .filter(|name| own.join(name).is_file())
        .collect();
    assert!(
        copies.is_empty(),
        "features/{} {} what neoc-module-spec runs for every module: delete {}",
        copies.join(", features/"),
        if copies.len() == 1 {
            "is a standard feature, which is"
        } else {
            "are standard features, which are"
        },
        if copies.len() == 1 { "it" } else { "them" },
    );
    let dir = crate::scratch("standard-features");
    for (name, template) in STANDARD {
        write(&dir.join(name), &template.replace("{module}", &config.module));
    }
    if let Some(report) = report {
        write(&dir.join(PERFORMANCE), &performance(config, report));
    }
    dir
}

fn write(path: &Path, text: &str) {
    std::fs::write(path, text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
}

/// "50%" for a ratio of 1.5.
fn percent(ratio: f64) -> String {
    format!("{}%", ((ratio - 1.0) * 100.0).round())
}

fn performance(config: &crate::Config, report: &serde_json::Value) -> String {
    let module = &config.module;
    let names: Vec<&str> = config.references.iter().map(|r| r.name.as_str()).collect();
    let warned = config
        .warn_ratio
        .map(|w| format!(",\n  and to hear about it when it is more than {} slower", percent(w)));
    let mut text = format!(
        "@kit\nFeature: {module} as fast as {references}\n  \
         As a module developer moving code from OpenResty to neoc\n  \
         I want {module} to be about as fast as {references}, never more than {gate} slower{warned}\n  \
         So that the move costs me no real speed\n",
        references = names.join(" and "),
        gate = percent(config.max_ratio),
        warned = warned.unwrap_or_default(),
    );
    let operations: Vec<&String> =
        report["operations"].as_object().map(|ops| ops.keys().collect()).unwrap_or_default();
    for reference in &config.references {
        let gated: Vec<&&String> = operations.iter().filter(|op| reference.gates(op)).collect();
        if gated.is_empty() {
            continue;
        }
        let (name, max) = (&reference.name, config.max_ratio);
        let _ = write!(
            text,
            "\n  Scenario Outline: <operation> is within {max} times {name}'s time\n    \
             When the neoc module kit benches <operation> against {name}\n    \
             Then {module} takes at most {max} times {name}'s time\n\n    \
             Examples:\n      | operation |\n"
        );
        for operation in gated {
            let _ = writeln!(text, "      | {operation} |");
        }
    }
    text
}

/// Reads the `*.feature` files of each folder (a folder that does not exist has none), in order, with their
/// examples expanded.
pub struct Folders;

impl Parser<Vec<PathBuf>> for Folders {
    type Cli = cucumber::cli::Empty;
    type Output = futures::stream::Iter<std::vec::IntoIter<parser::Result<gherkin::Feature>>>;

    fn parse(self, folders: Vec<PathBuf>, _: Self::Cli) -> Self::Output {
        let mut features = Vec::new();
        for folder in folders {
            let mut files = Vec::new();
            collect(&folder, &mut files);
            files.sort();
            for file in files {
                features.push(
                    gherkin::Feature::parse_path(&file, GherkinEnv::default())
                        .map_err(parser::Error::from)
                        .and_then(|f| f.expand_examples().map_err(parser::Error::from)),
                );
            }
        }
        futures::stream::iter(features)
    }
}

fn collect(folder: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, files);
        } else if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("feature")) {
            files.push(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Config;

    #[test]
    fn performance_has_an_outline_per_reference_over_the_operations_it_gates() {
        let config = Config::parse(
            "bench/kit.toml".into(),
            "[module]\nname = \"m\"\n[bench]\nmax_ratio = 1.5\nwarn_ratio = 1.1\n\
             [[reference]]\nname = \"openresty-cjson\"\n[[reference]]\nname = \"lua-x\"\ngate = [\"decode\"]\n\
             [[reference]]\nname = \"ungated\"\ngate = []\n",
        );
        let report = serde_json::json!({ "operations": { "decode": {}, "encode": {} } });
        let text = performance(&config, &report);
        assert!(
            text.starts_with("@kit\nFeature: m as fast as openresty-cjson and lua-x and ungated\n"),
            "{text}"
        );
        assert!(
            text.contains(
                "never more than 50% slower,\n  and to hear about it when it is more than 10% slower"
            )
        );
        assert!(text.contains("Scenario Outline: <operation> is within 1.5 times openresty-cjson's time"));
        assert!(text.contains(
            "      | decode |\n      | encode |\n\n  Scenario Outline: <operation> is within 1.5 times lua-x"
        ));
        assert!(text.ends_with("Then m takes at most 1.5 times lua-x's time\n\n    Examples:\n      | operation |\n      | decode |\n"));
        assert!(!text.contains("ungated's time"));
        let parsed = gherkin::Feature::parse(&text, GherkinEnv::default()).expect("the feature parses");
        assert_eq!(parsed.scenarios.len(), 2);
    }

    #[test]
    fn the_folders_are_read_in_order_and_a_missing_one_has_none() {
        let dir = std::env::temp_dir().join(format!("neoc-module-spec-folders-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("a/nested")).unwrap();
        std::fs::write(dir.join("a/z.feature"), "Feature: Z\n  Scenario: z\n    Given z\n").unwrap();
        std::fs::write(dir.join("a/nested/b.feature"), "Feature: B\n  Scenario: b\n    Given b\n").unwrap();
        std::fs::write(dir.join("a/notes.txt"), "not a feature").unwrap();
        let read = Folders.parse(vec![dir.join("a"), dir.join("missing")], cucumber::cli::Empty);
        let names: Vec<String> = futures::executor::block_on_stream(read).map(|f| f.unwrap().name).collect();
        assert_eq!(names, ["B", "Z"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
