//! The route table.

use crate::{
    ApiSettings, AppState, Assets, adapters, apps, auth::authenticate, catalog, cluster, console, data,
    grants, mcp, serve,
};
use axum::{
    Extension, Router,
    http::Uri,
    middleware,
    response::Redirect,
    routing::{any, delete, get, post, put},
};
use neocloud_runtime::Runtime;
use neocloud_source::Catalog;
use std::sync::Arc;

pub fn router(
    runtime: Arc<Runtime>,
    catalog: Arc<Catalog>,
    assets: Arc<dyn Assets>,
    settings: ApiSettings,
) -> Router {
    let settings = Arc::new(settings);
    let control: Router<AppState> = Router::new()
        .route("/api/platform", get(cluster::platform))
        .route("/api/cluster", get(cluster::cluster))
        .route("/api/apps", get(apps::list_apps))
        .route(
            "/api/installs",
            post(apps::install).layer(axum::extract::DefaultBodyLimit::max(neoc_package::MAX_ARCHIVE)),
        )
        .route("/api/projects", get(apps::projects))
        .route("/api/templates", get(apps::templates))
        .route("/api/apps/{app}", delete(apps::delete_app))
        .route("/api/apps/{app}/init", post(apps::init_from_template))
        // a package body may be as large as an archive (a JSON deployment is limited to 8 MiB by the bundle's own check)
        .route(
            "/api/apps/{app}/deployments",
            post(apps::deploy)
                .layer(axum::extract::DefaultBodyLimit::max(neoc_package::MAX_ARCHIVE))
                .get(apps::deployments),
        )
        .route("/api/apps/{app}/deployments/{revision}", get(apps::revision))
        .route("/api/apps/{app}/rollback", post(apps::rollback))
        .route("/api/apps/{app}/invoke", post(apps::invoke))
        .route("/api/apps/{app}/grants", get(grants::view).put(grants::replace).post(grants::add_many))
        .route("/api/apps/{app}/grants-history", get(grants::history))
        .route("/api/apps/{app}/grants/{module}", post(grants::add).delete(grants::revoke))
        .route("/api/apps/{app}/secrets", get(data::secret_names))
        .route("/api/apps/{app}/secrets/{name}", put(data::set_secret).delete(data::delete_secret))
        .route("/api/apps/{app}/kv", get(data::kv_list))
        .route("/api/apps/{app}/kv/{key}", delete(data::kv_delete))
        .route("/api/apps/{app}/sql", post(data::sql))
        .route("/api/apps/{app}/logs", get(data::logs))
        .route("/api/apps/{app}/queues", get(data::queues))
        .route("/api/apps/{app}/queues/{queue}/messages", post(data::send_message))
        .route("/api/apps/{app}/dead-letters/redrive", post(data::redrive))
        .route("/api/sources", get(catalog::source_kinds))
        .route(
            "/api/apps/{app}/source",
            get(catalog::source_view).put(catalog::source_add).delete(catalog::source_remove),
        )
        .route("/api/apps/{app}/source/sync", post(catalog::source_sync))
        .route("/api/apps/{app}/source/releases/{tag}/{action}", post(catalog::release_action))
        .route("/api/adapters", get(adapters::list).post(adapters::install))
        .route("/api/adapters/{name}", delete(adapters::remove))
        .route("/api/adapters/{name}/{action}", post(adapters::toggle))
        .route("/mcp", post(mcp::handle))
        .layer(middleware::from_fn_with_state(settings.clone(), authenticate));
    let dir = settings.console_dir.clone();
    let embedded = assets.clone();
    let console = move |uri: Uri| console::serve(dir.clone(), embedded.clone(), uri);
    Router::new()
        .merge(control)
        // outside the API token: health checks can't send it, and a webhook's URL token is its authentication
        .route("/api/healthz", get(cluster::health))
        .route("/api/webhooks/{app}/{token}", post(catalog::webhook))
        .route("/apps/{app}", any(serve::app_root))
        .route("/apps/{app}/", any(serve::app_root))
        .route("/apps/{app}/{*rest}", any(serve::app_path))
        .route("/console", get(|| async { Redirect::permanent("/console/") }))
        .route("/console/", get(console.clone()))
        .route("/console/{*rest}", get(console))
        .fallback(serve::host_routed)
        .with_state(AppState { settings, runtime, catalog, assets })
}

/// The router of a namespace's own listener (`--namespace-listen`): that namespace's apps by their bare names
/// (`/apps/<app>/…`, previews at `/apps/<app>@<revision>/…`, and host names under the app domain), and nothing else:
/// no console, control API or MCP.
pub fn namespace_router(runtime: Arc<Runtime>, namespace: &str) -> Router {
    Router::new()
        .route("/apps/{app}", any(serve::app_root))
        .route("/apps/{app}/", any(serve::app_root))
        .route("/apps/{app}/{*rest}", any(serve::app_path))
        .fallback(serve::host_routed)
        .layer(Extension(serve::Namespace(namespace.to_owned())))
        .with_state(runtime)
}
