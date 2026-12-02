use axum::{
    Json,
    extract::{Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{Row, SqlitePool};
use std::{
    str::FromStr,
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

const SESSION_COOKIE: &str = "threater_session";
const SESSION_TTL_SECONDS: i64 = 30 * 24 * 60 * 60;

#[derive(Clone)]
pub struct AccountState {
    pub pool: SqlitePool,
    pub development_auth: bool,
    pub secure_cookies: bool,
}

#[derive(Debug, Serialize)]
pub struct AccountProfile {
    pub user_id: String,
    pub username: Option<String>,
    pub display_name: String,
    pub avatar_color: String,
    pub profile_complete: bool,
    pub is_development_session: bool,
    pub google_client_id: Option<String>,
}

#[derive(Deserialize)]
pub struct ProfileUpdate {
    username: String,
    display_name: String,
    avatar_color: String,
}

#[derive(Deserialize)]
pub struct UsernameQuery {
    username: String,
}

#[derive(Serialize)]
pub struct UsernameAvailability {
    available: bool,
    valid: bool,
    message: Option<&'static str>,
}

#[derive(Serialize)]
struct ApiErrorBody {
    error: String,
}

pub struct ApiError {
    status: StatusCode,
    message: &'static str,
}

impl ApiError {
    fn new(status: StatusCode, message: &'static str) -> Self {
        Self { status, message }
    }

    fn internal(error: sqlx::Error) -> Self {
        tracing::error!(%error, "account database operation failed");
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Account service is unavailable",
        )
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(ApiErrorBody {
                error: self.message.to_owned(),
            }),
        )
            .into_response()
    }
}

#[derive(Clone)]
struct SessionUser {
    user_id: String,
    development_session: bool,
}

pub fn router() -> axum::Router<AccountState> {
    axum::Router::new()
        .route("/api/account/bootstrap", get(bootstrap))
        .route(
            "/api/account/username-availability",
            get(username_availability),
        )
        .route("/api/account/profile", put(update_profile))
        .route("/api/account/google-login", post(google_login))
        .route("/api/account/nexus-login", post(nexus_login))
}

fn unix_time() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn token_hash(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

fn cookie_token(headers: &HeaderMap) -> Option<String> {
    headers
        .get(header::COOKIE)?
        .to_str()
        .ok()?
        .split(';')
        .map(str::trim)
        .find_map(|cookie| {
            let (name, value) = cookie.split_once('=')?;
            (name == SESSION_COOKIE && Uuid::parse_str(value).is_ok()).then(|| value.to_owned())
        })
}

async fn find_session(pool: &SqlitePool, token: &str) -> Result<Option<SessionUser>, sqlx::Error> {
    let row = sqlx::query(
        "SELECT user_id, auth_method FROM sessions WHERE token_hash = ? AND expires_at > ?",
    )
    .bind(token_hash(token))
    .bind(unix_time())
    .fetch_optional(pool)
    .await?;

    Ok(row.map(|row| SessionUser {
        user_id: row.get("user_id"),
        development_session: row.get::<String, _>("auth_method") == "development",
    }))
}

async fn create_development_session(
    pool: &SqlitePool,
) -> Result<(String, SessionUser), sqlx::Error> {
    let user_id = Uuid::new_v4().to_string();
    let token = Uuid::new_v4().to_string();
    let now = unix_time();
    let mut transaction = pool.begin().await?;
    sqlx::query("DELETE FROM sessions WHERE expires_at <= ?")
        .bind(now)
        .execute(&mut *transaction)
        .await?;
    sqlx::query(
        "INSERT INTO users (id, display_name, created_at, updated_at) VALUES (?, 'Guest', ?, ?)",
    )
    .bind(&user_id)
    .bind(now)
    .bind(now)
    .execute(&mut *transaction)
    .await?;
    sqlx::query(
        "INSERT INTO sessions (id, user_id, token_hash, expires_at, created_at) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(&user_id)
    .bind(token_hash(&token))
    .bind(now + SESSION_TTL_SECONDS)
    .bind(now)
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok((
        token,
        SessionUser {
            user_id,
            development_session: true,
        },
    ))
}

async fn load_profile(pool: &SqlitePool, user: SessionUser) -> Result<AccountProfile, sqlx::Error> {
    let row = sqlx::query("SELECT username, display_name, avatar_color FROM users WHERE id = ?")
        .bind(&user.user_id)
        .fetch_one(pool)
        .await?;
    let username: Option<String> = row.get("username");
    let display_name: String = row.get("display_name");
    let avatar_color: String = row.get("avatar_color");
    let google_client_id = std::env::var("GOOGLE_CLIENT_ID")
        .ok()
        .filter(|id| !id.trim().is_empty());
    Ok(AccountProfile {
        user_id: user.user_id,
        profile_complete: username.is_some(),
        username,
        display_name,
        avatar_color,
        is_development_session: user.development_session,
        google_client_id,
    })
}

async fn bootstrap(
    State(state): State<AccountState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let token = cookie_token(&headers);
    let existing = match token.as_deref() {
        Some(token) => find_session(&state.pool, token)
            .await
            .map_err(ApiError::internal)?,
        None => None,
    };

    let (profile, new_token) = match existing {
        Some(user) if user.development_session && !state.development_auth => {
            return Err(ApiError::new(
                StatusCode::UNAUTHORIZED,
                "Development sign-in is disabled",
            ));
        }
        Some(user) => (
            load_profile(&state.pool, user)
                .await
                .map_err(ApiError::internal)?,
            None,
        ),
        None if state.development_auth => {
            let (token, user) = create_development_session(&state.pool)
                .await
                .map_err(ApiError::internal)?;
            (
                load_profile(&state.pool, user)
                    .await
                    .map_err(ApiError::internal)?,
                Some(token),
            )
        }
        None => {
            return Err(ApiError::new(
                StatusCode::UNAUTHORIZED,
                "Sign-in is required",
            ));
        }
    };

    let mut response = Json(profile).into_response();
    if let Some(token) = new_token {
        let secure = if state.secure_cookies { "; Secure" } else { "" };
        let cookie = format!(
            "{SESSION_COOKIE}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={SESSION_TTL_SECONDS}{secure}"
        );
        response.headers_mut().insert(
            header::SET_COOKIE,
            HeaderValue::from_str(&cookie).map_err(|_| {
                ApiError::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not create session",
                )
            })?,
        );
    }
    Ok(response)
}

fn normalize_username(username: &str) -> Result<(String, String), &'static str> {
    let username = username.trim();
    let valid = (3..=20).contains(&username.len())
        && username
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
    if !valid {
        return Err("Use 3–20 letters, numbers, or underscores");
    }
    Ok((username.to_owned(), username.to_ascii_lowercase()))
}

async fn username_availability(
    State(state): State<AccountState>,
    Query(query): Query<UsernameQuery>,
) -> Result<Json<UsernameAvailability>, ApiError> {
    let normalized = match normalize_username(&query.username) {
        Ok((_, normalized)) => normalized,
        Err(message) => {
            return Ok(Json(UsernameAvailability {
                available: false,
                valid: false,
                message: Some(message),
            }));
        }
    };
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE normalized_username = ?)")
            .bind(normalized)
            .fetch_one(&state.pool)
            .await
            .map_err(ApiError::internal)?;
    Ok(Json(UsernameAvailability {
        available: !exists,
        valid: true,
        message: if exists {
            Some("That username is already taken")
        } else {
            None
        },
    }))
}

