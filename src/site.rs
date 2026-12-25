//! HTTP site: public article API, accounts, comments, links, guestbook and the
//! built front end. Uses its own schema and session cookies.
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path as RoutePath, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use serde::{Deserialize, Serialize};
use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
};
use tokio::sync::Semaphore;
use tower_http::{
    compression::CompressionLayer,
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};

use crate::{articles, auth, error::ApiError};

const SESSION_COOKIE: &str = "blog_session";
const SESSION_SECONDS: i64 = 7 * 86400;
const AUTO_SYNC_KEY: &str = "blog_auto_sync_result";

#[derive(Serialize, Deserialize)]
struct AutoSyncResult {
    finished_at: i64,
    succeeded: bool,
}

fn next_article_sync(now: chrono::DateTime<chrono::Utc>) -> chrono::DateTime<chrono::Utc> {
    // 03:00 Asia/Shanghai is 19:00 UTC on the previous calendar day.
    let today = now.date_naive().and_hms_opt(19, 0, 0).unwrap().and_utc();
    if now < today {
        today
    } else {
        today + chrono::Days::new(1)
    }
}

pub async fn run_article_schedule(db: SqlitePool) {
    let mut next = next_article_sync(chrono::Utc::now());
    tracing::info!(next_sync = %next.to_rfc3339(), "daily blog sync enabled");
    loop {
        let now = chrono::Utc::now();
        if now < next {
            // Recheck wall time periodically in case the system clock steps.
            let delay = (next - now).to_std().unwrap_or_default();
            tokio::time::sleep(delay.min(std::time::Duration::from_secs(60))).await;
            continue;
        }
        let result = match articles::sync(&db).await {
            // A manual sync taking place at the scheduled instant gets priority.
            Err(ApiError::Conflict(_)) => {
                tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                continue;
            }
            result => result,
        };
        let finished = chrono::Utc::now();
        let status = AutoSyncResult {
            finished_at: finished.timestamp(),
            succeeded: result.is_ok(),
        };
        if let Err(error) = &result {
            tracing::warn!(?error, "scheduled blog sync failed");
        } else {
            tracing::info!("scheduled blog sync finished");
        }
        let saved = serde_json::to_string(&status).expect("serializable sync status");
        if let Err(error) = crate::settings::set_setting(&db, AUTO_SYNC_KEY, &saved).await {
            tracing::warn!(%error, "could not record scheduled blog sync status");
        }
        next = next_article_sync(finished.max(next));
    }
}

pub async fn connect(path: &Path) -> anyhow::Result<SqlitePool> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    let pool = SqlitePoolOptions::new()
        .connect_with(
            SqliteConnectOptions::new()
                .filename(path)
                .create_if_missing(true)
                .foreign_keys(true)
                .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
                .synchronous(sqlx::sqlite::SqliteSynchronous::Normal)
                .busy_timeout(std::time::Duration::from_secs(5)),
        )
        .await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}

#[derive(Clone)]
struct BlogState {
    db: SqlitePool,
    secure_cookie: bool,
    password_workers: Arc<Semaphore>,
}

