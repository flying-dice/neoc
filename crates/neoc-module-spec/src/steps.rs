//! The steps every module's features use. A step that names the module checks the name against kit.toml's, so a
//! feature cannot test another module by mistake.

use std::process::Output;

use cucumber::{given, then, when};

use crate::{Placement, Reach, Spec, config, run_in_project, run_script, run_script_as, run_script_with};

fn the_module(name: &str) {
    let module = &config().module;
    assert_eq!(name, module, "the step names {name}, but this is the spec of {module} (bench/kit.toml)");
}

// ---------------------------------------------------------------- calls and their results

#[when(regex = r"^I call (.+)$")]
fn call(world: &mut Spec, luau: String) {
    world.call = Some(luau);
}

#[then(regex = r"^I get the value (.+)$")]
fn luau_value(world: &mut Spec, expected: String) {
    let expect = format!(
        "local expected = ({})\n\
         if equal(value, expected) then print(\"equal\") else print(\"differs\\t\" .. show(value)) end",
        crate::input(&expected)
    );
    let outcome = world.outcome(&expect);
    assert_eq!(outcome.kind, "equal", "got {}: {}", outcome.kind, outcome.detail);
}

#[then(regex = r"^I get nil and a message$")]
fn nil_and_message(world: &mut Spec) {
    world.message();
}

#[then(regex = r#"^I get nil and a message mentioning "(.+)"$"#)]
fn nil_and_message_mentioning(world: &mut Spec, words: String) {
    let message = world.message();
    assert!(message.contains(&words), "{message:?} does not mention {words:?}");
}

#[then(regex = r#"^the call raises "(.+)"$"#)]
fn raises(world: &mut Spec, words: String) {
    let outcome = world.outcome(r#"print("value\t" .. show(value))"#);
    assert_eq!(outcome.kind, "raised", "expected an error, got {}: {}", outcome.kind, outcome.detail);
    assert!(outcome.detail.contains(&words), "{:?} does not mention {words:?}", outcome.detail);
}

// ---------------------------------------------------------------- require

#[given(regex = r"^(\S+) is installed where its alias leads$")]
fn installed(world: &mut Spec, name: String) {
    the_module(&name);
    world.installed = true;
}

#[given(regex = r"^(\S+) is not where its alias leads$")]
fn not_installed(world: &mut Spec, name: String) {
    the_module(&name);
    world.installed = false;
}

#[given(regex = r"^the script is allowed (\S+)$")]
fn allowed(world: &mut Spec, name: String) {
    the_module(&name);
    world.allowed = true;
}

#[given(regex = r"^the script is not allowed (\S+)$")]
fn not_allowed(world: &mut Spec, name: String) {
    the_module(&name);
    world.allowed = false;
}

#[when(regex = r"^the script requires (\S+)$")]
fn require(world: &mut Spec, name: String) {
    the_module(&name);
    let script = format!(
        "local m = require(\"@{name}\")\nlocal n = 0\nfor _ in pairs(m) do n += 1 end\nprint(type(m), n > 0)\n"
    );
    world.output = Some(run_script_as(&script, world.installed, world.allowed));
}

#[when(regex = r"^the script requires (\S+) by its bare name, with LUA_CPATH naming its folder$")]
fn require_bare(world: &mut Spec, name: String) {
    the_module(&name);
    let script = format!("return require(\"{name}\")\n");
    world.output = Some(run_script_with(&script, world.installed, world.allowed, true));
}

#[given(regex = r"^(\S+) is installed in a folder an alias names$")]
fn installed_at_alias(world: &mut Spec, name: String) {
    the_module(&name);
    world.placement = Placement::Installed;
}

#[given(regex = r"^(\S+) is not in the folder an alias names$")]
fn missing_at_alias(world: &mut Spec, name: String) {
    the_module(&name);
    world.placement = Placement::Missing;
}

#[given(regex = r"^a copy of (\S+) built for another neoc is in the folder an alias names$")]
fn other_neoc_at_alias(world: &mut Spec, name: String) {
    the_module(&name);
    world.placement = Placement::OtherNeoc;
}

#[when(regex = r"^the script requires (\S+) through the alias$")]
fn require_through_alias(world: &mut Spec, name: String) {
    the_module(&name);
    world.output = Some(run_in_project(Reach::Alias, world.placement, world.allowed));
}

#[when(regex = r"^the script requires (\S+) by a relative path$")]
fn require_by_path(world: &mut Spec, name: String) {
    the_module(&name);
    world.output = Some(run_in_project(Reach::Relative, world.placement, world.allowed));
}

fn required(world: &Spec) -> (&Output, String) {
    let output = world.output.as_ref().expect("the script ran");
    (output, String::from_utf8_lossy(&output.stderr).into_owned())
}

#[then(regex = r"^it gets the module$")]
fn gets_module(world: &mut Spec) {
    let (output, stderr) = required(world);
    assert!(output.status.success(), "{stderr}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        "table\ttrue",
        "require returns a table of members"
    );
}

#[then(regex = r"^neoc refuses with a permission error naming (\S+)$")]
fn refused(world: &mut Spec, name: String) {
    the_module(&name);
    let (output, stderr) = required(world);
    assert!(!output.status.success(), "the script ran: {}", String::from_utf8_lossy(&output.stdout));
    assert!(stderr.contains("permission denied") && stderr.contains(&name), "{stderr}");
}

#[then(regex = r"^neoc reports the module is not found and says how to require it through an alias$")]
fn not_found(world: &mut Spec) {
    let (output, stderr) = required(world);
    assert!(!output.status.success(), "the script ran: {}", String::from_utf8_lossy(&output.stdout));
    let module = &config().module;
    // the help is wrapped to the terminal's width: compare its words
    let words = stderr.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        words.contains(&format!("module '{module}' not found"))
            && words.contains("it is not found by its bare name")
            && words.contains(&format!("require(\"@{module}\")")),
        "{stderr}"
    );
}