async fn require_session(
    state: &AccountState,
    headers: &HeaderMap,
) -> Result<SessionUser, ApiError> {
    let token = cookie_token(headers).ok_or_else(|| {
        ApiError::new(
            StatusCode::UNAUTHORIZED,
            "A development session is required",
        )
    })?;
    let session = find_session(&state.pool, &token)
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(|| {
            ApiError::new(
                StatusCode::UNAUTHORIZED,
                "Session expired; reload to continue",
            )
        })?;
    if session.development_session && !state.development_auth {
        return Err(ApiError::new(
            StatusCode::UNAUTHORIZED,
            "Development sign-in is disabled",
        ));
    }
    Ok(session)
}

pub async fn profile_for_socket(
    state: &AccountState,
    headers: &HeaderMap,
) -> Result<AccountProfile, ApiError> {
    let session = require_session(state, headers).await?;
    let profile = load_profile(&state.pool, session)
        .await
        .map_err(ApiError::internal)?;
    if !profile.profile_complete {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "Complete your profile before joining a room",
        ));
    }
    Ok(profile)
}

fn reject_cross_site_request(headers: &HeaderMap) -> Result<(), ApiError> {
    if headers
        .get("sec-fetch-site")
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.eq_ignore_ascii_case("cross-site"))
    {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "Cross-site profile updates are not allowed",
        ));
    }
    Ok(())
}