pub fn router(db: SqlitePool, web: PathBuf, secure_cookie: bool) -> Router {
    let state = BlogState {
        db,
        secure_cookie,
        password_workers: Arc::new(Semaphore::new(4)),
    };
    let api = Router::new()
        .route("/register", axum::routing::post(register))
        .route("/login", axum::routing::post(login))
        .route("/logout", axum::routing::post(logout))
        .route("/me", get(me))
        .route("/posts", get(posts))
        .route("/posts/{slug}", get(post))
        .route("/posts/{slug}/comments", get(comments).post(comment))
        .route("/timeline", get(timeline))
        .route("/search-index", get(search))
        .route("/links", get(links).post(apply_link))
        .route("/guestbook", get(guestbook).post(write_guestbook))
        .route(
            "/manage/guestbook/{id}/delete",
            axum::routing::post(delete_guestbook),
        )
        .route("/manage/pending", get(pending))
        .route("/manage/moderate", axum::routing::post(moderate_submission))
        .route("/manage/articles", get(article_status).post(sync_articles))
        .route("/theme", get(site_theme))
        .route("/theme/wallpaper", get(site_wallpaper))
        .route("/manage/theme/reset", axum::routing::post(reset_site_theme))
        .layer(DefaultBodyLimit::max(16 * 1024))
        // Registered after the 16 KiB default so the wallpaper keeps its own limit.
        .route(
            "/manage/theme",
            axum::routing::post(save_site_theme).layer(DefaultBodyLimit::max(12 * 1024 * 1024)),
        )
        .layer(axum::middleware::from_fn(
            |request: axum::extract::Request, next: axum::middleware::Next| async move {
                if request.method() == axum::http::Method::POST
                    && request
                        .headers()
                        .get("sec-fetch-site")
                        .is_some_and(|site| site != "same-origin")
                {
                    return StatusCode::FORBIDDEN.into_response();
                }
                let mut response = next.run(request).await;
                // Handlers may opt into caching (the versioned wallpaper).
                response
                    .headers_mut()
                    .entry(header::CACHE_CONTROL)
                    .or_insert("no-store".parse().unwrap());
                response
            },
        ))
        .with_state(state);
    let index = || ServeFile::new(web.join("index.html"));
    // The HTML shell names the current hashed assets: caches (including the
    // CDN in front of the site) must revalidate it on every request.
    let pages = Router::new()
        .route_service("/", index())
        .route_service("/login", index())
        .route_service("/register", index())
        .route_service("/links", index())
        .route_service("/guestbook", index())
        .route_service("/manage", index())
        .layer(axum::middleware::map_response(cache_control("no-cache")));
    // Content-hashed file names never change meaning.
    let assets = Router::new()
        .nest_service("/assets", ServeDir::new(web.join("assets")))
        .layer(axum::middleware::map_response(cache_control(
            "public, max-age=31536000, immutable",
        )));
    Router::new()
        .nest("/api/blog", api)
        .merge(pages)
        .merge(assets)
        .nest_service("/fonts", ServeDir::new(web.join("fonts")))
        .route_service("/favicon.ico", ServeFile::new(web.join("favicon.ico")))
        .route_service(
            "/apple-touch-icon.png",
            ServeFile::new(web.join("apple-touch-icon.png")),
        )
        .route_service("/icons.svg", ServeFile::new(web.join("icons.svg")))
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
        .layer(axum::middleware::from_fn(
            |request: axum::extract::Request, next: axum::middleware::Next| async move {
                let mut response = next.run(request).await;
                response
                    .headers_mut()
                    .insert(header::X_CONTENT_TYPE_OPTIONS, "nosniff".parse().unwrap());
                response
                    .headers_mut()
                    .insert(header::X_FRAME_OPTIONS, "DENY".parse().unwrap());
                response
            },
        ))
}

fn cache_control(value: &'static str) -> impl Fn(Response) -> std::future::Ready<Response> + Clone {
    move |mut response: Response| {
        if response.status().is_success() || response.status() == StatusCode::NOT_MODIFIED {
            response.headers_mut().insert(
                header::CACHE_CONTROL,
                header::HeaderValue::from_static(value),
            );
        }
        std::future::ready(response)
    }
}

async fn posts(State(s): State<BlogState>) -> Result<impl IntoResponse, ApiError> {
    let (posts, revision) = articles::listing(&s.db).await?;
    Ok(([("x-blog-revision", revision)], Json(posts)))
}

async fn post(
    State(s): State<BlogState>,
    RoutePath(slug): RoutePath<String>,
) -> Result<Json<articles::PostDto>, ApiError> {
    articles::get_post(&s.db, &slug)
        .await?
        .map(Json)
        .ok_or_else(|| ApiError::NotFound("文章不存在".into()))
}

async fn timeline(
    State(s): State<BlogState>,
    Query(query): Query<articles::TimelineQuery>,
) -> Result<Json<articles::TimelinePage>, ApiError> {
    Ok(Json(articles::timeline(&s.db, query).await?))
}

async fn search(State(s): State<BlogState>) -> Result<Json<articles::SearchIndex>, ApiError> {
    Ok(Json(articles::search_index(&s.db).await?))
}

