use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::{FromRequestParts, Path, Query, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, COOKIE, ETAG, IF_NONE_MATCH, LOCATION, SET_COOKIE};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{delete, get, patch, post, put};
use axum::{Json, Router};
use chrono::{Local, NaiveDate};
use rust_embed::RustEmbed;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tower_http::compression::CompressionLayer;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::set_header::SetResponseHeaderLayer;
use tracing::{error, warn};

use crate::config::Config;
use crate::db::{
    CustomFoodInput, Database, FoodItem, ImportV1Payload, NewEntry, UpdateEntry, UserSettings,
};
use crate::food::{valid_ean, FoodError, FoodService};
use crate::google_health::{
    GoogleError, GoogleHealthClient, ACTIVE_ENERGY_BURNED, TOTAL_CALORIES,
};
use crate::session::{
    extract_cookie, format_cookie, random_state, AllowList, SessionManager, SESSION_COOKIE,
    STATE_COOKIE,
};

#[derive(RustEmbed)]
#[folder = "static/"]
struct Assets;

pub struct AppState {
    pub cfg: Config,
    pub db: Arc<Database>,
    pub food: FoodService,
    pub google: GoogleHealthClient,
    pub sessions: SessionManager,
    pub allowed: AllowList,
    pub etags: HashMap<String, String>,
}

impl AppState {
    pub fn new(cfg: Config) -> rusqlite::Result<Arc<Self>> {
        let db = Arc::new(Database::open(&cfg.data_dir)?);
        Ok(Self::with_db(cfg, db))
    }

    pub fn with_db(cfg: Config, db: Arc<Database>) -> Arc<Self> {
        let users_dir = cfg.data_dir.join("users");
        let google = GoogleHealthClient::new(
            cfg.google_client_id.clone(),
            cfg.google_client_secret.clone(),
            cfg.google_redirect_url.clone(),
            users_dir,
        );
        let sessions = SessionManager::new(&cfg.session_secret, &cfg.data_dir);
        let allowed = AllowList::new(&cfg.allowed_emails);
        let food = FoodService::new(Arc::clone(&db));
        let mut etags = HashMap::new();
        for file in Assets::iter() {
            if let Some(content) = Assets::get(&file) {
                let mut h = Sha256::new();
                h.update(&content.data);
                let digest = h.finalize();
                let tag = format!("\"{}\"", hex::encode(&digest[..8]));
                etags.insert(file.to_string(), tag);
            }
        }
        Arc::new(Self {
            cfg,
            db,
            food,
            google,
            sessions,
            allowed,
            etags,
        })
    }

    fn session_uid(&self, headers: &HeaderMap) -> Option<String> {
        let cookie_hdr = headers.get(COOKIE).and_then(|v| v.to_str().ok());
        let tok = extract_cookie(cookie_hdr, SESSION_COOKIE)?;
        self.sessions.verify_token(&tok)
    }
}

