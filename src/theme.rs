//! Site appearance: wallpaper, Material palettes (dark and light) derived from
//! it in the administrator's browser, and backdrop effects. Stored as a single
//! row so the image and its palette always change together.
use std::collections::BTreeMap;

use base64::Engine;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::error::ApiError;

pub const MAX_WALLPAPER_BYTES: usize = 8 * 1024 * 1024;
const MAX_PALETTE_TOKENS: usize = 96;
const SCHEMES: [&str; 7] = [
    "tonal-spot",
    "neutral",
    "vibrant",
    "expressive",
    "fidelity",
    "content",
    "monochrome",
];

pub type Palette = BTreeMap<String, String>;

#[derive(Serialize, Deserialize, Clone)]
pub struct Palettes {
    pub dark: Palette,
    pub light: Palette,
}

#[derive(Serialize, Deserialize, Clone, Copy)]
pub struct Effects {
    /// Wallpaper blur in CSS px.
    pub blur: u8,
    /// Strength of the background-coloured scrim over the wallpaper, percent.
    pub dim: u8,
    /// Opacity of cards and panels over the wallpaper, percent.
    pub glass: u8,
}

impl Default for Effects {
    fn default() -> Self {
        Self {
            blur: 0,
            dim: 55,
            glass: 78,
        }
    }
}

#[derive(Serialize)]
pub struct Theme {
    /// Changes on every save; busts the wallpaper URL and client caches.
    pub version: i64,
    pub wallpaper: Option<String>,
    pub palettes: Option<Palettes>,
    pub source_color: Option<String>,
    pub scheme: Option<String>,
    pub effects: Effects,
}

#[derive(Deserialize)]
pub struct ThemeUpdate {
    /// Base64 of the already compressed image (no `data:` prefix).
    pub image: Option<String>,
    /// Without a new image: keep the current wallpaper (true) or drop it.
    #[serde(default)]
    pub keep_wallpaper: bool,
    pub palettes: Palettes,
    pub source_color: Option<String>,
    pub scheme: Option<String>,
    pub effects: Effects,
}

#[derive(sqlx::FromRow)]
struct Row {
    version: i64,
    has_wallpaper: bool,
    palettes: String,
    source_color: Option<String>,
    scheme: Option<String>,
    effects: String,
}

pub async fn load(db: &SqlitePool) -> anyhow::Result<Theme> {
    let row: Option<Row> = sqlx::query_as(
        "SELECT version, wallpaper IS NOT NULL AS has_wallpaper, palettes, source_color, scheme, effects FROM site_theme WHERE id = 1",
    )
    .fetch_optional(db)
    .await?;
    Ok(match row {
        Some(row) => Theme {
            version: row.version,
            wallpaper: row
                .has_wallpaper
                .then(|| format!("/api/blog/theme/wallpaper?v={}", row.version)),
            palettes: serde_json::from_str(&row.palettes).ok(),
            source_color: row.source_color,
            scheme: row.scheme,
            effects: serde_json::from_str(&row.effects).unwrap_or_default(),
        },
        None => Theme {
            version: 0,
            wallpaper: None,
            palettes: None,
            source_color: None,
            scheme: None,
            effects: Effects::default(),
        },
    })
}

pub async fn wallpaper(db: &SqlitePool) -> anyhow::Result<Option<(String, Vec<u8>)>> {
    let row: Option<(Option<String>, Option<Vec<u8>>)> =
        sqlx::query_as("SELECT wallpaper_mime, wallpaper FROM site_theme WHERE id = 1")
            .fetch_optional(db)
            .await?;
    Ok(match row {
        Some((Some(mime), Some(bytes))) => Some((mime, bytes)),
        _ => None,
    })
}

fn is_hex(v: &str) -> bool {
    v.len() == 7 && v.starts_with('#') && v[1..].chars().all(|c| c.is_ascii_hexdigit())
}

pub fn sniff_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.len() > 12
        && &bytes[4..8] == b"ftyp"
        && (&bytes[8..12] == b"avif" || &bytes[8..12] == b"avis")
    {
        Some("image/avif")
    } else {
        None
    }
}

