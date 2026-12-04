//! An operator-selected OTLP endpoint receives only explicitly instrumented runtime phases.
use anyhow::Context as _;
use opentelemetry::trace::TracerProvider as _;
use opentelemetry_otlp::WithExportConfig as _;
use opentelemetry_sdk::{Resource, trace::SdkTracerProvider};
use tracing_subscriber::{EnvFilter, Layer as _, filter::filter_fn, prelude::*};

pub fn install(default_filter: &str) -> anyhow::Result<Option<SdkTracerProvider>> {
    let console = tracing_subscriber::fmt::layer()
        .with_writer(std::io::stderr)
        .with_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| default_filter.into()));
    let provider = match std::env::var("NEOCLOUD_TRACE_ENDPOINT") {
        Ok(endpoint) => {
            let exporter = opentelemetry_otlp::SpanExporter::builder()
                .with_http()
                .with_endpoint(endpoint)
                .build()
                .context("build the NeoCloud trace exporter")?;
            let resource = Resource::builder()
                .with_service_name(std::env::var("OTEL_SERVICE_NAME").unwrap_or_else(|_| "neocloud".into()))
                .build();
            Some(SdkTracerProvider::builder().with_resource(resource).with_batch_exporter(exporter).build())
        }
        Err(std::env::VarError::NotPresent) => None,
        Err(error) => return Err(error.into()),
    };
    let bridge = std::env::var("NEOCLOUD_TRACE_BRIDGE").as_deref() == Ok("1");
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
