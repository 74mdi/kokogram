use crate::AppState;
use axum::extract::{ConnectInfo, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use kokogram_db::DbError;
use kokogram_protocol::{encode, Credentials, Message, Role, ServerMsg, State as AppStateDto, TokenReply};
use serde::Deserialize;
use serde_json::json;
use std::net::SocketAddr;
use std::sync::Arc;

type S = State<Arc<AppState>>;
pub struct ApiError(StatusCode, String);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

impl From<DbError> for ApiError {
    fn from(e: DbError) -> Self {
        match e {
            DbError::Invalid(m) => ApiError(StatusCode::BAD_REQUEST, m),
            DbError::Conflict(m) => ApiError(StatusCode::CONFLICT, m),
            DbError::NotFound => ApiError(StatusCode::NOT_FOUND, "not found".into()),
            DbError::Forbidden => ApiError(StatusCode::FORBIDDEN, "forbidden".into()),
            DbError::Auth => ApiError(StatusCode::UNAUTHORIZED, "invalid username or password".into()),
            DbError::Internal(m) => {
                eprintln!("internal error: {m}");
                ApiError(StatusCode::INTERNAL_SERVER_ERROR, "internal error".into())
            }
        }
    }
}

type Res<T> = Result<Json<T>, ApiError>;

fn client_ip(st: &AppState, addr: SocketAddr, h: &HeaderMap) -> String {
    if st.trust_proxy {
        if let Some(v) = h.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
            if let Some(first) = v.split(',').next() {
                return first.trim().to_string();
            }
        }
    }
    addr.ip().to_string()
}

fn limited() -> ApiError {
    ApiError(StatusCode::TOO_MANY_REQUESTS, "slow down".into())
}

pub(crate) fn bearer(h: &HeaderMap) -> Option<String> {
    h.get("authorization")?.to_str().ok()?.strip_prefix("Bearer ").map(|s| s.to_string())
}

fn auth(st: &AppState, h: &HeaderMap) -> Result<(i64, String), ApiError> {
    let uid = bearer(h).and_then(|t| st.db.user_for_token(&t)).ok_or(ApiError(StatusCode::UNAUTHORIZED, "not signed in".into()))?;
    if !st.limiter.allow(&format!("api:{}", uid.0), 40.0, 10.0) {
        return Err(limited());
    }
    Ok(uid)
}

fn notify(st: &AppState, users: &[i64]) {
    st.hub.send(users, encode(&ServerMsg::StateChanged), None);
}

pub async fn register(State(st): S, ConnectInfo(addr): ConnectInfo<SocketAddr>, h: HeaderMap, Json(c): Json<Credentials>) -> Res<TokenReply> {
    if !st.limiter.allow(&format!("reg:{}", client_ip(&st, addr, &h)), 5.0, 5.0 / 3600.0) {
        return Err(limited());
    }
    // Argon2 is slow and memory hungry: keep it off the async thread.
    let st2 = st.clone();
    let name = c.username.clone();
    let pw = c.password.clone();
    let out = tokio::task::spawn_blocking(move || {
        st2.db.register(&name, &pw)?;
        let token = st2.db.login(&name, &pw)?;
        Ok::<_, DbError>(token)
    })
    .await
    .map_err(|_| ApiError(StatusCode::INTERNAL_SERVER_ERROR, "internal error".into()))??;
    Ok(Json(TokenReply { token: out, username: c.username.to_lowercase() }))
}

pub async fn login(State(st): S, ConnectInfo(addr): ConnectInfo<SocketAddr>, h: HeaderMap, Json(c): Json<Credentials>) -> Res<TokenReply> {
    let ip = client_ip(&st, addr, &h);
    if !st.limiter.allow(&format!("login:{ip}"), 10.0, 10.0 / 60.0) || !st.limiter.allow(&format!("loginu:{}", c.username.to_lowercase()), 10.0, 10.0 / 300.0) {
        return Err(limited());
    }
    let st2 = st.clone();
    let (n, p) = (c.username.clone(), c.password.clone());
    let token = tokio::task::spawn_blocking(move || st2.db.login(&n, &p))
        .await
        .map_err(|_| ApiError(StatusCode::INTERNAL_SERVER_ERROR, "internal error".into()))??;
    Ok(Json(TokenReply { token, username: c.username.to_lowercase() }))
}

pub async fn logout(State(st): S, h: HeaderMap) -> Res<serde_json::Value> {
    if let Some(t) = bearer(&h) {
        st.db.revoke(&t)?;
    }
    Ok(Json(json!({})))
}