#[derive(Deserialize)]
struct Credentials {
    username: String,
    password: String,
}

#[derive(Deserialize)]
struct Registration {
    username: String,
    password: String,
    confirm_password: String,
}

#[derive(Serialize, sqlx::FromRow)]
struct Account {
    #[serde(skip)]
    id: i64,
    username: String,
    is_admin: bool,
}

fn cookie(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::COOKIE)?
        .to_str()
        .ok()?
        .split(';')
        .filter_map(|part| part.trim().split_once('='))
        .find_map(|(name, token)| (name == SESSION_COOKIE && token.len() == 64).then_some(token))
}

async fn account(s: &BlogState, headers: &HeaderMap) -> Result<Option<Account>, ApiError> {
    let Some(token) = cookie(headers) else {
        return Ok(None);
    };
    Ok(sqlx::query_as(
        "SELECT u.id,u.username,u.is_admin FROM blog_sessions s JOIN blog_users u ON u.id=s.user_id WHERE s.token_hash=? AND s.expires_at>unixepoch()"
    ).bind(auth::hash_token(token)).fetch_optional(&s.db).await?)
}

fn unauthorized() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(serde_json::json!({"message":"请登录后继续"})),
    )
        .into_response()
}

async fn register(
    State(s): State<BlogState>,
    Json(body): Json<Registration>,
) -> Result<StatusCode, ApiError> {
    if !valid_username(&body.username) {
        return Err(ApiError::bad_request(
            "用户名须为 3–32 个字母、数字或下划线",
        ));
    }
    if !(8..=72).contains(&body.password.len()) || body.password != body.confirm_password {
        return Err(ApiError::bad_request("密码须为 8–72 字节，且两次输入一致"));
    }
    let worker = s
        .password_workers
        .clone()
        .try_acquire_owned()
        .map_err(|_| ApiError::bad_request("请求过多，请稍后再试"))?;
    let hash = tokio::task::spawn_blocking(move || {
        let _worker = worker;
        auth::hash_password(&body.password)
    })
    .await
    .map_err(anyhow::Error::from)??;
    let inserted = sqlx::query("INSERT INTO blog_users(username,password_hash) VALUES(?,?) ON CONFLICT(username) DO NOTHING")
        .bind(body.username).bind(hash).execute(&s.db).await?.rows_affected();
    if inserted == 0 {
        return Err(ApiError::conflict("用户名已存在"));
    }
    Ok(StatusCode::CREATED)
}