async fn update_profile(
    State(state): State<AccountState>,
    headers: HeaderMap,
    Json(payload): Json<ProfileUpdate>,
) -> Result<Json<AccountProfile>, ApiError> {
    reject_cross_site_request(&headers)?;
    let session = require_session(&state, &headers).await?;
    let (username, normalized_username) = normalize_username(&payload.username)
        .map_err(|_| ApiError::new(StatusCode::BAD_REQUEST, "Username format is invalid"))?;
    let display_name = payload.display_name.trim();
    if display_name.is_empty()
        || display_name.chars().count() > 32
        || display_name.chars().any(char::is_control)
    {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "Display name must be 1–32 printable characters",
        ));
    }
    let avatar_color = payload.avatar_color.trim();
    if avatar_color.len() != 7
        || !avatar_color.starts_with('#')
        || !avatar_color[1..]
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
    {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "Avatar color must be a hex color",
        ));
    }
    let now = unix_time();
    let result = sqlx::query(
        "UPDATE users SET username = ?, normalized_username = ?, display_name = ?, avatar_color = ?, updated_at = ? WHERE id = ?",
    )
    .bind(username)
    .bind(normalized_username)
    .bind(display_name)
    .bind(avatar_color.to_ascii_lowercase())
    .bind(now)
    .bind(&session.user_id)
    .execute(&state.pool)
    .await;
    match result {
        Ok(result) if result.rows_affected() == 1 => {}
        Ok(_) => {
            return Err(ApiError::new(
                StatusCode::NOT_FOUND,
                "Profile does not exist",
            ));
        }
        Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
            return Err(ApiError::new(
                StatusCode::CONFLICT,
                "That username is already taken",
            ));
        }
        Err(error) => return Err(ApiError::internal(error)),
    }
    Ok(Json(
        load_profile(&state.pool, session)
            .await
            .map_err(ApiError::internal)?,
    ))
}

#[derive(Deserialize)]
pub struct GoogleLoginRequest {
    credential: String,
}

#[derive(Deserialize)]
struct GoogleTokenInfo {
    sub: Option<String>,
    email: Option<String>,
    name: Option<String>,
    aud: Option<String>,
}

#[derive(Deserialize)]
pub struct NexusLoginRequest {
    token: String,
}

#[derive(Deserialize)]
struct NexusMeResponse {
    success: bool,
    user: Option<NexusUserInfo>,
}

#[derive(Deserialize)]
struct NexusUserInfo {
    id: String,
    email: String,
    username: Option<String>,
    full_name: String,
}

