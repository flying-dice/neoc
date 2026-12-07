//! How the modules written with mlua-ir take part in neoc's runtime: one span per call, and every async function
//! and method made by [`lifecycle::async_function`](crate::lifecycle::async_function), as neoc's own are. An async
//! call's span says how it ended (`outcome`, and the `error` it raised), so a call that failed is a failed span in a
//! trace, whether or not the script caught it.
//!
//! mlua-ir asks the host to make the Lua function of every async function, static and method, a stream's `next` and
//! `items` included ([`Host::async_function`]; mlua-ir makes none any other way), so each is a leaf the scheduler can let go of, waits or yields as neoc's own do, and
//! is made over the engine's own built-ins: a script that set `coroutine = {}` before a module was installed, or
//! before a userdata type's first value reached it, cannot break it.
//!
//! mlua-ir tells the host each call; a function or method says its role with `#[host("Mixed")]` (the
//! [`Role`] names: `Vm`, `Wait`, `Timer`, `Mixed`) and defaults to `Wait`.

use std::any::Any;

use mlua::{Function, Lua, MultiValue};
use mlua_ir::{AsyncFn, Body, Call, Host};
use tracing::Instrument as _;

use crate::lifecycle::Role;
use crate::span::dyn_span;

struct Neoc;

/// Installs the host, once per process (the engine factory does it).
pub fn install() {
    mlua_ir::set_host(Neoc);
}

/// The call's span: named `<module stem>.<function>`, at target `lua::lib::<module stem>`.
fn span(call: &Call) -> tracing::Span {
    let module = call.module.unwrap_or("globals");
    let stem = stem(module);
    dyn_span(&format!("lua::lib::{stem}"), &format!("{stem}.{}", call.name))
}

/// A module's name without its scope or namespace: `fs` for `@neoc/fs`, `http` for `neocloud:http`.
fn stem(module: &str) -> &str {
    module.rsplit_once(['/', ':']).map_or(module, |(_, stem)| stem)
}

// Only these static binding identifiers go into an opt-in bridge profile.
fn bridge_span(call: &Call) -> tracing::Span {
    tracing::trace_span!(target: "neoc_bridge", "bridge.call",
        module = call.module.unwrap_or("globals"), function = call.name)
}

fn role(hint: Option<&str>) -> Role {
    match hint {
        None | Some("Wait") => Role::Wait,
        Some("Vm") => Role::Vm,
        Some("Timer") => Role::Timer,
        Some("Mixed") => Role::Mixed,
        #[allow(clippy::panic)] // a typo in a role is a bug in the module, found by its first test
        Some(other) => panic!("`#[host({other:?})]` is not a role: Vm, Wait, Timer or Mixed"),
    }
}

/// `@neoc/tracing` opens the script's own spans: a span of its own around each of its calls would only stand between
/// the script's span and its parent.
fn spanned(call: &Call) -> bool {
    call.module != Some("@neoc/tracing")
}

/// What a call raised, without the Lua stack under it: the message a person reads (the stack is for a field of its own).
#[must_use]
pub fn error_text(e: &mlua::Error) -> String {
    let text = e.to_string();
    let message = text
        .split_once(
            "
stack traceback:",
        )
        .map_or(text.as_str(), |(message, _)| message);
    message.trim().to_owned()
}

/// `body`, with how it ended recorded on `span` (`outcome` and, when it raised, `error`).
fn recorded(span: tracing::Span, body: Body) -> Body {
    Box::pin(async move {
        let out = body.await;
        match &out {
            Ok(_) => span.record("outcome", "ok"),
            Err(e) => span.record("outcome", "error").record("error", error_text(e).as_str()),
        };
        out
    })
}

impl Host for Neoc {
    fn enter(&self, call: &Call) -> Option<Box<dyn Any>> {
        spanned(call).then(|| {
            let host = span(call).entered();
            let bridge = bridge_span(call);
            if bridge.is_disabled() {
                Box::new(host) as Box<dyn Any>
            } else {
                // Enter host first and leave the bridge first (tuple fields drop in declaration order).
                Box::new((bridge.entered(), host))
            }
        })
    }