pub fn build_router(state: Arc<AppState>) -> Router {
    Router::new()
        // PWA & statiques
        .route("/", get(serve_index))
        .route("/sw.js", get(serve_sw))
        .route("/manifest.webmanifest", get(serve_manifest))
        .route("/static/{*path}", get(serve_static))
        .route("/healthz", get(|| async { "ok" }))
        // OAuth Google & session
        .route("/auth/google/login", get(google_login))
        .route("/auth/google/callback", get(google_callback))
        .route("/auth/logout", post(logout))
        .route("/api/me", get(me))
        .route("/api/health/status", get(health_status))
        .route("/api/health/calories", get(health_calories))
        // Données synchronisées (SQLite)
        .route("/api/day/{date}", get(get_day))
        .route("/api/day/{date}/burn", put(set_manual_burn))
        .route("/api/entries", post(add_entry))
        .route("/api/entries/{id}", patch(update_entry).delete(delete_entry))
        .route("/api/meals/copy", post(copy_meal))
        .route("/api/settings", get(get_settings).put(save_settings))
        .route("/api/trends", get(get_trends))
        .route("/api/weights/{date}", put(upsert_weight).delete(delete_weight))
        // Recherche & aliments
        .route("/api/foods/search", get(food_search))
        .route("/api/foods/ean/{ean}", get(food_by_ean))
        .route("/api/foods/saved", get(foods_saved))
        .route("/api/foods/favorites/toggle", post(toggle_favorite))
        .route("/api/foods/custom", post(create_custom_food))
        .route("/api/foods/custom/{id}", delete(delete_custom_food))
        // Migration v1 & sauvegarde
        .route("/api/import/v1", post(import_v1))
        .route("/api/export", get(export_data))
        .with_state(state)
        .layer(RequestBodyLimitLayer::new(5 * 1024 * 1024))
        .layer(CompressionLayer::new())
        .layer(SetResponseHeaderLayer::overriding(
            axum::http::header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            axum::http::header::REFERRER_POLICY,
            HeaderValue::from_static("same-origin"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            axum::http::header::X_FRAME_OPTIONS,
            HeaderValue::from_static("DENY"),
        ))
}

// ---- Extracteur d'utilisateur authentifié ----

struct AuthUser(String);

impl FromRequestParts<Arc<AppState>> for AuthUser {
    type Rejection = (StatusCode, Json<ErrorBody>);

    async fn from_request_parts(
        parts: &mut Parts,
        state: &Arc<AppState>,
    ) -> Result<Self, Self::Rejection> {
        if !state.google.configured() {
            return Ok(AuthUser("local".into()));
        }
        if let Some(uid) = state.session_uid(&parts.headers) {
            if state.google.user(&uid).is_some() {
                return Ok(AuthUser(uid));
            }
        }
        Err(api_err(
            StatusCode::UNAUTHORIZED,
            "Connecte-toi avec ton compte Google pour utiliser l'appli",
        ))
    }
}

#[derive(Serialize)]
struct ErrorBody {
    error: String,
}

fn api_err(status: StatusCode, msg: impl Into<String>) -> (StatusCode, Json<ErrorBody>) {
    (status, Json(ErrorBody { error: msg.into() }))
}

type ApiResult<T> = Result<Json<T>, (StatusCode, Json<ErrorBody>)>;

fn valid_date(s: &str) -> bool {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok()
}

// ---- Fichiers embarqués ----

async fn serve_index() -> Response {
    serve_embedded("index.html", "no-cache", None, &HeaderMap::new())
}

async fn serve_sw() -> Response {
    serve_embedded("sw.js", "no-cache", Some("application/javascript; charset=utf-8"), &HeaderMap::new())
}

async fn serve_manifest() -> Response {
    serve_embedded(
        "manifest.webmanifest",
        "no-cache",
        Some("application/manifest+json; charset=utf-8"),
        &HeaderMap::new(),
    )
}

async fn serve_static(
    State(state): State<Arc<AppState>>,
    Path(path): Path<String>,
    headers: HeaderMap,
) -> Response {
    let clean = path.trim_start_matches('/');
    if clean.is_empty() || clean.contains("..") {
        return StatusCode::NOT_FOUND.into_response();
    }
    if let Some(etag) = state.etags.get(clean) {
        if let Some(inm) = headers.get(IF_NONE_MATCH).and_then(|v| v.to_str().ok()) {
            if inm == etag {
                let mut h = HeaderMap::new();
                if let Ok(v) = HeaderValue::from_str(etag) {
                    h.insert(ETAG, v);
                }
                h.insert(CACHE_CONTROL, HeaderValue::from_static("public, max-age=0, must-revalidate"));
                return (StatusCode::NOT_MODIFIED, h).into_response();
            }
        }
        return serve_embedded(clean, "public, max-age=0, must-revalidate", None, &{
            let mut m = HeaderMap::new();
            if let Ok(v) = HeaderValue::from_str(etag) {
                m.insert(ETAG, v);
            }
            m
        });
    }
    StatusCode::NOT_FOUND.into_response()
}

fn serve_embedded(
    path: &str,
    cache_control: &str,
    content_type_override: Option<&str>,
    extra: &HeaderMap,
) -> Response {
    let Some(file) = Assets::get(path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mime = content_type_override
        .map(String::from)
        .unwrap_or_else(|| mime_guess::from_path(path).first_or_octet_stream().to_string());
    let mut headers = extra.clone();
    if let Ok(v) = HeaderValue::from_str(&mime) {
        headers.insert(CONTENT_TYPE, v);
    }
    if let Ok(v) = HeaderValue::from_str(cache_control) {
        headers.insert(CACHE_CONTROL, v);
    }
    (StatusCode::OK, headers, file.data.into_owned()).into_response()
}

// ---- Auth & Google Health ----

async fn google_login(State(state): State<Arc<AppState>>) -> Response {
    if !state.google.configured() {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            "GOOGLE_CLIENT_ID / GOOGLE_CLIENT_SECRET non configurés",
        )
            .into_response();
    }
    let st = random_state();
    let cookie = format_cookie(STATE_COOKIE, &st, "/auth/google", 600, state.cfg.secure_cookies());
    let mut headers = HeaderMap::new();
    if let Ok(v) = HeaderValue::from_str(&cookie) {
        headers.insert(SET_COOKIE, v);
    }
    if let Ok(v) = HeaderValue::from_str(&state.google.auth_url(&st)) {
        headers.insert(LOCATION, v);
    }
    (StatusCode::FOUND, headers).into_response()
}

#[derive(Deserialize)]
struct OAuthCallbackQuery {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

async fn google_callback(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<OAuthCallbackQuery>,
) -> Response {
    let cookie_hdr = headers.get(COOKIE).and_then(|v| v.to_str().ok());
    let saved_state = extract_cookie(cookie_hdr, STATE_COOKIE).unwrap_or_default();
    let req_state = q.state.unwrap_or_default();
    if saved_state.is_empty() || saved_state != req_state {
        return (StatusCode::BAD_REQUEST, "état OAuth invalide, recommence la connexion").into_response();
    }

    let clear_state = format_cookie(STATE_COOKIE, "", "/auth/google", -1, state.cfg.secure_cookies());
    let mut resp_headers = HeaderMap::new();
    if let Ok(v) = HeaderValue::from_str(&clear_state) {
        resp_headers.append(SET_COOKIE, v);
    }

    if q.error.is_some() {
        return (resp_headers, Redirect::to("/?google=refuse")).into_response();
    }

    let code = q.code.unwrap_or_default();
    let (claims, tok) = match state.google.exchange(&code).await {
        Ok(res) => res,
        Err(e) => {
            warn!("échange oauth : {e}");
            return (resp_headers, Redirect::to("/?google=erreur")).into_response();
        }
    };

    if !state.allowed.allows(&claims) {
        warn!("connexion refusée : {} n'est pas dans ALLOWED_EMAILS", claims.email);
        state.google.revoke(&tok).await;
        return (resp_headers, Redirect::to("/?google=interdit")).into_response();
    }

    if let Err(e) = state.google.store(&claims, tok) {
        error!("enregistrement compte {} : {e}", claims.email);
        return (resp_headers, Redirect::to("/?google=erreur")).into_response();
    }

    let sess = state
        .sessions
        .set_cookie_header(&claims.sub, state.cfg.secure_cookies());
    if let Ok(v) = HeaderValue::from_str(&sess) {
        resp_headers.append(SET_COOKIE, v);
    }
    (resp_headers, Redirect::to("/?google=ok")).into_response()
}

#[derive(Deserialize, Default)]
struct LogoutQuery {
    #[serde(default)]
    revoke: bool,
}

async fn logout(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<LogoutQuery>,
) -> Response {
    if q.revoke {
        if let Some(uid) = state.session_uid(&headers) {
            state.google.disconnect(&uid).await;
        }
    }
    let clear = state.sessions.clear_cookie_header(state.cfg.secure_cookies());
    let mut h = HeaderMap::new();
    if let Ok(v) = HeaderValue::from_str(&clear) {
        h.insert(SET_COOKIE, v);
    }
    (h, Json(serde_json::json!({ "connected": false }))).into_response()
}

async fn me(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let configured = state.google.configured();
    let mut connected = false;
    let mut user = None;
    let mut uid_for_settings = None;

    if configured {
        if let Some(uid) = state.session_uid(&headers) {
            if let Some(u) = state.google.user(&uid) {
                connected = state.google.connected(&uid);
                user = Some(u);
                uid_for_settings = Some(uid);
            }
        }
    } else {
        uid_for_settings = Some("local".into());
    }

    let settings = uid_for_settings
        .as_deref()
        .and_then(|u| state.db.get_settings(u).ok());

    Json(serde_json::json!({
        "configured": configured,
        "connected": connected,
        "user": user,
        "settings": settings,
    }))
    .into_response()
}

async fn health_status(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let configured = state.google.configured();
    let mut connected = false;
    let mut user = None;
    if let Some(uid) = state.session_uid(&headers) {
        if let Some(u) = state.google.user(&uid) {
            connected = state.google.connected(&uid);
            user = Some(u);
        }
    }
    Json(serde_json::json!({
        "configured": configured,
        "connected": connected,
        "user": user,
    }))
    .into_response()
}

#[derive(Deserialize)]
struct DateQuery {
    date: String,
}

async fn health_calories(
    State(state): State<Arc<AppState>>,
    AuthUser(uid): AuthUser,
    Query(q): Query<DateQuery>,
) -> ApiResult<serde_json::Value> {
    if !state.google.configured() {
        return Err(api_err(StatusCode::UNAUTHORIZED, GoogleError::NotConnected.to_string()));
    }
    let day = NaiveDate::parse_from_str(&q.date, "%Y-%m-%d")
        .map_err(|_| api_err(StatusCode::BAD_REQUEST, "date attendue au format AAAA-MM-JJ"))?;

    let (res_total, res_active) = tokio::join!(
        state.google.daily_kcal(&uid, TOTAL_CALORIES, day),
        state.google.daily_kcal(&uid, ACTIVE_ENERGY_BURNED, day)
    );

    if matches!(res_total, Err(GoogleError::NotConnected)) {
        return Err(api_err(StatusCode::UNAUTHORIZED, GoogleError::NotConnected.to_string()));
    }
    if res_total.is_err() && res_active.is_err() {
        warn!("google health : {:?} / {:?}", res_total.err(), res_active.err());
        return Err(api_err(StatusCode::BAD_GATEWAY, "Google Health ne répond pas"));
    }

    let total = res_total.ok().flatten();
    let active = res_active.ok().flatten();

    if total.is_some() || active.is_some() {
        let _ = state.db.save_google_burn(&uid, &q.date, total, active);
    }

    Ok(Json(serde_json::json!({
        "date": q.date,
        "totalKcal": total,
        "activeKcal": active,
        "fetchedAt": crate::db::now_ms(),
    })))
}

// ---- Données synchronisées ----

async fn get_day(
    State(state): State<Arc<AppState>>,
    AuthUser(uid): AuthUser,
    Path(date): Path<String>,
) -> ApiResult<crate::db::DayBundle> {
    if !valid_date(&date) {
        return Err(api_err(StatusCode::BAD_REQUEST, "date invalide"));
    }
    state
        .db
        .get_day(&uid, &date)
        .map(Json)
        .map_err(|e| {
            error!("get_day {date}: {e}");
            api_err(StatusCode::INTERNAL_SERVER_ERROR, "erreur serveur")
        })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BurnInput {
    manual_kcal: Option<f64>,
}

async fn set_manual_burn(
    State(state): State<Arc<AppState>>,
    AuthUser(uid): AuthUser,
    Path(date): Path<String>,
    Json(body): Json<BurnInput>,
) -> ApiResult<crate::db::DailyBurn> {
    if !valid_date(&date) {
        return Err(api_err(StatusCode::BAD_REQUEST, "date invalide"));
    }
    state
        .db
        .set_manual_burn(&uid, &date, body.manual_kcal)
        .map(Json)
        .map_err(|e| {
            error!("set_manual_burn: {e}");
            api_err(StatusCode::INTERNAL_SERVER_ERROR, "erreur serveur")
        })
}

async fn add_entry(
    State(state): State<Arc<AppState>>,
    AuthUser(uid): AuthUser,
    Json(body): Json<NewEntry>,
) -> ApiResult<crate::db::Entry> {
    if !valid_date(&body.date) {
        return Err(api_err(StatusCode::BAD_REQUEST, "date invalide"));
    }
    if body.name.trim().is_empty() {
        return Err(api_err(StatusCode::BAD_REQUEST, "nom d'aliment requis"));
    }
    state
        .db
        .add_entry(&uid, body)
        .map(Json)
        .map_err(|e| {
            error!("add_entry: {e}");
            api_err(StatusCode::INTERNAL_SERVER_ERROR, "impossible d'ajouter l'aliment")
        })
}

async fn update_entry(
    State(state): State<Arc<AppState>>,
    AuthUser(uid): AuthUser,
    Path(id): Path<String>,
    Json(body): Json<UpdateEntry>,
) -> ApiResult<crate::db::Entry> {
    match state.db.update_entry(&uid, &id, body) {
        Ok(Some(e)) => Ok(Json(e)),
        Ok(None) => Err(api_err(StatusCode::NOT_FOUND, "entrée introuvable")),
        Err(e) => {
            error!("update_entry: {e}");
            Err(api_err(StatusCode::INTERNAL_SERVER_ERROR, "erreur serveur"))
        }
    }
}

async fn delete_entry(
    State(state): State<Arc<AppState>>,
    AuthUser(uid): AuthUser,
    Path(id): Path<String>,
) -> ApiResult<serde_json::Value> {
    match state.db.delete_entry(&uid, &id) {
        Ok(Some(e)) => Ok(Json(serde_json::json!({ "deleted": e }))),
        Ok(None) => Err(api_err(StatusCode::NOT_FOUND, "entrée introuvable")),
        Err(e) => {
            error!("delete_entry: {e}");
            Err(api_err(StatusCode::INTERNAL_SERVER_ERROR, "erreur serveur"))
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CopyMealBody {
    from_date: String,
    from_meal: String,
    to_date: String,
    to_meal: String,
}

async fn copy_meal(
    State(state): State<Arc<AppState>>,
    AuthUser(uid): AuthUser,
    Json(body): Json<CopyMealBody>,
) -> ApiResult<serde_json::Value> {
    if !valid_date(&body.from_date) || !valid_date(&body.to_date) {
        return Err(api_err(StatusCode::BAD_REQUEST, "date invalide"));
    }
    let entries = state
        .db
        .copy_meal(&uid, &body.from_date, &body.from_meal, &body.to_date, &body.to_meal)
        .map_err(|e| {
            error!("copy_meal: {e}");
            api_err(StatusCode::INTERNAL_SERVER_ERROR, "erreur serveur")
        })?;
    Ok(Json(serde_json::json!({ "entries": entries })))
}

async fn get_settings(
    State(state): State<Arc<AppState>>,
    AuthUser(uid): AuthUser,
) -> ApiResult<UserSettings> {
    state
        .db
        .get_settings(&uid)
        .map(Json)
        .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "erreur serveur"))
}

async fn save_settings(
    State(state): State<Arc<AppState>>,
    AuthUser(uid): AuthUser,
    Json(body): Json<UserSettings>,
) -> ApiResult<UserSettings> {
    state
        .db
        .save_settings(&uid, body)
        .map(Json)
        .map_err(|e| {
            error!("save_settings: {e}");
            api_err(StatusCode::INTERNAL_SERVER_ERROR, "erreur serveur")
        })
}

#[derive(Deserialize)]
struct TrendsQuery {
    days: Option<i64>,
    end: Option<String>,
}

async fn get_trends(
    State(state): State<Arc<AppState>>,
    AuthUser(uid): AuthUser,
    Query(q): Query<TrendsQuery>,
) -> ApiResult<crate::db::TrendsResponse> {
    let days = q.days.unwrap_or(7);
    let end = q
        .end
        .as_deref()
        .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
        .unwrap_or_else(|| Local::now().date_naive());
    state
        .db
        .get_trends(&uid, days, end)
        .map(Json)
        .map_err(|e| {
            error!("get_trends: {e}");
            api_err(StatusCode::INTERNAL_SERVER_ERROR, "erreur serveur")
        })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WeightInput {
    weight_kg: f64,
    #[serde(default)]
    note: String,
}

async fn upsert_weight(
    State(state): State<Arc<AppState>>,
    AuthUser(uid): AuthUser,
    Path(date): Path<String>,
    Json(body): Json<WeightInput>,
) -> ApiResult<crate::db::WeightLog> {
    if !valid_date(&date) {
        return Err(api_err(StatusCode::BAD_REQUEST, "date invalide"));
    }
    if !body.weight_kg.is_finite() || body.weight_kg < 30.0 || body.weight_kg > 300.0 {
        return Err(api_err(StatusCode::BAD_REQUEST, "poids invalide (30 à 300 kg)"));
    }
    state
        .db
        .upsert_weight(&uid, &date, body.weight_kg, body.note)
        .map(Json)
        .map_err(|e| {
            error!("upsert_weight: {e}");
            api_err(StatusCode::INTERNAL_SERVER_ERROR, "erreur serveur")
        })
}

async fn delete_weight(
    State(state): State<Arc<AppState>>,
    AuthUser(uid): AuthUser,
    Path(date): Path<String>,
) -> ApiResult<serde_json::Value> {
    if !valid_date(&date) {
        return Err(api_err(StatusCode::BAD_REQUEST, "date invalide"));
    }
    state
        .db
        .delete_weight(&uid, &date)
        .map(|_| Json(serde_json::json!({ "ok": true })))
        .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "erreur serveur"))
}

// ---- Recherche & aliments ----

#[derive(Deserialize)]
struct SearchQuery {
    q: Option<String>,
    off: Option<String>,
}

async fn food_search(
    State(state): State<Arc<AppState>>,
    AuthUser(uid): AuthUser,
    Query(q): Query<SearchQuery>,
) -> ApiResult<crate::food::SearchResponse> {
    let query = q.q.unwrap_or_default();
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Err(api_err(StatusCode::BAD_REQUEST, "Tape au moins 1 caractère"));
    }
    if trimmed.chars().count() > 100 {
        return Err(api_err(StatusCode::BAD_REQUEST, "Recherche trop longue"));
    }
    let include_off = q.off.as_deref() != Some("0");
    Ok(Json(state.food.search(&uid, trimmed, include_off).await))
}

async fn food_by_ean(
    State(state): State<Arc<AppState>>,
    AuthUser(uid): AuthUser,
    Path(ean): Path<String>,
) -> ApiResult<FoodItem> {
    if !valid_ean(&ean) {
        return Err(api_err(StatusCode::BAD_REQUEST, "Code-barre invalide (8 à 14 chiffres)"));
    }
    match state.food.by_ean(&uid, &ean).await {
        Ok(f) => Ok(Json(f)),
        Err(FoodError::NotFound) => Err(api_err(StatusCode::NOT_FOUND, FoodError::NotFound.to_string())),
        Err(FoodError::Unavailable) => Err(api_err(
            StatusCode::SERVICE_UNAVAILABLE,
            "Open Food Facts est momentanément saturé. Tu peux réessayer ou créer cet aliment.",
        )),
    }
}

async fn foods_saved(
    State(state): State<Arc<AppState>>,
    AuthUser(uid): AuthUser,
) -> ApiResult<serde_json::Value> {
    let (favorites, recents) = state
        .db
        .list_favorites_and_recents(&uid)
        .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "erreur serveur"))?;
    let custom_foods = state
        .db
        .list_custom_foods(&uid)
        .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "erreur serveur"))?;
    Ok(Json(serde_json::json!({
        "favorites": favorites,
        "recents": recents,
        "customFoods": custom_foods,
    })))
}