pub async fn state(State(st): S, h: HeaderMap) -> Res<AppStateDto> {
    let (uid, _) = auth(&st, &h)?;
    Ok(Json(st.db.state(uid)?))
}

#[derive(Deserialize)]
pub struct NameBody {
    name: String,
}

pub async fn create_server(State(st): S, h: HeaderMap, Json(b): Json<NameBody>) -> Res<serde_json::Value> {
    let (uid, _) = auth(&st, &h)?;
    let id = st.db.create_server(uid, &b.name)?;
    notify(&st, &[uid]);
    Ok(Json(json!({ "server_id": id })))
}

pub async fn create_channel(State(st): S, h: HeaderMap, Path(sid): Path<i64>, Json(b): Json<NameBody>) -> Res<serde_json::Value> {
    let (uid, _) = auth(&st, &h)?;
    let id = st.db.create_channel(uid, sid, &b.name)?;
    notify(&st, &st.db.server_members(sid));
    Ok(Json(json!({ "channel_id": id })))
}

pub async fn rename_channel(State(st): S, h: HeaderMap, Path(cid): Path<i64>, Json(b): Json<NameBody>) -> Res<serde_json::Value> {
    let (uid, _) = auth(&st, &h)?;
    let sid = st.db.rename_channel(uid, cid, &b.name)?;
    notify(&st, &st.db.server_members(sid));
    Ok(Json(json!({})))
}

pub async fn delete_channel(State(st): S, h: HeaderMap, Path(cid): Path<i64>) -> Res<serde_json::Value> {
    let (uid, _) = auth(&st, &h)?;
    let sid = st.db.delete_channel(uid, cid)?;
    notify(&st, &st.db.server_members(sid));
    Ok(Json(json!({})))
}

pub async fn create_category(State(st): S, h: HeaderMap, Path(sid): Path<i64>, Json(b): Json<NameBody>) -> Res<serde_json::Value> {
    let (uid, _) = auth(&st, &h)?;
    let id = st.db.create_category(uid, sid, &b.name)?;
    notify(&st, &st.db.server_members(sid));
    Ok(Json(json!({ "category_id": id })))
}

pub async fn rename_category(State(st): S, h: HeaderMap, Path(cat): Path<i64>, Json(b): Json<NameBody>) -> Res<serde_json::Value> {
    let (uid, _) = auth(&st, &h)?;
    let sid = st.db.rename_category(uid, cat, &b.name)?;
    notify(&st, &st.db.server_members(sid));
    Ok(Json(json!({})))
}

pub async fn delete_category(State(st): S, h: HeaderMap, Path(cat): Path<i64>) -> Res<serde_json::Value> {
    let (uid, _) = auth(&st, &h)?;
    let sid = st.db.delete_category(uid, cat)?;
    notify(&st, &st.db.server_members(sid));
    Ok(Json(json!({})))
}

#[derive(Deserialize)]
pub struct CategoryBody {
    category: Option<i64>,
}

pub async fn set_channel_category(State(st): S, h: HeaderMap, Path(cid): Path<i64>, Json(b): Json<CategoryBody>) -> Res<serde_json::Value> {
    let (uid, _) = auth(&st, &h)?;
    let sid = st.db.set_channel_category(uid, cid, b.category)?;
    notify(&st, &st.db.server_members(sid));
    Ok(Json(json!({})))
}

#[derive(Deserialize)]
pub struct SettingsBody {
    name: Option<String>,
    /// Absent: leave alone. null: clear. object: set.
    #[serde(default, deserialize_with = "double_option")]
    icon: Option<Option<kokogram_protocol::ServerIcon>>,
}

fn double_option<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(d).map(Some)
}

pub async fn server_settings(State(st): S, h: HeaderMap, Path(sid): Path<i64>, Json(b): Json<SettingsBody>) -> Res<serde_json::Value> {
    let (uid, _) = auth(&st, &h)?;
    st.db.update_server(uid, sid, b.name.as_deref(), b.icon.as_ref().map(|i| i.as_ref()))?;
    notify(&st, &st.db.server_members(sid));
    Ok(Json(json!({})))
}

pub async fn create_invite(State(st): S, h: HeaderMap, Path(sid): Path<i64>) -> Res<serde_json::Value> {
    let (uid, _) = auth(&st, &h)?;
    Ok(Json(json!({ "code": st.db.create_invite(uid, sid)? })))
}

#[derive(Deserialize)]
pub struct JoinBody {
    code: String,
}