fn valid_username(username: &str) -> bool {
    (3..=32).contains(&username.len())
        && username
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Provision an administrator locally without elevating an existing reader.
pub async fn set_admin(db: &SqlitePool, username: &str, password: String) -> anyhow::Result<()> {
    anyhow::ensure!(valid_username(username), "管理员用户名无效");
    anyhow::ensure!((8..=72).contains(&password.len()), "密码须为 8–72 字节");
    let hash = tokio::task::spawn_blocking(move || auth::hash_password(&password)).await??;
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let id: Option<i64> = sqlx::query_scalar(
        "INSERT INTO blog_users(username,password_hash,is_admin) VALUES(?,?,1)
         ON CONFLICT(username) DO UPDATE SET password_hash=excluded.password_hash
         WHERE blog_users.is_admin=1 RETURNING id",
    )
    .bind(username)
    .bind(hash)
    .fetch_optional(&mut *tx)
    .await?;
    let id = id.ok_or_else(|| anyhow::anyhow!("该用户名已被普通博客账号使用"))?;
    sqlx::query("DELETE FROM blog_sessions WHERE user_id=?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

async fn login(
    State(s): State<BlogState>,
    headers: HeaderMap,
    Json(body): Json<Credentials>,
) -> Result<Response, ApiError> {
    if !(3..=32).contains(&body.username.len()) || !(8..=72).contains(&body.password.len()) {
        return Ok(unauthorized());
    }
    let found: Option<(i64, String, String, bool)> = sqlx::query_as(
        "SELECT id,username,password_hash,is_admin FROM blog_users WHERE username=?",
    )
    .bind(body.username)
    .fetch_optional(&s.db)
    .await?;
    let worker = s
        .password_workers
        .clone()
        .try_acquire_owned()
        .map_err(|_| ApiError::bad_request("请求过多，请稍后再试"))?;
    let verified = tokio::task::spawn_blocking(move || {
        let _worker = worker;
        match found {
            Some((id, username, hash, is_admin))
                if auth::verify_password(&body.password, &hash) =>
            {
                Some(Account {
                    id,
                    username,
                    is_admin,
                })
            }
            None => {
                let _ = auth::hash_password(&body.password);
                None
            }
            _ => None,
        }
    })
    .await
    .map_err(anyhow::Error::from)?;
    let Some(user) = verified else {
        return Ok(unauthorized());
    };
    let token = auth::generate_token()?;
    let mut tx = s.db.begin_with("BEGIN IMMEDIATE").await?;
    sqlx::query("DELETE FROM blog_sessions WHERE expires_at<=unixepoch() OR token_hash=?")
        .bind(cookie(&headers).map(auth::hash_token))
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO blog_sessions VALUES(?,?,unixepoch()+?)")
        .bind(auth::hash_token(&token))
        .bind(user.id)
        .bind(SESSION_SECONDS)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok((
        [(
            header::SET_COOKIE,
            session_cookie(&s, &token, SESSION_SECONDS),
        )],
        Json(user),
    )
        .into_response())
}

fn session_cookie(s: &BlogState, token: &str, age: i64) -> String {
    let secure = if s.secure_cookie { "; Secure" } else { "" };
    format!(
        "{SESSION_COOKIE}={token}; Path=/api/blog; HttpOnly; SameSite=Strict; Max-Age={age}{secure}"
    )
}

async fn me(
    State(s): State<BlogState>,
    headers: HeaderMap,
) -> Result<Json<Option<Account>>, ApiError> {
    Ok(Json(account(&s, &headers).await?))
}

async fn logout(
    State(s): State<BlogState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    if let Some(token) = cookie(&headers) {
        sqlx::query("DELETE FROM blog_sessions WHERE token_hash=?")
            .bind(auth::hash_token(token))
            .execute(&s.db)
            .await?;
    }
    Ok((
        StatusCode::NO_CONTENT,
        [(header::SET_COOKIE, session_cookie(&s, "", 0))],
    ))
}

#[derive(Serialize, sqlx::FromRow)]
struct Comment {
    id: i64,
    username: String,
    body: String,
    created_at: i64,
}

#[derive(Deserialize)]
struct CommentBody {
    body: String,
}

#[derive(Deserialize)]
struct CommentPage {
    before: Option<i64>,
}

async fn comments(
    State(s): State<BlogState>,
    RoutePath(slug): RoutePath<String>,
    Query(page): Query<CommentPage>,
) -> Result<Json<Vec<Comment>>, ApiError> {
    Ok(Json(sqlx::query_as(
        "SELECT c.id,u.username,c.body,c.created_at FROM blog_comments c JOIN blog_users u ON u.id=c.user_id
         WHERE c.slug=? AND c.status='approved' AND c.id<? ORDER BY c.id DESC LIMIT 100"
    ).bind(slug).bind(page.before.unwrap_or(i64::MAX)).fetch_all(&s.db).await?))
}

async fn comment(
    State(s): State<BlogState>,
    RoutePath(slug): RoutePath<String>,
    headers: HeaderMap,
    Json(body): Json<CommentBody>,
) -> Result<Response, ApiError> {
    let Some(user) = account(&s, &headers).await? else {
        return Ok(unauthorized());
    };
    let text = body.body.trim();
    if text.is_empty() || text.chars().count() > 2000 {
        return Err(ApiError::bad_request("请输入 1–2000 字的评论"));
    }
    if articles::get_post(&s.db, &slug).await?.is_none() {
        return Err(ApiError::NotFound("文章不存在".into()));
    }
    let written = sqlx::query("INSERT INTO blog_comments(slug,user_id,body) SELECT ?,?,?
        WHERE NOT EXISTS(SELECT 1 FROM blog_comments WHERE user_id=? AND created_at>unixepoch()-30)")
        .bind(slug).bind(user.id).bind(text).bind(user.id).execute(&s.db).await?.rows_affected();
    if written == 0 {
        return Err(ApiError::bad_request("请等待 30 秒后再发表评论"));
    }
    Ok(StatusCode::CREATED.into_response())
}

#[derive(Serialize, sqlx::FromRow)]
struct Link {
    id: i64,
    title: String,
    url: String,
    description: String,
}

#[derive(Deserialize)]
struct LinkApplication {
    title: String,
    url: String,
    description: String,
}

async fn links(State(s): State<BlogState>) -> Result<Json<Vec<Link>>, ApiError> {
    Ok(Json(
        sqlx::query_as(
            "SELECT id,title,url,description FROM blog_links WHERE status='approved' ORDER BY id",
        )
        .fetch_all(&s.db)
        .await?,
    ))
}

async fn apply_link(
    State(s): State<BlogState>,
    headers: HeaderMap,
    Json(body): Json<LinkApplication>,
) -> Result<Response, ApiError> {
    let Some(user) = account(&s, &headers).await? else {
        return Ok(unauthorized());
    };
    let (title, description) = (body.title.trim(), body.description.trim());
    if title.is_empty()
        || title.chars().count() > 80
        || description.chars().count() > 400
        || body.url.len() > 2048
    {
        return Err(ApiError::bad_request(
            "网站名称限 80 字，简介限 400 字，网址限 2048 字节",
        ));
    }
    let url = url::Url::parse(body.url.trim())
        .ok()
        .filter(|u| {
            matches!(u.scheme(), "http" | "https")
                && u.host().is_some()
                && u.username().is_empty()
                && u.password().is_none()
        })
        .ok_or_else(|| ApiError::bad_request("请输入有效的 HTTP 或 HTTPS 网站地址"))?;
    let written = sqlx::query("INSERT INTO blog_links(user_id,title,url,description) SELECT ?,?,?,?
        WHERE NOT EXISTS(SELECT 1 FROM blog_links WHERE user_id=? AND created_at>unixepoch()-300)
        ON CONFLICT(user_id,url) DO UPDATE SET title=excluded.title,description=excluded.description,
        created_at=excluded.created_at,status='pending' WHERE blog_links.status='rejected'")
        .bind(user.id).bind(title).bind(url.as_str()).bind(description).bind(user.id)
        .execute(&s.db).await?.rows_affected();
    if written == 0 {
        return Err(ApiError::conflict("申请已存在，或提交过于频繁"));
    }
    Ok(StatusCode::CREATED.into_response())
}

#[derive(Serialize, sqlx::FromRow)]
struct GuestbookEntry {
    id: i64,
    body: String,
    created_at: i64,
}

#[derive(Serialize)]
struct GuestbookPage {
    entries: Vec<GuestbookEntry>,
    next_before: Option<i64>,
}

async fn guestbook(
    State(s): State<BlogState>,
    Query(page): Query<CommentPage>,
) -> Result<Json<GuestbookPage>, ApiError> {
    let mut entries: Vec<GuestbookEntry> = sqlx::query_as(
        "SELECT id,body,created_at FROM blog_guestbook
         WHERE deleted_at IS NULL AND id<? ORDER BY id DESC LIMIT 31",
    )
    .bind(page.before.unwrap_or(i64::MAX))
    .fetch_all(&s.db)
    .await?;
    let next_before = if entries.len() > 30 {
        entries.truncate(30);
        entries.last().map(|entry| entry.id)
    } else {
        None
    };
    Ok(Json(GuestbookPage {
        entries,
        next_before,
    }))
}

async fn write_guestbook(
    State(s): State<BlogState>,
    Json(body): Json<CommentBody>,
) -> Result<Response, ApiError> {
    let text = body.body.trim();
    if !(1..=1000).contains(&text.chars().count())
        || text
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err(ApiError::bad_request("请输入 1–1000 字的有效留言"));
    }
    // Site-wide limits avoid storing account, cookie or network identifiers.
    // Check and write in a single statement so parallel submits share the caps.
    let entry: Option<GuestbookEntry> = sqlx::query_as(
        "INSERT INTO blog_guestbook(body) SELECT ?
         WHERE (SELECT COUNT(*) FROM blog_guestbook WHERE created_at>unixepoch()-60)<5
         AND (SELECT COUNT(*) FROM blog_guestbook WHERE created_at>unixepoch()-3600)<30
         AND NOT EXISTS(SELECT 1 FROM blog_guestbook WHERE deleted_at IS NULL AND created_at>unixepoch()-60 AND body=?)
         RETURNING id,body,created_at",
    )
    .bind(text)
    .bind(text)
    .fetch_optional(&s.db)
    .await?;
    Ok(match entry {
        Some(entry) => (StatusCode::CREATED, Json(entry)).into_response(),
        None => (
            StatusCode::TOO_MANY_REQUESTS,
            Json(serde_json::json!({"message":"请勿重复提交，留言繁忙时请稍后再试。"})),
        )
            .into_response(),
    })
}

async fn delete_guestbook(
    State(s): State<BlogState>,
    RoutePath(id): RoutePath<i64>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    if let Some(denied) = admin_denied(&s, &headers).await? {
        return Ok(denied);
    }
    // Clear the content but keep its ID and timestamp so IDs never get reused
    // and deletion does not reset the submission rate limit.
    let deleted = sqlx::query(
        "UPDATE blog_guestbook SET body=' ',deleted_at=unixepoch() WHERE id=? AND deleted_at IS NULL",
    )
    .bind(id)
    .execute(&s.db)
    .await?;
    if deleted.rows_affected() == 0 {
        return Err(ApiError::conflict("留言不存在或已删除"));
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}

#[derive(Clone, Copy, clap::ValueEnum, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Content {
    Comment,
    Link,
}
impl Content {
    fn table(self) -> &'static str {
        match self {
            Self::Comment => "blog_comments",
            Self::Link => "blog_links",
        }
    }
}

pub async fn submissions(db: &SqlitePool, content: Content) -> anyhow::Result<String> {
    let details = match content {
        Content::Comment => "json_object('article',s.slug,'body',s.body)",
        Content::Link => "json_object('title',s.title,'url',s.url,'description',s.description)",
    };
    let rows: Vec<String>=sqlx::query_scalar(&format!(
        "SELECT json_object('id',s.id,'author',u.username,'created_at',s.created_at,'details',{details})
         FROM {} s JOIN blog_users u ON u.id=s.user_id WHERE s.status='pending' ORDER BY s.id",
        content.table()
    )).fetch_all(db).await?;
    Ok(format!("[{}]", rows.join(",")))
}

async fn admin_denied(s: &BlogState, headers: &HeaderMap) -> Result<Option<Response>, ApiError> {
    Ok(match account(s, headers).await? {
        Some(user) if user.is_admin => None,
        Some(_) => Some(
            (
                StatusCode::FORBIDDEN,
                Json(serde_json::json!({"message":"仅博客管理员可操作"})),
            )
                .into_response(),
        ),
        None => Some(unauthorized()),
    })
}

async fn pending(State(s): State<BlogState>, headers: HeaderMap) -> Result<Response, ApiError> {
    if let Some(denied) = admin_denied(&s, &headers).await? {
        return Ok(denied);
    }
    let links: serde_json::Value = serde_json::from_str(&submissions(&s.db, Content::Link).await?)?;
    let comments: serde_json::Value =
        serde_json::from_str(&submissions(&s.db, Content::Comment).await?)?;
    Ok(Json(serde_json::json!({"links":links, "comments":comments})).into_response())
}

#[derive(Deserialize)]
struct Moderation {
    content: Content,
    id: i64,
    approved: bool,
}

async fn moderate_submission(
    State(s): State<BlogState>,
    headers: HeaderMap,
    Json(body): Json<Moderation>,
) -> Result<Response, ApiError> {
    if let Some(denied) = admin_denied(&s, &headers).await? {
        return Ok(denied);
    }
    if !update_submission(&s.db, body.content, body.id, body.approved, true).await? {
        return Err(ApiError::conflict("这条提交不存在或已审核"));
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn article_status(
    State(s): State<BlogState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    if let Some(denied) = admin_denied(&s, &headers).await? {
        return Ok(denied);
    }
    Ok(Json(article_overview(&s.db, articles::status(&s.db).await?).await?).into_response())
}

async fn sync_articles(
    State(s): State<BlogState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    if let Some(denied) = admin_denied(&s, &headers).await? {
        return Ok(denied);
    }
    Ok(Json(article_overview(&s.db, articles::sync(&s.db).await?).await?).into_response())
}

async fn site_theme(State(s): State<BlogState>) -> Result<Json<crate::theme::Theme>, ApiError> {
    Ok(Json(crate::theme::load(&s.db).await?))
}

async fn site_wallpaper(State(s): State<BlogState>) -> Result<Response, ApiError> {
    let (mime, bytes) = crate::theme::wallpaper(&s.db)
        .await?
        .ok_or_else(|| ApiError::NotFound("没有壁纸".into()))?;
    Ok((
        [
            (header::CONTENT_TYPE, mime),
            // The URL carries the theme version, so the bytes never change.
            (
                header::CACHE_CONTROL,
                "public, max-age=31536000, immutable".to_string(),
            ),
        ],
        bytes,
    )
        .into_response())
}

async fn save_site_theme(
    State(s): State<BlogState>,
    headers: HeaderMap,
    Json(body): Json<crate::theme::ThemeUpdate>,
) -> Result<Response, ApiError> {
    if let Some(denied) = admin_denied(&s, &headers).await? {
        return Ok(denied);
    }
    Ok(Json(crate::theme::save(&s.db, body).await?).into_response())
}

async fn reset_site_theme(
    State(s): State<BlogState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    if let Some(denied) = admin_denied(&s, &headers).await? {
        return Ok(denied);
    }
    Ok(Json(crate::theme::reset(&s.db).await?).into_response())
}

#[derive(Serialize)]
struct ArticleOverview {
    #[serde(flatten)]
    snapshot: articles::SyncStatus,
    next_auto_sync_at: i64,
    last_auto_sync: Option<AutoSyncResult>,
}

async fn article_overview(
    db: &SqlitePool,
    snapshot: articles::SyncStatus,
) -> anyhow::Result<ArticleOverview> {
    let result = crate::settings::get_setting(db, AUTO_SYNC_KEY)
        .await?
        .and_then(|value| serde_json::from_str(&value).ok());
    Ok(ArticleOverview {
        snapshot,
        next_auto_sync_at: next_article_sync(chrono::Utc::now()).timestamp(),
        last_auto_sync: result,
    })
}

pub async fn moderate(
    db: &SqlitePool,
    content: Content,
    id: i64,
    approved: bool,
) -> anyhow::Result<()> {
    anyhow::ensure!(
        update_submission(db, content, id, approved, false).await?,
        "找不到这条提交"
    );
    Ok(())
}

async fn update_submission(
    db: &SqlitePool,
    content: Content,
    id: i64,
    approved: bool,
    pending_only: bool,
) -> Result<bool, sqlx::Error> {
    let updated = sqlx::query(&format!(
        "UPDATE {} SET status=? WHERE id=? AND (NOT ? OR status='pending')",
        content.table()
    ))
    .bind(if approved { "approved" } else { "rejected" })
    .bind(id)
    .bind(pending_only)
    .execute(db)
    .await?;
    Ok(updated.rows_affected() == 1)
}

#[cfg(test)]
mod schedule_tests {
    use super::*;

    #[test]
    fn next_sync_is_at_three_in_shanghai_across_day_and_year_boundaries() {
        for (now, expected) in [
            ("2026-11-22T02:59:59+08:00", "2026-11-22T03:00:00+08:00"),
            ("2026-11-22T03:00:00+08:00", "2026-11-23T03:00:00+08:00"),
            ("2026-12-31T23:59:59+08:00", "2027-01-01T03:00:00+08:00"),
        ] {
            let parse = |value: &str| {
                chrono::DateTime::parse_from_rfc3339(value)
                    .unwrap()
                    .to_utc()
            };
            assert_eq!(next_article_sync(parse(now)), parse(expected));
        }
    }
}
