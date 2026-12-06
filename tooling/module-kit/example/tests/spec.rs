//! The executable spec: the Gherkin features in `features/`, plus the standard ones neoc-module-spec ships (require,
//! types, performance), run against the built module as a black box by the neoc module kit (`neoc-kit spec`). The
//! example needs no steps of its own: `When I call` and `Then I get the value` are neoc-module-spec's.

fn main() {
    neoc_module_spec::run(env!("CARGO_MANIFEST_DIR"));
}