pub async fn join(State(st): S, h: HeaderMap, Json(b): Json<JoinBody>) -> Res<serde_json::Value> {
    let (uid, _) = auth(&st, &h)?;
    let sid = st.db.join(uid, b.code.trim())?;
    notify(&st, &st.db.server_members(sid));
    Ok(Json(json!({ "server_id": sid })))
}

pub async fn leave(State(st): S, h: HeaderMap, Path(sid): Path<i64>) -> Res<serde_json::Value> {
    let (uid, _) = auth(&st, &h)?;
    st.db.leave(uid, sid)?;
    let mut u = st.db.server_members(sid);
    u.push(uid);
    notify(&st, &u);
    Ok(Json(json!({})))
}

pub async fn delete_server(State(st): S, h: HeaderMap, Path(sid): Path<i64>, Json(b): Json<NameBody>) -> Res<serde_json::Value> {
    let (uid, _) = auth(&st, &h)?;
    let members = st.db.delete_server(uid, sid, &b.name)?;
    notify(&st, &members);
    Ok(Json(json!({})))
}

#[derive(Deserialize)]
pub struct RoleBody {
    role: String,
}

pub async fn set_role(State(st): S, h: HeaderMap, Path((sid, name)): Path<(i64, String)>, Json(b): Json<RoleBody>) -> Res<serde_json::Value> {
    let (uid, _) = auth(&st, &h)?;
    let role = match b.role.as_str() {
        "admin" => Role::Admin,
        "member" => Role::Member,
        _ => return Err(ApiError(StatusCode::BAD_REQUEST, "role must be admin or member".into())),
    };
    st.db.set_role(uid, sid, &name, role)?;
    notify(&st, &st.db.server_members(sid));
    Ok(Json(json!({})))
}

pub async fn kick(State(st): S, h: HeaderMap, Path((sid, name)): Path<(i64, String)>) -> Res<serde_json::Value> {
    let (uid, _) = auth(&st, &h)?;
    let target = st.db.uid_of(&name);
    st.db.kick(uid, sid, &name)?;
    let mut u = st.db.server_members(sid);
    u.extend(target);
    notify(&st, &u);
    Ok(Json(json!({})))
}

#[derive(Deserialize)]
pub struct DmBody {
    username: String,
}

pub async fn open_dm(State(st): S, h: HeaderMap, Json(b): Json<DmBody>) -> Res<serde_json::Value> {
    let (uid, _) = auth(&st, &h)?;
    let (cid, other) = st.db.open_dm(uid, &b.username)?;
    notify(&st, &[uid, other]);
    Ok(Json(json!({ "channel_id": cid })))
}

#[derive(Deserialize)]
pub struct UserQuery {
    q: Option<String>,
}

pub async fn users(State(st): S, h: HeaderMap, Query(q): Query<UserQuery>) -> Res<Vec<String>> {
    auth(&st, &h)?;
    Ok(Json(st.db.search_users(q.q.as_deref().unwrap_or(""), 8)))
}

#[derive(Deserialize)]
pub struct HistQuery {
    before: Option<i64>,
    limit: Option<usize>,
}

pub async fn history(State(st): S, h: HeaderMap, Path(cid): Path<i64>, Query(q): Query<HistQuery>) -> Res<Vec<Message>> {
    let (uid, _) = auth(&st, &h)?;
    Ok(Json(st.db.history(uid, cid, q.before, q.limit.unwrap_or(50))?))
}

#[derive(Deserialize)]
pub struct PushBody {
    kind: String,
    endpoint: String,
    p256dh: Option<String>,
    auth: Option<String>,
}

/// Registers where to send a notification when the user has no live socket.
pub async fn push_add(State(st): S, h: HeaderMap, Json(b): Json<PushBody>) -> Res<serde_json::Value> {
    let (uid, _) = auth(&st, &h)?;
    st.db.add_push(uid, &b.kind, &b.endpoint, b.p256dh.as_deref(), b.auth.as_deref())?;
    Ok(Json(json!({})))
}

#[derive(Deserialize)]
pub struct PushRemove {
    endpoint: String,
}

pub async fn push_remove(State(st): S, h: HeaderMap, Json(b): Json<PushRemove>) -> Res<serde_json::Value> {
    let (uid, _) = auth(&st, &h)?;
    st.db.remove_push(uid, &b.endpoint)?;
    Ok(Json(json!({})))
}