async fn toggle_favorite(
    State(state): State<Arc<AppState>>,
    AuthUser(uid): AuthUser,
    Json(item): Json<FoodItem>,
) -> ApiResult<serde_json::Value> {
    let is_fav = state
        .db
        .toggle_favorite(&uid, &item)
        .map_err(|e| {
            error!("toggle_favorite: {e}");
            api_err(StatusCode::INTERNAL_SERVER_ERROR, "erreur serveur")
        })?;
    Ok(Json(serde_json::json!({ "isFavorite": is_fav })))
}

async fn create_custom_food(
    State(state): State<Arc<AppState>>,
    AuthUser(uid): AuthUser,
    Json(body): Json<CustomFoodInput>,
) -> ApiResult<crate::db::CustomFood> {
    if body.name.trim().is_empty() {
        return Err(api_err(StatusCode::BAD_REQUEST, "Nom d'aliment requis"));
    }
    state
        .db
        .create_custom_food(&uid, body)
        .map(Json)
        .map_err(|e| {
            error!("create_custom_food: {e}");
            api_err(StatusCode::INTERNAL_SERVER_ERROR, "erreur serveur")
        })
}

async fn delete_custom_food(
    State(state): State<Arc<AppState>>,
    AuthUser(uid): AuthUser,
    Path(id): Path<String>,
) -> ApiResult<serde_json::Value> {
    state
        .db
        .delete_custom_food(&uid, &id)
        .map(|_| Json(serde_json::json!({ "ok": true })))
        .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "erreur serveur"))
}

