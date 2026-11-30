//! Kokogram server: REST for accounts and state, one WebSocket per client for realtime.
mod cors;
mod hub;
mod limit;
mod push;
mod rest;
mod ws;

pub use hub::Hub;
use limit::Limiter;

use axum::extract::DefaultBodyLimit;
use axum::routing::{delete, get, post};
use axum::Router;
use kokogram_db::Db;
use std::sync::Arc;

pub struct AppState {
    pub db: Db,
    pub hub: Hub,
    pub(crate) limiter: Limiter,
    pub(crate) trust_proxy: bool,
    pub(crate) cors: cors::Cors,
}

impl AppState {
    pub fn new(db: Db, trust_proxy: bool) -> Self {
        AppState { db, hub: Hub::default(), limiter: Limiter::default(), trust_proxy, cors: cors::Cors::default() }
    }

    /// Allow browsers on these origins (comma separated, or `*`) to call the API.
    pub fn with_cors(mut self, spec: &str) -> Self {
        self.cors = cors::Cors::parse(spec);
        self
    }
}

pub fn router(state: Arc<AppState>) -> Router {
    let cors = state.cors.clone();
    let app = Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/ws", get(ws::upgrade))
        .route("/api/register", post(rest::register))
        .route("/api/login", post(rest::login))
        .route("/api/logout", post(rest::logout))
        .route("/api/state", get(rest::state))
        .route("/api/servers", post(rest::create_server))
        .route("/api/servers/:id/channels", post(rest::create_channel))
        .route("/api/servers/:id/invites", post(rest::create_invite))
        .route("/api/servers/:id/settings", post(rest::server_settings))
        .route("/api/servers/:id/categories", post(rest::create_category))
        .route("/api/categories/:id/rename", post(rest::rename_category))
        .route("/api/categories/:id/delete", post(rest::delete_category))
        .route("/api/channels/:id/category", post(rest::set_channel_category))
        .route("/api/channels/:id/rename", post(rest::rename_channel))
        .route("/api/channels/:id/delete", post(rest::delete_channel))
        .route("/api/servers/:id/leave", post(rest::leave))
        .route("/api/servers/:id/delete", post(rest::delete_server))
        .route("/api/servers/:id/members/:name/role", post(rest::set_role))
        .route("/api/servers/:id/members/:name", delete(rest::kick).get(rest::member_info))
        .route("/api/join", post(rest::join))
        .route("/api/dms", post(rest::open_dm))
        .route("/api/users", get(rest::users))
        .route("/api/appearance", get(rest::appearance_get).put(rest::appearance_put))
        .route("/api/channels/:id/webhooks", post(rest::create_webhook))
        .route("/api/webhooks/:id/delete", post(rest::delete_webhook))
        .route("/hook/:id/:secret", post(rest::hook_post))
        .route("/api/push", post(rest::push_add))
        .route("/api/push/remove", post(rest::push_remove))
        .route("/api/push/key", get(rest::push_key))
        .route("/api/channels/:id/messages", get(rest::history))
        .layer(DefaultBodyLimit::max(16 * 1024))
        .with_state(state);
    // Always on: a preflight gets a clean 204 even when no origin is allowed (the browser then blocks it
    // with a clear CORS message instead of a confusing 405), and allowed origins get the headers.
    app.layer(axum::middleware::from_fn_with_state(cors, cors::layer))
}