/// The public half of this server's VAPID keypair, for browser PushManager.subscribe.
/// Generated on first use. 404 when the server was built without the `push` feature.
#[cfg(feature = "push")]
pub async fn push_key(State(st): S) -> Res<serde_json::Value> {
    match crate::push::vapid_public(&st.db) {
        Some(k) => Ok(Json(json!({ "key": k }))),
        None => Err(ApiError(StatusCode::INTERNAL_SERVER_ERROR, "internal error".into())),
    }
}

#[cfg(not(feature = "push"))]
pub async fn push_key() -> ApiError {
    ApiError(StatusCode::NOT_FOUND, "this server was built without push support".into())
}

#[derive(Deserialize)]
pub struct AppearanceBody {
    theme: String,
    shape: String,
    #[serde(default)]
    accent: String,
}

fn appearance_json(a: &kokogram_db::Appearance) -> serde_json::Value {
    json!({ "theme": a.theme, "shape": a.shape, "accent": a.accent, "updated": a.updated })
}

/// The account's synced appearance, or `{"appearance": null}` if it was never set.
pub async fn appearance_get(State(st): S, h: HeaderMap) -> Res<serde_json::Value> {
    let (uid, _) = auth(&st, &h)?;
    Ok(Json(json!({ "appearance": st.db.appearance(uid)?.as_ref().map(appearance_json) })))
}

/// Saves the appearance (last write wins) and tells the account's other live sockets to re-read it.
pub async fn appearance_put(State(st): S, h: HeaderMap, Json(b): Json<AppearanceBody>) -> Res<serde_json::Value> {
    let (uid, _) = auth(&st, &h)?;
    let a = st.db.set_appearance(uid, &b.theme, &b.shape, &b.accent)?;
    notify(&st, &[uid]);
    Ok(Json(json!({ "appearance": appearance_json(&a) })))
}

/// Facts about one member of a server the caller is in: role, when they joined, message count, online now.
pub async fn member_info(State(st): S, h: HeaderMap, Path((sid, name)): Path<(i64, String)>) -> Res<serde_json::Value> {
    let (uid, _) = auth(&st, &h)?;
    let m = st.db.member_info(uid, sid, &name)?;
    Ok(Json(json!({
        "username": m.username,
        "role": role_str(&m.role),
        "joined": m.joined,
        "account_created": m.account_created,
        "messages": m.messages,
        "online": st.hub.is_online(m.user_id),
    })))
}

fn role_str(r: &kokogram_protocol::Role) -> &'static str {
    match r {
        kokogram_protocol::Role::Owner => "owner",
        kokogram_protocol::Role::Admin => "admin",
        kokogram_protocol::Role::Member => "member",
    }
}

/// Admins and owners create a webhook for a channel. The secret is returned once; the caller builds
/// the URL as /hook/<id>/<secret>.
pub async fn create_webhook(State(st): S, h: HeaderMap, Path(cid): Path<i64>, Json(b): Json<NameBody>) -> Res<serde_json::Value> {
    let (uid, _) = auth(&st, &h)?;
    let (id, secret) = st.db.create_webhook(uid, cid, &b.name)?;
    if let Some(sid) = st.db.channel_server(cid) {
        notify(&st, &st.db.server_members(sid));
    }
    Ok(Json(json!({ "id": id, "secret": secret, "path": format!("/hook/{id}/{secret}") })))
}

pub async fn delete_webhook(State(st): S, h: HeaderMap, Path(id): Path<i64>) -> Res<serde_json::Value> {
    let (uid, _) = auth(&st, &h)?;
    st.db.delete_webhook(uid, id)?;
    Ok(Json(json!({})))
}

#[derive(Deserialize)]
pub struct HookBody {
    content: String,
}

/// Posts a message as the webhook's bot. No login: the secret in the path is the credential.
pub async fn hook_post(State(st): S, Path((id, secret)): Path<(i64, String)>, Json(b): Json<HookBody>) -> Res<serde_json::Value> {
    if !st.limiter.allow(&format!("hook:{id}"), 10.0, 1.0) {
        return Err(limited());
    }
    let (bot, cid) = st.db.webhook_target(id, &secret)?;
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let client_id = format!("hook-{id}-{nanos:x}");
    let (m, is_new) = st.db.insert_message(bot, cid, &client_id, &b.content, None)?;
    if is_new {
        let users = st.db.channel_users(cid);
        st.hub.send(&users, kokogram_protocol::encode(&kokogram_protocol::ServerMsg::New { message: m.clone() }), None);
        crate::push::after_message(&st, bot, &users, cid, m.id);
    }
    Ok(Json(json!({ "id": m.id })))
}