#[then(regex = r"^neoc reports no library of that name where the alias leads$")]
fn not_found_at_alias(world: &mut Spec) {
    let (output, stderr) = required(world);
    assert!(!output.status.success(), "the script ran: {}", String::from_utf8_lossy(&output.stdout));
    // Luau's own diagnostics: an alias that names the library itself and leads nowhere (`@<module>`), or a child of a
    // folder alias that is not there (`@libs/lib<module>`); both name the library's file stem
    let stem = format!("lib{}", config().module);
    let child = format!("could not resolve child component \"{stem}\"");
    let alias = format!("/{stem}\"");
    assert!(
        stderr.contains(&child) || (stderr.contains("could not jump to alias") && stderr.contains(&alias)),
        "no library {stem} reported missing in {stderr}"
    );
    // Luau appends " (ambiguous)" to the same text when two files answer: that is not a missing library
    assert!(!stderr.contains("(ambiguous)"), "the library is ambiguous, not missing: {stderr}");
}

#[then(regex = r"^neoc refuses the library as built for another neoc$")]
fn refused_as_other_neoc(world: &mut Spec) {
    let (output, stderr) = required(world);
    assert!(!output.status.success(), "the script ran: {}", String::from_utf8_lossy(&output.stdout));
    assert!(stderr.contains("was built for") && stderr.contains("Rebuild it against"), "{stderr}");
}

// ---------------------------------------------------------------- declarations

/// The members of `export type <module> = { ... }`, each with whether its type is a function type.
fn declared_members(text: &str, module: &str) -> Vec<(String, bool)> {
    let start = text.find(&format!("export type {module} = {{")).expect("the declarations type the module");
    let body = &text[start..];
    let body = &body[body.find('{').expect("a table type") + 1..body.rfind('}').expect("its end")];
    body.lines()
        .map(|line| line.split("--").next().unwrap_or_default().trim())
        .filter(|line| !line.is_empty())
        .map(|line| {
            let (name, kind) = line.split_once(':').unwrap_or_else(|| panic!("not a member: {line}"));
            (name.trim().to_owned(), kind.trim().starts_with('(') && kind.contains("->"))
        })
        .collect()
}

#[given(regex = r"^the declarations in types/(\S+)\.d\.luau$")]
fn declarations(world: &mut Spec, name: String) {
    the_module(&name);
    // Shipped as written: the release archive carries this file unchanged. Beside kit.toml's project, which the
    // release workflow and the kit both read it from.
    let path = config().project.join(format!("types/{name}.d.luau"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    world.declared = declared_members(&text, &name);
    assert!(!world.declared.is_empty(), "{} declares nothing", path.display());
}

#[when(regex = r#"^I list what require\("(\S+)"\) exports$"#)]
fn exports(world: &mut Spec, name: String) {
    the_module(&name);
    let script = format!(
        "local m = require(\"@{name}\")\nfor name, value in pairs(m) do print(name .. \"\\t\" .. type(value)) end\n"
    );
    let output = run_script(&script);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    world.exported = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .map(|(name, kind)| (name.to_owned(), kind.to_owned()))
        .collect();
}

#[then(regex = r"^every export is declared, a function as a function$")]
fn exports_declared(world: &mut Spec) {
    let missing: Vec<String> = world
        .exported
        .iter()
        .filter_map(|(name, kind)| match world.declared.iter().find(|(d, _)| d == name) {
            None => Some(format!("{name} ({kind}) is not declared")),
            Some((_, is_fn)) if *is_fn != (kind == "function") => Some(format!(
                "{name} is a {kind} but declared as {}",
                if *is_fn { "a function" } else { "a value" }
            )),
            Some(_) => None,
        })
        .collect();
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}

#[then(regex = r"^every declaration is exported$")]
fn declarations_exported(world: &mut Spec) {
    let stale: Vec<&String> = world
        .declared
        .iter()
        .map(|(name, _)| name)
        .filter(|name| !world.exported.iter().any(|(e, _)| e == *name))
        .collect();
    assert!(stale.is_empty(), "declared but not exported: {stale:?}");
}

// ---------------------------------------------------------------- performance (@kit)

#[when(regex = r"^the neoc module kit benches (\S+) against (\S+)$")]
fn benches(world: &mut Spec, operation: String, reference: String) {
    assert!(
        config().references.iter().any(|r| r.name == reference),
        "{reference} is not a [[reference]] of {}",
        config().path.display()
    );
    crate::bench_report();
    world.benched = Some((operation, reference));
}

#[then(regex = r"^(\S+) takes at most ([\d.]+) times (\S+)'s time$")]
fn at_most(world: &mut Spec, name: String, limit: f64, reference: String) {
    the_module(&name);
    let (operation, benched) = world.benched.as_ref().expect("a bench step names the operation");
    assert_eq!(&reference, benched, "the steps name two references");
    let ratio = crate::bench_report()["operations"][operation][&reference]["ratio"]
        .as_f64()
        .unwrap_or_else(|| panic!("no ratio for {operation} against {reference} in the bench report"));
    assert!(ratio <= limit, "{operation}: {ratio:.3}× {reference}'s time, over {limit}×");
}

#[cfg(test)]
mod tests {
    #[test]
    fn declared_members_are_read_from_the_modules_type() {
        let text = "--- The module.\nexport type m = {\n\t--- A value.\n\tnull: unknown,\n\tdecode: (text: string) -> (unknown?, m_Error?),\n}\n";
        let members = super::declared_members(text, "m");
        assert_eq!(members, [("null".to_owned(), false), ("decode".to_owned(), true)]);
    }
}