// ---- Import v1 & Export ----

async fn import_v1(
    State(state): State<Arc<AppState>>,
    AuthUser(uid): AuthUser,
    Json(body): Json<ImportV1Payload>,
) -> ApiResult<serde_json::Value> {
    let imported = state.db.import_v1(&uid, body).map_err(|e| {
        error!("import_v1: {e}");
        api_err(StatusCode::INTERNAL_SERVER_ERROR, "erreur lors de l'import")
    })?;
    Ok(Json(serde_json::json!({ "imported": imported })))
}

async fn export_data(
    State(state): State<Arc<AppState>>,
    AuthUser(uid): AuthUser,
) -> ApiResult<serde_json::Value> {
    state
        .db
        .export_user_data(&uid)
        .map(Json)
        .map_err(|_| api_err(StatusCode::INTERNAL_SERVER_ERROR, "erreur serveur"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tempfile::tempdir;
    use tower::ServiceExt;

    fn test_app() -> Router {
        let dir = tempdir().unwrap();
        let cfg = Config {
            addr: "127.0.0.1:0".into(),
            data_dir: dir.keep(),
            google_client_id: String::new(),
            google_client_secret: String::new(),
            google_redirect_url: "http://localhost:8090/auth/google/callback".into(),
            allowed_emails: String::new(),
            session_secret: "test-secret-key-at-least-32-bytes!".into(),
        };
        let db = Arc::new(Database::open_in_memory().unwrap());
        let state = AppState::with_db(cfg, db);
        build_router(state)
    }

    #[tokio::test]
    async fn local_search_never_502() {
        let app = test_app();
        let resp = app
            .oneshot(
                Request::builder()
                    .uri("/api/foods/search?q=poulet&off=0")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["offStatus"], "local");
        assert!(!json["results"].as_array().unwrap().is_empty());
    }

    #[tokio::test]
    async fn full_entry_lifecycle_via_http() {
        let app = test_app();
        // Add entry
        let payload = serde_json::json!({
            "date": "2026-12-16",
            "meal": "lunch",
            "name": "Blanc de poulet",
            "grams": 150,
            "kcal100g": 150,
            "protein100g": 31,
            "carbs100g": 0,
            "fat100g": 3
        });
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/entries")
                    .header("content-type", "application/json")
                    .body(Body::from(payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let created: serde_json::Value =
            serde_json::from_slice(&resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
        let id = created["id"].as_str().unwrap().to_string();
        assert_eq!(created["kcal"], 225.0);

        // Fetch day
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/day/2026-12-16")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let day: serde_json::Value =
            serde_json::from_slice(&resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
        assert_eq!(day["entries"].as_array().unwrap().len(), 1);

        // Patch grams
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PATCH")
                    .uri(format!("/api/entries/{id}"))
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"grams":200}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let patched: serde_json::Value =
            serde_json::from_slice(&resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
        assert_eq!(patched["kcal"], 300.0);

        // Delete
        let resp = app
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/entries/{id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }
}
