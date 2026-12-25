//! Persistent blog snapshots. Public reads never contact GitHub; only an
//! authenticated administrator can synchronize the snapshot.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use std::{collections::HashMap, sync::OnceLock, time::Duration};

const REPO_OWNER: &str = "mikoto2464";
const REPO_NAME: &str = "mikoto2464.github.io";
const BRANCH: &str = "master";
const PAGES_BASE: &str = "https://0721.es";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostMeta {
    pub slug: String,
    pub title: String,
    pub date: String,
    pub tags: Vec<String>,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostDto {
    pub slug: String,
    pub title: String,
    pub date: String,
    pub tags: Vec<String>,
    pub url: String,
    pub body: String,
}

impl PostDto {
    fn meta(&self) -> PostMeta {
        PostMeta {
            slug: self.slug.clone(),
            title: self.title.clone(),
            date: self.date.clone(),
            tags: self.tags.clone(),
            url: self.url.clone(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SyncStatus {
    pub initialized: bool,
    pub checked_at: Option<i64>,
    pub updated_at: Option<i64>,
    pub revision: String,
    pub post_count: usize,
    pub downloaded_posts: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CachedPost {
    path: String,
    sha: String,
    post: PostDto,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Snapshot {
    status: SyncStatus,
    etag: Option<String>,
    posts: Vec<CachedPost>,
}

async fn snapshot(pool: &SqlitePool) -> anyhow::Result<Snapshot> {
    let saved: Option<String> = sqlx::query_scalar("SELECT snapshot FROM blog_cache WHERE id=1")
        .fetch_optional(pool)
        .await?;
    let mut value = match saved {
        Some(s) => serde_json::from_str(&s)?,
        None => Snapshot::default(),
    };
    // Repair derived links in older snapshots without contacting upstream or
    // writing during public reads. Content changes still require manual sync.
    let mut repaired = false;
    for cached in &mut value.posts {
        let url = post_url(&cached.path);
        if cached.post.url != url {
            cached.post.url = url;
            repaired = true;
        }
    }
    value.posts.sort_by(|a, b| {
        b.post
            .date
            .cmp(&a.post.date)
            .then_with(|| a.post.slug.cmp(&b.post.slug))
    });
    if repaired {
        value.status.revision = hex::encode(Sha256::digest(serde_json::to_vec(&value.posts)?));
    }
    Ok(value)
}

fn post_url(path: &str) -> String {
    let stem = path
        .rsplit('/')
        .next()
        .unwrap_or(path)
        .trim_end_matches(".md");
    let dated = stem
        .get(..10)
        .and_then(|s| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok());
    let title = if dated.is_some() {
        stem.get(11..).unwrap_or(stem)
    } else {
        stem
    };
    // Jekyll's :title preserves case, collapses spaces/punctuation to '-'.
    let mut slug = String::new();
    for c in title.chars() {
        if c.is_alphanumeric() {
            slug.push(c);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-');
    const SEGMENT: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC.remove(b'-');
    let encoded = percent_encoding::utf8_percent_encode(slug, SEGMENT);
    match dated {
        Some(date) => format!(
            "{PAGES_BASE}/posts/{}/{encoded}.html",
            date.format("%Y/%m/%d")
        ),
        None => format!("{PAGES_BASE}/{encoded}.html"),
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct TimelineQuery {
    pub limit: Option<usize>,
    pub cursor: Option<String>,
    pub period: Option<String>,
}
#[derive(Debug, Serialize)]
pub struct ArchiveMonth {
    pub period: String,
    pub count: usize,
    pub days: Vec<ArchiveDay>,
}
#[derive(Debug, Serialize)]
pub struct ArchiveDay {
    pub period: String,
    pub count: usize,
}
#[derive(Debug, Serialize)]
pub struct TimelinePage {
    pub revision: String,
    pub page_size: usize,
    pub posts: Vec<PostMeta>,
    pub archive: Vec<ArchiveMonth>,
    pub total: usize,
    pub next_cursor: Option<String>,
}

pub async fn page_size(pool: &SqlitePool) -> anyhow::Result<usize> {
    Ok(crate::settings::get_setting(pool, "blog_page_size")
        .await?
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|size| (1..=100).contains(size))
        .unwrap_or(10))
}

pub async fn timeline(
    pool: &SqlitePool,
    query: TimelineQuery,
) -> Result<TimelinePage, crate::error::ApiError> {
    use crate::error::ApiError;
    use base64::Engine;
    let configured_size = page_size(pool).await?;
    let limit = query.limit.unwrap_or(configured_size);
    if !(1..=100).contains(&limit) {
        return Err(ApiError::bad_request("每批文章数量应为 1–100"));
    }
    let period = query.period.as_deref().unwrap_or("");
    let valid_period = period.is_empty()
        || period == "undated"
        || match period.len() {
            4 => period
                .parse::<u16>()
                .is_ok_and(|year| (1000..=9999).contains(&year)),
            7 => chrono::NaiveDate::parse_from_str(&format!("{period}-01"), "%Y-%m-%d").is_ok(),
            10 => chrono::NaiveDate::parse_from_str(period, "%Y-%m-%d").is_ok(),
            _ => false,
        };
    if !valid_period {
        return Err(ApiError::bad_request(
            "时间索引应为 YYYY、YYYY-MM 或 YYYY-MM-DD",
        ));
    }
    let saved = snapshot(pool).await?;
    let mut months =
        std::collections::BTreeMap::<String, std::collections::BTreeMap<String, usize>>::new();
    for cached in &saved.posts {
        let date = &cached.post.date;
        *months
            .entry(date.get(..7).unwrap_or("undated").to_owned())
            .or_default()
            .entry(if date.is_empty() { "undated" } else { date }.to_owned())
            .or_default() += 1;
    }
    let filtered: Vec<_> = saved
        .posts
        .iter()
        .filter(|p| match period {
            "" => true,
            "undated" => p.post.date.is_empty(),
            _ => p.post.date.starts_with(period),
        })
        .collect();
    let start = if let Some(cursor) = query.cursor {
        if cursor.len() > 2048 {
            return Err(ApiError::bad_request("分页游标无效"));
        }
        let decoded = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(cursor)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<[String; 4]>(&bytes).ok())
            .ok_or_else(|| ApiError::bad_request("分页游标无效"))?;
        if decoded[0] != saved.status.revision {
            return Err(ApiError::conflict("文章列表已更新，请刷新时间线"));
        }
        if decoded[1] != period {
            return Err(ApiError::bad_request("分页游标与时间索引不匹配"));
        }
        filtered
            .iter()
            .position(|p| p.post.date == decoded[2] && p.post.slug == decoded[3])
            .map(|i| i + 1)
            .ok_or_else(|| ApiError::bad_request("分页游标已失效"))?
    } else {
        0
    };
    let posts: Vec<_> = filtered
        .iter()
        .skip(start)
        .take(limit)
        .map(|p| p.post.meta())
        .collect();
    let next_cursor = if start + posts.len() < filtered.len() {
        posts.last().map(|last| {
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(
                serde_json::to_vec(&[
                    saved.status.revision.as_str(),
                    period,
                    last.date.as_str(),
                    last.slug.as_str(),
                ])
                .expect("string cursor"),
            )
        })
    } else {
        None
    };
    Ok(TimelinePage {
        revision: saved.status.revision,
        page_size: configured_size,
        posts,
        archive: months
            .into_iter()
            .rev()
            .map(|(period, days)| ArchiveMonth {
                period,
                count: days.values().sum(),
                days: days
                    .into_iter()
                    .rev()
                    .map(|(period, count)| ArchiveDay { period, count })
                    .collect(),
            })
            .collect(),
        total: filtered.len(),
        next_cursor,
    })
}
async fn save(pool: &SqlitePool, value: &Snapshot) -> anyhow::Result<()> {
    sqlx::query("INSERT INTO blog_cache(id,snapshot) VALUES(1,?) ON CONFLICT(id) DO UPDATE SET snapshot=excluded.snapshot")
        .bind(serde_json::to_string(value)?).execute(pool).await?;
    Ok(())
}
pub async fn status(pool: &SqlitePool) -> anyhow::Result<SyncStatus> {
    Ok(snapshot(pool).await?.status)
}
pub async fn list_posts(pool: &SqlitePool) -> anyhow::Result<Vec<PostMeta>> {
    Ok(snapshot(pool)
        .await?
        .posts
        .iter()
        .map(|p| p.post.meta())
        .collect())
}
pub async fn listing(pool: &SqlitePool) -> anyhow::Result<(Vec<PostMeta>, String)> {
    let saved = snapshot(pool).await?;
    Ok((
        saved.posts.iter().map(|p| p.post.meta()).collect(),
        saved.status.revision,
    ))
}
pub async fn get_post(pool: &SqlitePool, slug: &str) -> anyhow::Result<Option<PostDto>> {
    Ok(snapshot(pool)
        .await?
        .posts
        .into_iter()
        .find(|p| p.post.slug == slug)
        .map(|p| p.post))
}
#[derive(Serialize)]
pub struct SearchIndex {
    pub revision: String,
    pub posts: Vec<PostDto>,
}
pub async fn search_index(pool: &SqlitePool) -> anyhow::Result<SearchIndex> {
    let saved = snapshot(pool).await?;
    Ok(SearchIndex {
        revision: saved.status.revision,
        posts: saved.posts.into_iter().map(|p| p.post).collect(),
    })
}

fn http() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .user_agent(concat!("blog/", env!("CARGO_PKG_VERSION")))
            .build()
            .expect("blog HTTP client")
    })
}
fn gh_headers(req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
    let req = req.header("Accept", "application/vnd.github+json");
    match std::env::var("GITHUB_TOKEN")
        .ok()
        .filter(|v| !v.trim().is_empty())
    {
        Some(token) => req.bearer_auth(token.trim()),
        None => req,
    }
}

pub async fn sync(pool: &SqlitePool) -> Result<SyncStatus, crate::error::ApiError> {
    static LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();
    let _guard = LOCK
        .get_or_init(|| tokio::sync::Mutex::new(()))
        .try_lock()
        .map_err(|_| crate::error::ApiError::conflict("博客正在更新，请稍候"))?;
    sync_from(pool, "https://api.github.com")
        .await
        .map_err(|e| {
            tracing::warn!(error=%e,"博客同步失败，保留原缓存");
            crate::error::ApiError::Internal("博客同步失败，已保留上次文章，请稍后重试".into())
        })
}

async fn sync_from(pool: &SqlitePool, base: &str) -> anyhow::Result<SyncStatus> {
    let previous = snapshot(pool).await?;
    let mut request = gh_headers(http().get(format!(
        "{base}/repos/{REPO_OWNER}/{REPO_NAME}/contents/_posts?ref={BRANCH}"
    )));
    if let Some(etag) = &previous.etag {
        request = request.header("If-None-Match", etag);
    }
    let response = request.send().await?;
    let now = chrono::Utc::now().timestamp();
    if response.status() == reqwest::StatusCode::NOT_MODIFIED {
        anyhow::ensure!(previous.status.initialized, "缓存尚未初始化");
        let mut unchanged = previous;
        unchanged.status.checked_at = Some(now);
        unchanged.status.downloaded_posts = 0;
        save(pool, &unchanged).await?;
        return Ok(unchanged.status);
    }
    let response = response.error_for_status()?;
    let etag = response
        .headers()
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let items: serde_json::Value = response.json().await?;
    let items = items
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("GitHub 返回不是数组"))?;
    let old: HashMap<_, _> = previous
        .posts
        .iter()
        .map(|p| (p.path.as_str(), p))
        .collect();
    let mut posts = Vec::new();
    let mut downloaded = 0;
    for item in items {
        let name = item["name"].as_str().unwrap_or("");
        if !name.ends_with(".md") || name.starts_with("1970-") {
            continue;
        }
        let path = item["path"]
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("文章缺少路径"))?;
        let sha = item["sha"]
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("文章缺少版本"))?;
        if let Some(cached) = old.get(path).filter(|p| p.sha == sha) {
            posts.push((*cached).clone());
            continue;
        }
        // A failed article aborts the entire replacement: never mark a failed
        // download as the current sha or silently drop a newly uploaded post.
        let blob: serde_json::Value = gh_headers(http().get(format!(
            "{base}/repos/{REPO_OWNER}/{REPO_NAME}/git/blobs/{sha}"
        )))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
        let encoded = blob["content"]
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("文章缺少正文"))?;
        use base64::Engine;
        let compact: String = encoded.chars().filter(|c| !c.is_whitespace()).collect();
        let bytes = base64::engine::general_purpose::STANDARD.decode(compact)?;
        let text = String::from_utf8(bytes)?;
        posts.push(CachedPost {
            path: path.to_owned(),
            sha: sha.to_owned(),
            post: parse_post(path, &text)?,
        });
        downloaded += 1;
    }
    posts.sort_by(|a, b| {
        b.post
            .date
            .cmp(&a.post.date)
            .then_with(|| a.path.cmp(&b.path))
    });
    let revision = hex::encode(Sha256::digest(serde_json::to_vec(&posts)?));
    let changed = revision != previous.status.revision;
    let status = SyncStatus {
        initialized: true,
        checked_at: Some(now),
        updated_at: if changed {
            Some(now)
        } else {
            previous.status.updated_at
        },
        revision,
        post_count: posts.len(),
        downloaded_posts: downloaded,
    };
    save(
        pool,
        &Snapshot {
            status: status.clone(),
            etag,
            posts,
        },
    )
    .await?;
    tracing::info!(posts = status.post_count, downloaded, "博客手动同步完成");
    Ok(status)
}

fn parse_post(path: &str, text: &str) -> anyhow::Result<PostDto> {
    let trimmed = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let (meta, body) = if let Some(rest) = trimmed.strip_prefix("---\n") {
        if let Some(body) = rest.strip_prefix("---") {
            // Empty front matter: `---\n---`.
            (serde_yml::Value::Null, body)
        } else if let Some((head, body)) = rest.split_once("\n---") {
            (serde_yml::from_str::<serde_yml::Value>(head)?, body)
        } else {
            anyhow::bail!("文章头部未结束")
        }
    } else {
        (serde_yml::Value::Null, trimmed.as_str())
    };
    let title = meta
        .get("title")
        .and_then(|value| value.as_str())
        .unwrap_or("无标题")
        .to_owned();
    let categories = meta.get("categories").unwrap_or(&serde_yml::Value::Null);
    let tags = if let Some(list) = categories.as_sequence() {
        list.iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect()
    } else {
        categories
            .as_str()
            .map(|v| {
                v.split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    };
    let slug = path
        .rsplit('/')
        .next()
        .unwrap_or(path)
        .trim_end_matches(".md")
        .to_owned();
    let date = slug
        .get(..10)
        .filter(|s| s.as_bytes().get(4) == Some(&b'-') && s.as_bytes().get(7) == Some(&b'-'))
        .unwrap_or("")
        .to_owned();
    let url = post_url(path);
    Ok(PostDto {
        slug,
        title,
        date,
        tags,
        url,
        body: body.trim().to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn canonical_links_match_cased_jekyll_titles() {
        assert_eq!(
            post_url("_posts/2026-11-04-BUUCTF 特殊的BASE64.md"),
            "https://0721.es/posts/2026/11/04/BUUCTF-%E7%89%B9%E6%AE%8A%E7%9A%84BASE64.html"
        );
        assert_eq!(
            post_url("_posts/2026-11-04-DASCTF  2024 暑期挑战赛 DosSnake.md"),
            "https://0721.es/posts/2026/11/04/DASCTF-2024-%E6%9A%91%E6%9C%9F%E6%8C%91%E6%88%98%E8%B5%9B-DosSnake.html"
        );
    }

    async fn timeline_fixture() -> (SqlitePool, Snapshot) {
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::migrate!("./migrations").run(&db).await.unwrap();
        let mut saved = Snapshot::default();
        saved.status.initialized = true;
        saved.status.revision = "v1".into();
        for (date, count) in [("2026-11-04", 11), ("2025-11-29", 7), ("2024-06-01", 4)] {
            for i in 0..count {
                let path = format!("_posts/{date}-post-{i:02}.md");
                saved.posts.push(CachedPost {
                    post: parse_post(&path, "---\ntitle: test\n---\nbody").unwrap(),
                    path,
                    sha: format!("{date}-{i}"),
                });
            }
        }
        saved.posts.reverse();
        saved.status.post_count = saved.posts.len();
        save(&db, &saved).await.unwrap();
        (db, saved)
    }

    #[tokio::test]
    async fn timeline_uses_saved_batch_size_by_default() {
        let (db, _) = timeline_fixture().await;
        assert_eq!(
            timeline(&db, TimelineQuery::default())
                .await
                .unwrap()
                .posts
                .len(),
            10
        );
        crate::settings::set_setting(&db, "blog_page_size", "3")
            .await
            .unwrap();
        let first = timeline(&db, TimelineQuery::default()).await.unwrap();
        assert_eq!(first.page_size, 3);
        assert_eq!(first.posts.len(), 3);
        let second = timeline(
            &db,
            TimelineQuery {
                cursor: first.next_cursor,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(second.posts.len(), 3);
        assert_ne!(first.posts[0].slug, second.posts[0].slug);
        assert_eq!(
            timeline(
                &db,
                TimelineQuery {
                    limit: Some(1),
                    ..Default::default()
                }
            )
            .await
            .unwrap()
            .posts
            .len(),
            1
        );
        for invalid in ["0", "101", "not-a-number"] {
            crate::settings::set_setting(&db, "blog_page_size", invalid)
                .await
                .unwrap();
            assert_eq!(
                timeline(&db, TimelineQuery::default())
                    .await
                    .unwrap()
                    .posts
                    .len(),
                10
            );
        }
    }

    #[tokio::test]
    async fn timeline_daily_index_filters_paginates_and_validates_calendar_dates() {
        let (db, mut saved) = timeline_fixture().await;
        for (date, count) in [("2026-11-03", 3), ("2024-02-29", 1)] {
            for i in 0..count {
                let path = format!("_posts/{date}-daily-{i}.md");
                saved.posts.push(CachedPost {
                    post: parse_post(&path, "---\ntitle: daily\n---\nbody").unwrap(),
                    path,
                    sha: format!("{date}-{i}"),
                });
            }
        }
        save(&db, &saved).await.unwrap();
        let original: String = sqlx::query_scalar("SELECT snapshot FROM blog_cache")
            .fetch_one(&db)
            .await
            .unwrap();
        let page = timeline(
            &db,
            TimelineQuery {
                period: Some("2026-11-03".into()),
                limit: Some(2),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(page.total, 3);
        assert_eq!(page.posts.len(), 2);
        assert!(page.posts.iter().all(|post| post.date == "2026-11-03"));
        let month = page
            .archive
            .iter()
            .find(|month| month.period == "2026-11")
            .unwrap();
        assert_eq!(month.count, 14);
        assert_eq!(
            month
                .days
                .iter()
                .map(|day| (day.period.as_str(), day.count))
                .collect::<Vec<_>>(),
            vec![("2026-11-04", 11), ("2026-11-03", 3)]
        );
        let next = timeline(
            &db,
            TimelineQuery {
                period: Some("2026-11-03".into()),
                cursor: page.next_cursor.clone(),
                limit: Some(2),
            },
        )
        .await
        .unwrap();
        assert_eq!(next.posts.len(), 1);
        assert!(next.next_cursor.is_none());
        assert_ne!(page.posts[0].slug, next.posts[0].slug);
        assert!(matches!(
            timeline(
                &db,
                TimelineQuery {
                    period: Some("2026-11-04".into()),
                    cursor: page.next_cursor,
                    limit: None
                }
            )
            .await,
            Err(crate::error::ApiError::BadRequest(_))
        ));
        assert_eq!(
            timeline(
                &db,
                TimelineQuery {
                    period: Some("2024-02-29".into()),
                    ..Default::default()
                }
            )
            .await
            .unwrap()
            .total,
            1
        );
        assert_eq!(
            timeline(
                &db,
                TimelineQuery {
                    period: Some("2026-11-02".into()),
                    ..Default::default()
                }
            )
            .await
            .unwrap()
            .total,
            0
        );
        for value in [
            "2026-02-29",
            "2026-11-31",
            "2026-11-00",
            "2026-13-01",
            "2026-11-4",
        ] {
            assert!(matches!(
                timeline(
                    &db,
                    TimelineQuery {
                        period: Some(value.into()),
                        ..Default::default()
                    }
                )
                .await,
                Err(crate::error::ApiError::BadRequest(_))
            ));
        }
        assert_eq!(
            original,
            sqlx::query_scalar::<_, String>("SELECT snapshot FROM blog_cache")
                .fetch_one(&db)
                .await
                .unwrap()
        );
    }

    #[tokio::test]
    async fn timeline_cursor_orders_ties_filters_dates_and_is_read_only() {
        let (db, _) = timeline_fixture().await;
        let original: String = sqlx::query_scalar("SELECT snapshot FROM blog_cache")
            .fetch_one(&db)
            .await
            .unwrap();
        let mut cursor = None;
        let mut slugs = Vec::new();
        loop {
            let page = timeline(
                &db,
                TimelineQuery {
                    limit: Some(3),
                    cursor,
                    period: None,
                },
            )
            .await
            .unwrap();
            assert!(page.posts.len() <= 3);
            assert_eq!(page.total, 22);
            assert_eq!(
                page.archive
                    .iter()
                    .map(|m| (m.period.as_str(), m.count))
                    .collect::<Vec<_>>(),
                vec![("2026-11", 11), ("2025-11", 7), ("2024-06", 4)]
            );
            slugs.extend(page.posts.into_iter().map(|p| p.slug));
            cursor = page.next_cursor;
            if cursor.is_none() {
                break;
            }
        }
        assert_eq!(slugs.len(), 22);
        assert_eq!(
            slugs.iter().collect::<std::collections::HashSet<_>>().len(),
            22
        );
        assert_eq!(slugs[0], "2026-11-04-post-00");
        assert_eq!(slugs[10], "2026-11-04-post-10");
        assert_eq!(slugs[11], "2025-11-29-post-00");
        for period in ["2025", "2025-11"] {
            let page = timeline(
                &db,
                TimelineQuery {
                    limit: Some(100),
                    period: Some(period.into()),
                    cursor: None,
                },
            )
            .await
            .unwrap();
            assert_eq!(page.total, 7);
            assert_eq!(page.posts.len(), 7);
            assert!(page.next_cursor.is_none());
        }
        let empty = timeline(
            &db,
            TimelineQuery {
                period: Some("2023-01".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(empty.total, 0);
        assert!(empty.posts.is_empty());
        assert!(empty.next_cursor.is_none());
        assert_eq!(
            original,
            sqlx::query_scalar::<_, String>("SELECT snapshot FROM blog_cache")
                .fetch_one(&db)
                .await
                .unwrap()
        );
    }

    #[tokio::test]
    async fn timeline_rejects_invalid_or_stale_cursors_and_repairs_cached_links() {
        let (db, mut saved) = timeline_fixture().await;
        for query in [
            TimelineQuery {
                limit: Some(0),
                ..Default::default()
            },
            TimelineQuery {
                limit: Some(101),
                ..Default::default()
            },
            TimelineQuery {
                period: Some("2026-13".into()),
                ..Default::default()
            },
            TimelineQuery {
                period: Some("../bad".into()),
                ..Default::default()
            },
            TimelineQuery {
                cursor: Some("broken".into()),
                ..Default::default()
            },
            TimelineQuery {
                cursor: Some("a".repeat(2049)),
                ..Default::default()
            },
        ] {
            assert!(matches!(
                timeline(&db, query).await,
                Err(crate::error::ApiError::BadRequest(_))
            ));
        }
        let page = timeline(
            &db,
            TimelineQuery {
                limit: Some(2),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert!(matches!(
            timeline(
                &db,
                TimelineQuery {
                    cursor: page.next_cursor.clone(),
                    period: Some("2025".into()),
                    ..Default::default()
                }
            )
            .await,
            Err(crate::error::ApiError::BadRequest(_))
        ));
        saved.status.revision = "v2".into();
        save(&db, &saved).await.unwrap();
        assert!(matches!(
            timeline(
                &db,
                TimelineQuery {
                    cursor: page.next_cursor,
                    ..Default::default()
                }
            )
            .await,
            Err(crate::error::ApiError::Conflict(_))
        ));
        let path = "_posts/2026-11-04-BUUCTF 特殊的BASE64.md";
        let mut post = parse_post(path, "---\ntitle: BUUCTF\n---\nbody").unwrap();
        post.url = "https://0721.es/posts/2026/11/04/BUUCTF 特殊的BASE64.html".into();
        saved.posts = vec![CachedPost {
            path: path.into(),
            sha: "old".into(),
            post,
        }];
        save(&db, &saved).await.unwrap();
        let before: String = sqlx::query_scalar("SELECT snapshot FROM blog_cache")
            .fetch_one(&db)
            .await
            .unwrap();
        let repaired = timeline(&db, TimelineQuery::default()).await.unwrap();
        assert_eq!(repaired.posts[0].url, post_url(path));
        assert_ne!(repaired.revision, "v2");
        assert_eq!(
            get_post(&db, "2026-11-04-BUUCTF 特殊的BASE64")
                .await
                .unwrap()
                .unwrap()
                .url,
            post_url(path)
        );
        assert_eq!(
            before,
            sqlx::query_scalar::<_, String>("SELECT snapshot FROM blog_cache")
                .fetch_one(&db)
                .await
                .unwrap()
        );
    }
    #[test]
    fn front_matter_handles_yaml_lists_and_preserves_code_and_relative_images() {
        let post=parse_post("_posts/2026-11-04-DosSnake.md","---\ntitle: 'DosSnake WP'\ncategories:\n - ReverseEngineering\n - WriteUp\n---\n![](1.png)\n```\n![](code.png)\n```").unwrap();
        assert_eq!(post.title, "DosSnake WP");
        assert_eq!(post.tags, vec!["ReverseEngineering", "WriteUp"]);
        assert_eq!(post.url, "https://0721.es/posts/2026/11/04/DosSnake.html");
        assert!(post.body.contains("![](1.png)"));
        assert!(post.body.contains("![](code.png)"));
        let inline = parse_post(
            "_posts/2025-11-29-Protobuf逆向.md",
            "---\ntitle: Protobuf逆向\ncategories: [ReverseEngineering, Python]\n---\n正文",
        )
        .unwrap();
        assert_eq!(inline.tags, vec!["ReverseEngineering", "Python"]);
        let empty = parse_post("_posts/2026-01-01-empty.md", "---\n---\nbody").unwrap();
        assert_eq!(
            (empty.title.as_str(), empty.body.as_str()),
            ("无标题", "body")
        );
    }

    #[tokio::test]
    async fn manual_sync_is_incremental_atomic_and_public_reads_never_fetch() {
        use axum::{
            Json, Router,
            extract::{Path, State},
            http::{HeaderMap, StatusCode},
            response::{IntoResponse, Response},
            routing::get,
        };
        use std::sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        };
        #[derive(Clone)]
        struct Mock {
            phase: Arc<AtomicUsize>,
            requests: Arc<AtomicUsize>,
        }
        async fn files(State(s): State<Mock>, headers: HeaderMap) -> Response {
            s.requests.fetch_add(1, Ordering::SeqCst);
            let phase = s.phase.load(Ordering::SeqCst);
            if phase == 1
                && headers.get("if-none-match").and_then(|v| v.to_str().ok()) == Some("\"v1\"")
            {
                return StatusCode::NOT_MODIFIED.into_response();
            }
            let second = if phase >= 2 { "changed" } else { "second" };
            let mut files = vec![
                serde_json::json!({"name":"2026-11-04-first.md","path":"_posts/2026-11-04-first.md","sha":"first"}),
            ];
            if phase != 4 {
                files.push(serde_json::json!({"name":"2025-11-29-second.md","path":"_posts/2025-11-29-second.md","sha":second}));
            }
            files.push(serde_json::json!({"name":"1970-placeholder.md","path":"_posts/1970-placeholder.md","sha":"skip"}));
            (
                [("etag", if phase < 2 { "\"v1\"" } else { "\"v2\"" })],
                Json(files),
            )
                .into_response()
        }
        async fn blob(State(s): State<Mock>, Path(sha): Path<String>) -> Response {
            s.requests.fetch_add(1, Ordering::SeqCst);
            if sha == "changed" && s.phase.load(Ordering::SeqCst) == 2 {
                return StatusCode::SERVICE_UNAVAILABLE.into_response();
            }
            use base64::Engine;
            let content = base64::engine::general_purpose::STANDARD.encode(format!(
                "---\ntitle: {sha}\ncategories: [WriteUp]\n---\n{sha} body ![](1.png)"
            ));
            Json(serde_json::json!({"content":content})).into_response()
        }
        let mock = Mock {
            phase: Arc::new(AtomicUsize::new(0)),
            requests: Arc::new(AtomicUsize::new(0)),
        };
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let router = Router::new()
            .route(
                "/repos/mikoto2464/mikoto2464.github.io/contents/_posts",
                get(files),
            )
            .route(
                "/repos/mikoto2464/mikoto2464.github.io/git/blobs/{sha}",
                get(blob),
            )
            .with_state(mock.clone());
        let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::migrate!("./migrations").run(&db).await.unwrap();
        assert!(list_posts(&db).await.unwrap().is_empty());
        assert_eq!(mock.requests.load(Ordering::SeqCst), 0);
        let first = sync_from(&db, &base).await.unwrap();
        assert_eq!((first.post_count, first.downloaded_posts), (2, 2));
        assert_eq!(mock.requests.load(Ordering::SeqCst), 3);
        for _ in 0..5 {
            assert_eq!(list_posts(&db).await.unwrap().len(), 2);
            assert!(get_post(&db, "2026-11-04-first").await.unwrap().is_some());
            assert_eq!(search_index(&db).await.unwrap().posts.len(), 2);
            assert_eq!(
                timeline(&db, TimelineQuery::default())
                    .await
                    .unwrap()
                    .posts
                    .len(),
                2
            );
        }
        assert_eq!(
            mock.requests.load(Ordering::SeqCst),
            3,
            "read and search must cause zero upstream requests"
        );
        mock.phase.store(1, Ordering::SeqCst);
        assert_eq!(sync_from(&db, &base).await.unwrap().downloaded_posts, 0);
        assert_eq!(mock.requests.load(Ordering::SeqCst), 4);
        mock.phase.store(2, Ordering::SeqCst);
        assert!(sync_from(&db, &base).await.is_err());
        assert_eq!(status(&db).await.unwrap().revision, first.revision);
        assert_eq!(
            get_post(&db, "2025-11-29-second")
                .await
                .unwrap()
                .unwrap()
                .title,
            "second"
        );
        mock.phase.store(3, Ordering::SeqCst);
        let changed = sync_from(&db, &base).await.unwrap();
        assert_eq!(
            changed.downloaded_posts, 1,
            "unchanged first post must not download again"
        );
        assert_ne!(changed.revision, first.revision);
        assert_eq!(
            get_post(&db, "2025-11-29-second")
                .await
                .unwrap()
                .unwrap()
                .title,
            "changed"
        );
        let requests = mock.requests.load(Ordering::SeqCst);
        mock.phase.store(4, Ordering::SeqCst);
        let removed = sync_from(&db, &base).await.unwrap();
        assert_eq!((removed.post_count, removed.downloaded_posts), (1, 0));
        assert_eq!(mock.requests.load(Ordering::SeqCst), requests + 1);
        assert!(get_post(&db, "2025-11-29-second").await.unwrap().is_none());
        server.abort();
        assert_eq!(
            list_posts(&db).await.unwrap().len(),
            1,
            "saved snapshot remains readable without upstream"
        );
    }
}