fn validate_palette(p: &Palette) -> Result<(), ApiError> {
    if p.is_empty() || p.len() > MAX_PALETTE_TOKENS {
        return Err(ApiError::bad_request("配色数据无效"));
    }
    for (k, v) in p {
        let key_ok = !k.is_empty()
            && k.len() <= 40
            && k.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if !key_ok || !is_hex(v) {
            return Err(ApiError::bad_request("配色数据无效"));
        }
    }
    Ok(())
}

fn validate(update: &ThemeUpdate) -> Result<(), ApiError> {
    validate_palette(&update.palettes.dark)?;
    validate_palette(&update.palettes.light)?;
    if update.source_color.as_deref().is_some_and(|c| !is_hex(c)) {
        return Err(ApiError::bad_request("主色无效"));
    }
    if update
        .scheme
        .as_deref()
        .is_some_and(|s| !SCHEMES.contains(&s))
    {
        return Err(ApiError::bad_request("配色方案无效"));
    }
    let e = update.effects;
    if e.blur > 40 || e.dim > 95 || !(30..=100).contains(&e.glass) {
        return Err(ApiError::bad_request("背景效果参数超出范围"));
    }
    Ok(())
}

/// A strictly increasing version, even for saves within the same millisecond.
async fn next_version(tx: &mut sqlx::SqliteConnection) -> anyhow::Result<i64> {
    let previous: Option<i64> = sqlx::query_scalar("SELECT version FROM site_theme WHERE id = 1")
        .fetch_optional(&mut *tx)
        .await?;
    Ok(chrono::Utc::now()
        .timestamp_millis()
        .max(previous.unwrap_or(0) + 1))
}

pub async fn save(db: &SqlitePool, update: ThemeUpdate) -> Result<Theme, ApiError> {
    validate(&update)?;
    let image = match update.image.as_deref() {
        Some(data) => {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(data.trim())
                .map_err(|_| ApiError::bad_request("图片数据无效"))?;
            if bytes.is_empty() || bytes.len() > MAX_WALLPAPER_BYTES {
                return Err(ApiError::bad_request("压缩后的图片需小于 8 MiB"));
            }
            let mime = sniff_mime(&bytes)
                .ok_or_else(|| ApiError::bad_request("仅支持 WebP / JPEG / PNG / AVIF 图片"))?;
            Some((mime, bytes))
        }
        None => None,
    };
    let palettes = serde_json::to_string(&update.palettes).map_err(anyhow::Error::from)?;
    let effects = serde_json::to_string(&update.effects).map_err(anyhow::Error::from)?;
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let version = next_version(&mut tx).await?;
    // Keep the stored image when asked to, otherwise replace or clear it.
    let keep = image.is_none() && update.keep_wallpaper;
    let (mime, bytes) = match image {
        Some((mime, bytes)) => (Some(mime), Some(bytes)),
        None => (None, None),
    };
    sqlx::query(
        "INSERT INTO site_theme (id, version, wallpaper, wallpaper_mime, palettes, source_color, scheme, effects)
         VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT(id) DO UPDATE SET
           version = excluded.version,
           wallpaper = CASE WHEN ?8 THEN site_theme.wallpaper ELSE excluded.wallpaper END,
           wallpaper_mime = CASE WHEN ?8 THEN site_theme.wallpaper_mime ELSE excluded.wallpaper_mime END,
           palettes = excluded.palettes,
           source_color = excluded.source_color,
           scheme = excluded.scheme,
           effects = excluded.effects",
    )
    .bind(version)
    .bind(bytes)
    .bind(mime)
    .bind(palettes)
    .bind(update.source_color)
    .bind(update.scheme)
    .bind(effects)
    .bind(keep)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(load(db).await?)
}

pub async fn reset(db: &SqlitePool) -> anyhow::Result<Theme> {
    sqlx::query("DELETE FROM site_theme WHERE id = 1")
        .execute(db)
        .await?;
    load(db).await
}