async fn upsert_oauth_user(
    pool: &SqlitePool,
    provider: &str,
    subject: &str,
    display_name: &str,
    avatar_color: &str,
    preferred_username: Option<&str>,
) -> Result<String, ApiError> {
    let existing_identity = sqlx::query(
        "SELECT user_id FROM auth_identities WHERE provider = ? AND provider_subject = ?",
    )
    .bind(provider)
    .bind(subject)
    .fetch_optional(pool)
    .await
    .map_err(ApiError::internal)?;

    if let Some(row) = existing_identity {
        return Ok(row.get::<String, _>("user_id"));
    }

    let now = unix_time();
    let new_user_id = Uuid::new_v4().to_string();
    let identity_id = Uuid::new_v4().to_string();

    let validated_username = if let Some(raw) = preferred_username {
        if let Ok((username, normalized)) = normalize_username(raw) {
            let taken = sqlx::query("SELECT 1 FROM users WHERE normalized_username = ? LIMIT 1")
                .bind(&normalized)
                .fetch_optional(pool)
                .await
                .map_err(ApiError::internal)?
                .is_some();
            if taken {
                None
            } else {
                Some((username, normalized))
            }
        } else {
            None
        }
    } else {
        None
    };

    let mut tx = pool.begin().await.map_err(ApiError::internal)?;

    match validated_username {
        Some((username, normalized)) => {
            sqlx::query(
                "INSERT INTO users (id, username, normalized_username, display_name, avatar_color, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&new_user_id)
            .bind(&username)
            .bind(&normalized)
            .bind(display_name)
            .bind(avatar_color)
            .bind(now)
            .bind(now)
            .execute(&mut *tx)
            .await
            .map_err(ApiError::internal)?;
        }
        None => {
            sqlx::query(
                "INSERT INTO users (id, display_name, avatar_color, created_at, updated_at) VALUES (?, ?, ?, ?, ?)",
            )
            .bind(&new_user_id)
            .bind(display_name)
            .bind(avatar_color)
            .bind(now)
            .bind(now)
            .execute(&mut *tx)
            .await
            .map_err(ApiError::internal)?;
        }
    }

    sqlx::query(
        "INSERT INTO auth_identities (id, user_id, provider, provider_subject, created_at) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(&identity_id)
    .bind(&new_user_id)
    .bind(provider)
    .bind(subject)
    .bind(now)
    .execute(&mut *tx)
    .await
    .map_err(ApiError::internal)?;

    tx.commit().await.map_err(ApiError::internal)?;
    Ok(new_user_id)
}

async fn issue_oauth_session_response(
    state: &AccountState,
    user_id: String,
) -> Result<Response, ApiError> {
    let now = unix_time();
    let token = Uuid::new_v4().to_string();
    let session_id = Uuid::new_v4().to_string();
    let expires_at = now + SESSION_TTL_SECONDS;

    sqlx::query(
        "INSERT INTO sessions (id, user_id, token_hash, auth_method, expires_at, created_at) VALUES (?, ?, ?, 'oauth', ?, ?)",
    )
    .bind(&session_id)
    .bind(&user_id)
    .bind(token_hash(&token))
    .bind(expires_at)
    .bind(now)
    .execute(&state.pool)
    .await
    .map_err(ApiError::internal)?;

    let session_user = SessionUser {
        user_id,
        development_session: false,
    };

    let profile = load_profile(&state.pool, session_user)
        .await
        .map_err(ApiError::internal)?;

    let mut response = Json(profile).into_response();
    let secure = if state.secure_cookies { "; Secure" } else { "" };
    let cookie_val = format!(
        "{SESSION_COOKIE}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={SESSION_TTL_SECONDS}{secure}"
    );

    if let Ok(header_val) = HeaderValue::from_str(&cookie_val) {
        response
            .headers_mut()
            .insert(header::SET_COOKIE, header_val);
    }

    Ok(response)
}

async fn nexus_login(
    State(state): State<AccountState>,
    Json(payload): Json<NexusLoginRequest>,
) -> Result<Response, ApiError> {
    let raw_token = payload.token.trim();
    if raw_token.is_empty() {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "Nexus auth token is required",
        ));
    }

    let nexus_base = std::env::var("NEXUS_AUTH_URL")
        .ok()
        .map(|s| s.trim().trim_end_matches('/').to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "https://faizal.uk".to_owned());

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|_| {
            ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Failed to initialize HTTP client",
            )
        })?;

    let res = client
        .get(format!("{nexus_base}/api/auth/me"))
        .bearer_auth(raw_token)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(%e, "Failed to reach Nexus Central Auth");
            ApiError::new(
                StatusCode::BAD_GATEWAY,
                "Nexus Central Auth service unreachable",
            )
        })?;

    if !res.status().is_success() {
        return Err(ApiError::new(
            StatusCode::UNAUTHORIZED,
            "Invalid or expired Nexus session",
        ));
    }

    let me: NexusMeResponse = res.json().await.map_err(|e| {
        tracing::error!(%e, "Failed to parse Nexus /api/auth/me response");
        ApiError::new(
            StatusCode::BAD_GATEWAY,
            "Invalid response from Nexus Central Auth",
        )
    })?;

    let nexus_user = match me.user {
        Some(u) if me.success && !u.id.trim().is_empty() => u,
        _ => {
            return Err(ApiError::new(
                StatusCode::UNAUTHORIZED,
                "Nexus Central Auth did not return a valid user",
            ));
        }
    };

    let display_name = if nexus_user.full_name.trim().is_empty() {
        nexus_user.email.trim().to_owned()
    } else {
        nexus_user.full_name.trim().to_owned()
    };

    let user_id = upsert_oauth_user(
        &state.pool,
        "nexus",
        nexus_user.id.trim(),
        &display_name,
        "#89ff00",
        nexus_user.username.as_deref(),
    )
    .await?;

    issue_oauth_session_response(&state, user_id).await
}