    /// The body of an async call, in its span. The call is already a leaf: [`Host::async_function`] made it.
    fn wrap(&self, call: &Call, body: Body) -> Body {
        if spanned(call) {
            let span = span(call);
            Box::pin(recorded(span.clone(), body).instrument(bridge_span(call)).instrument(span))
        } else {
            body
        }
    }

    /// Made as neoc's own async functions are ([`lifecycle::async_function`](crate::lifecycle::async_function)): over
    /// the engine's own built-ins, each call a leaf with the call's role and the engine at hand.
    fn async_function(&self, lua: &Lua, call: &Call, f: AsyncFn) -> mlua::Result<Function> {
        crate::lifecycle::async_function(lua, role(call.hint), move |lua, args: MultiValue| f(lua, args))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    #[test]
    fn a_span_is_named_for_the_module_without_its_scope() {
        assert_eq!(super::stem("@neoc/fs"), "fs");
        assert_eq!(super::stem("neocloud:http"), "http");
        assert_eq!(super::stem("globals"), "globals");
    }

    use tracing::field::{Field, Visit};
    use tracing_core::span::{Attributes, Id, Record};
    use tracing_core::{Event, Metadata, Subscriber};

    /// Every field recorded on a span after it was made, as `name=value`.
    #[derive(Clone, Default)]
    struct Recorded(Arc<Mutex<Vec<String>>>);

    impl Visit for Recorded {
        fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
            self.0.lock().unwrap().push(format!("{}={value:?}", field.name()));
        }
        fn record_str(&mut self, field: &Field, value: &str) {
            self.0.lock().unwrap().push(format!("{}={value}", field.name()));
        }
    }

    impl Subscriber for Recorded {
        fn enabled(&self, meta: &Metadata<'_>) -> bool {
            meta.target() != "excluded"
        }
        fn new_span(&self, _: &Attributes<'_>) -> Id {
            Id::from_u64(1)
        }
        fn record(&self, _: &Id, values: &Record<'_>) {
            values.record(&mut self.clone());
        }
        fn record_follows_from(&self, _: &Id, _: &Id) {}
        fn event(&self, _: &Event<'_>) {}
        fn enter(&self, _: &Id) {}
        fn exit(&self, _: &Id) {}
    }

    fn outcome_of(body: super::Body) -> Vec<String> {
        let recorder = Recorded::default();
        let seen = recorder.0.clone();
        tracing::subscriber::with_default(recorder, || {
            let span = crate::span::dyn_span("lua::lib::test", "test.call");
            let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
            let _ = runtime.block_on(super::recorded(span, body));
        });
        seen.lock().unwrap().clone()
    }

    #[test]
    fn dynamic_spans_respect_the_subscribers_metadata_filter() {
        tracing::subscriber::with_default(Recorded::default(), || {
            assert!(crate::span::dyn_span("excluded", "method").is_disabled());
            assert!(
                crate::span::script_span("excluded", "app", tracing::Level::INFO, "private").is_disabled()
            );
        });
    }

    #[test]
    fn a_call_that_raised_is_a_failed_span_with_its_message_and_no_stack() {
        let seen = outcome_of(Box::pin(async {
            Err(mlua::Error::runtime(
                "connect: the pipe is not there
stack traceback:
	[C]: in ?",
            ))
        }));
        assert_eq!(seen, ["outcome=error", "error=runtime error: connect: the pipe is not there"]);
    }

    #[test]
    fn a_call_that_returned_is_an_ok_span() {
        let seen = outcome_of(Box::pin(async { Ok(Box::new(()) as mlua_ir::Erased) }));
        assert_eq!(seen, ["outcome=ok"]);
    }

    #[test]
    #[should_panic(expected = "is not a role")]
    fn a_role_that_does_not_exist_is_a_bug_found_at_the_first_call() {
        let _ = super::role(Some("Quick"));
    }
}
