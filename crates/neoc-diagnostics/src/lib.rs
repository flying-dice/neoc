//! An operator-selected OTLP endpoint receives only explicitly instrumented runtime phases.
use anyhow::Context as _;
use opentelemetry::{
    Context,
    trace::{FutureExt as _, TraceContextExt as _, Tracer as _, TracerProvider as _},
};
use opentelemetry_otlp::WithExportConfig as _;
use opentelemetry_sdk::{Resource, trace::SdkTracerProvider};
use std::{future::Future, time::Duration};
use tracing_subscriber::{EnvFilter, Layer as _, filter::filter_fn, prelude::*};

/// Install the node's ordinary console logging and optional runtime trace export.
pub fn install_cloud(default_filter: &str) -> anyhow::Result<Option<SdkTracerProvider>> {
    install("neocloud", "NEOCLOUD_TRACE_ENDPOINT", "NEOCLOUD_TRACE_BRIDGE", Some(default_filter))
}

fn install(
    service: &str,
    endpoint_var: &str,
    bridge_var: &str,
    console_filter: Option<&str>,
) -> anyhow::Result<Option<SdkTracerProvider>> {
    let console = console_filter.map(|filter| {
        tracing_subscriber::fmt::layer()
            .with_writer(std::io::stderr)
            .with_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| filter.into()))
    });
    let provider = match std::env::var(endpoint_var) {
        Ok(endpoint) => {
            let exporter = opentelemetry_otlp::SpanExporter::builder()
                .with_http()
                .with_endpoint(endpoint)
                .build()
                .context("build the runtime trace exporter")?;
            let resource = Resource::builder()
                .with_attribute(opentelemetry::KeyValue::new("neoc.runtime.name", service.to_owned()))
                .with_service_name(std::env::var("OTEL_SERVICE_NAME").unwrap_or_else(|_| service.to_owned()))
                .build();
            Some(SdkTracerProvider::builder().with_resource(resource).with_batch_exporter(exporter).build())
        }
        Err(std::env::VarError::NotPresent) if console.is_none() => return Ok(None),
        Err(std::env::VarError::NotPresent) => None,
        Err(error) => return Err(error.into()),
    };
    let bridge = std::env::var(bridge_var).as_deref() == Ok("1");
    let phases = provider.as_ref().map(|p| {
        tracing_opentelemetry::layer()
            .with_tracer(p.tracer("neoc.runtime"))
            .with_location(false)
            .with_tracked_inactivity(true)
            .with_filter(filter_fn(move |meta| {
                meta.module_path().is_some()
                    && (meta.target() == "neoc_perf" || (bridge && meta.target() == "neoc_bridge"))
            }))
    });
    tracing_subscriber::registry().with(console).with(phases).init();
    Ok(provider)
}

/// One standalone execution. The root is explicitly ended because a VM exit skips destructors.
pub struct CliRun {
    provider: SdkTracerProvider,
    context: Context,
}

impl CliRun {
    /// Without an endpoint the CLI leaves the process subscriber and script output alone.
    pub fn start(mode: &'static str) -> anyhow::Result<Option<Self>> {
        let Some(provider) = install("neoc", "NEOC_TRACE_ENDPOINT", "NEOC_TRACE_BRIDGE", None)? else {
            return Ok(None);
        };
        let span = provider.tracer("neoc.runtime").start("cli.run");
        let context = Context::new().with_span(span);
        context.span().set_attribute(opentelemetry::KeyValue::new("mode", mode));
        Ok(Some(Self { provider, context }))
    }

    /// Propagate the run across polls on the Tokio workers that drive Luau.
    pub fn instrument<F: Future>(&self, future: F) -> impl Future<Output = F::Output> {
        future.with_context(self.context.clone())
    }

    /// End and flush the root before a normal return or an explicit process exit.
    pub fn finish(&self, code: i32) {
        let span = self.context.span();
        span.set_attribute(opentelemetry::KeyValue::new("process.exit.code", i64::from(code)));
        if code != 0 {
            span.set_status(opentelemetry::trace::Status::error("nonzero exit"));
        }
        span.end();
        let _ = self.provider.shutdown_with_timeout(Duration::from_secs(5));
    }
}