async fn google_login(
    State(state): State<AccountState>,
    Json(payload): Json<GoogleLoginRequest>,
) -> Result<Response, ApiError> {
    let client = reqwest::Client::new();
    let res = client
        .get("https://oauth2.googleapis.com/tokeninfo")
        .query(&[("id_token", &payload.credential)])
        .send()
        .await
        .map_err(|e| {
            tracing::error!(%e, "Failed to call Google tokeninfo endpoint");
            ApiError::new(
                StatusCode::BAD_GATEWAY,
                "Google authentication service unreachable",
            )
        })?;

    if !res.status().is_success() {
        return Err(ApiError::new(
            StatusCode::UNAUTHORIZED,
            "Invalid Google authentication token",
        ));
    }

    let token_info: GoogleTokenInfo = res.json().await.map_err(|e| {
        tracing::error!(%e, "Failed to parse Google tokeninfo response");
        ApiError::new(
            StatusCode::BAD_GATEWAY,
            "Invalid response from Google tokeninfo",
        )
    })?;

    let sub = match token_info.sub {
        Some(s) if !s.trim().is_empty() => s,
        _ => {
            return Err(ApiError::new(
                StatusCode::UNAUTHORIZED,
                "Missing Google subject identifier",
            ));
        }
    };

    let configured_client_id = match std::env::var("GOOGLE_CLIENT_ID") {
        Ok(id) if !id.trim().is_empty() => id,
        _ => {
            tracing::error!("GOOGLE_CLIENT_ID is not configured in environment");
            return Err(ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Google sign-in is not configured on this server",
            ));
        }
    };
    if let Some(aud) = token_info.aud {
        if aud != configured_client_id {
            tracing::warn!(%aud, %configured_client_id, "Google token audience mismatch");
            return Err(ApiError::new(
                StatusCode::UNAUTHORIZED,
                "Google Client ID mismatch",
            ));
        }
    }

    let display_name = token_info.name.unwrap_or_else(|| {
        token_info
            .email
            .clone()
            .unwrap_or_else(|| "Cinema Guest".to_string())
    });

    let user_id =
        upsert_oauth_user(&state.pool, "google", &sub, &display_name, "#4285F4", None).await?;

    issue_oauth_session_response(&state, user_id).await
}

pub fn cookie_secure_from_env() -> bool {
    std::env::var("THREATER_COOKIE_SECURE")
        .map(|value| value.eq_ignore_ascii_case("true"))
        .unwrap_or(!cfg!(debug_assertions))
}

pub fn configured_development_auth() -> bool {
    std::env::var("THREATER_DEV_AUTH")
        .map(|value| value.eq_ignore_ascii_case("true"))
        .unwrap_or(cfg!(debug_assertions))
}

pub async fn connect_database(
    database_url: &str,
) -> Result<SqlitePool, Box<dyn std::error::Error + Send + Sync>> {
    let options = sqlx::sqlite::SqliteConnectOptions::from_str(database_url)?
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal);
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}

#[cfg(test)]
mod tests {
    use super::normalize_username;

    #[test]
    fn usernames_are_ascii_and_normalized_case_insensitively() {
        assert_eq!(
            normalize_username("CinemaFan_7"),
            Ok(("CinemaFan_7".to_owned(), "cinemafan_7".to_owned()))
        );
        assert!(normalize_username("ab").is_err());
        assert!(normalize_username("name-with-dashes").is_err());
        assert!(normalize_username("café").is_err());
    }
}
