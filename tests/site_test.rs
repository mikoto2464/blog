use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Request, StatusCode},
};
use blog::{
    settings,
    site::{self as blog_site, Content},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

async fn call(
    app: &Router,
    method: &str,
    path: &str,
    cookie: &str,
    body: Value,
) -> (StatusCode, HeaderMap, Value) {
    let (parts, body) = app
        .clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri(path)
                .header("cookie", cookie)
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap()
        .into_parts();
    let bytes = body.collect().await.unwrap().to_bytes();
    (
        parts.status,
        parts.headers,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn blog_accounts_and_moderation() {
    let dir = std::env::temp_dir().join(format!("blog-test-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let blog_path = dir.join("blog.sqlite");
    let blog = blog_site::connect(&blog_path).await.unwrap();

    let snapshot = json!({"status":{"initialized":true,"checked_at":1,"updated_at":1,"revision":"test-version","post_count":1,"downloaded_posts":1},"etag":"test","posts":[{"path":"_posts/2026-11-04-writeup.md","sha":"test","post":{"slug":"2026-11-04-writeup","title":"writeup","date":"2026-11-04","tags":["WriteUp"],"url":"https://example.org/posts/2026/11/04/writeup.html","body":"Sample text"}}]});
    sqlx::query("INSERT INTO blog_cache(id,snapshot) VALUES(1,?)")
        .bind(snapshot.to_string())
        .execute(&blog)
        .await
        .unwrap();
    settings::set_setting(&blog, "blog_page_size", "3")
        .await
        .unwrap();

    let app = blog_site::router(blog.clone(), dir.clone(), true);
    let (status, headers, posts) = call(&app, "GET", "/api/blog/posts", "", Value::Null).await;
    assert_eq!(status, 200);
    assert!(!headers["x-blog-revision"].is_empty());
    assert_eq!(posts[0]["title"], "writeup");
    assert_eq!(
        call(&app, "GET", "/api/blog/timeline", "", Value::Null)
            .await
            .2["page_size"],
        3
    );
    let comments = "/api/blog/posts/2026-11-04-writeup/comments";
    let links = "/api/blog/links";
    assert_eq!(
        call(
            &app,
            "POST",
            comments,
            "site_session=not-a-blog-session",
            json!({"body":"No"})
        )
        .await
        .0,
        401
    );
    assert_eq!(
        call(
            &app,
            "POST",
            links,
            "",
            json!({"title":"a","url":"https://a.example","description":""})
        )
        .await
        .0,
        401
    );
    let registration =
        json!({"username":"reader","password":"test-password","confirm_password":"test-password"});
    assert_eq!(
        call(&app, "POST", "/api/blog/register", "", registration.clone())
            .await
            .0,
        201
    );
    assert_eq!(
        call(&app, "POST", "/api/blog/register", "", registration)
            .await
            .0,
        409
    );
    let login = "/api/blog/login";
    assert_eq!(
        call(
            &app,
            "POST",
            login,
            "",
            json!({"username":"reader","password":"wrong-password"})
        )
        .await
        .0,
        401
    );
    let (status, headers, reader) = call(
        &app,
        "POST",
        login,
        "",
        json!({"username":"reader","password":"test-password"}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(reader, json!({"username":"reader","is_admin":false}));
    let set_cookie = headers["set-cookie"].to_str().unwrap();
    for attribute in ["Path=/api/blog", "Secure", "HttpOnly", "SameSite=Strict"] {
        assert!(set_cookie.contains(attribute));
    }
    let cookie = set_cookie.split(';').next().unwrap();
    let token_hash: String = sqlx::query_scalar("SELECT token_hash FROM blog_sessions")
        .fetch_one(&blog)
        .await
        .unwrap();
    assert_eq!(
        token_hash,
        blog::auth::hash_token(cookie.split_once('=').unwrap().1)
    );
    assert_eq!(
        call(&app, "GET", "/api/blog/me", cookie, Value::Null)
            .await
            .2,
        reader
    );

    let cross_site = app
        .clone()
        .oneshot(
            Request::post("/api/blog/logout")
                .header("cookie", cookie)
                .header("sec-fetch-site", "same-site")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cross_site.status(), 403);
    assert_eq!(
        call(
            &app,
            "POST",
            "/api/blog/posts/unknown/comments",
            cookie,
            json!({"body":"hello"})
        )
        .await
        .0,
        404
    );
    assert_eq!(
        call(&app, "POST", comments, cookie, json!({"body":"hello"}))
            .await
            .0,
        201
    );
    assert_eq!(
        call(
            &app,
            "POST",
            comments,
            cookie,
            json!({"body":"hello again"})
        )
        .await
        .0,
        400
    );
    assert_eq!(
        call(
            &app,
            "POST",
            links,
            cookie,
            json!({"title":"site","url":"javascript:alert(1)","description":""})
        )
        .await
        .0,
        400
    );
    assert_eq!(
        call(
            &app,
            "POST",
            links,
            cookie,
            json!({"title":"site","url":"https://blog.example","description":"a friend"})
        )
        .await
        .0,
        201
    );

    let queue_path = "/api/blog/manage/pending";
    let moderation_path = "/api/blog/manage/moderate";
    let status_path = "/api/blog/manage/articles";
    let guestbook = "/api/blog/guestbook";
    let guest_message = json!({"body":"  你好，<b>留言板</b>！  "});
    for invalid in [
        json!({"body":"\n  "}),
        json!({"body":"坏\u{0000}字符"}),
        json!({"body":"字".repeat(1001)}),
    ] {
        assert_eq!(call(&app, "POST", guestbook, "", invalid).await.0, 400);
    }
    let (status, headers, entry) = call(&app, "POST", guestbook, "", guest_message.clone()).await;
    assert_eq!(status, 201);
    assert_eq!(headers["cache-control"], "no-store");
    assert!(!headers.contains_key("set-cookie"));
    assert_eq!(
        call(&app, "POST", guestbook, cookie, guest_message).await.0,
        429
    );
    assert_eq!(entry["body"], "你好，<b>留言板</b>！");
    assert_eq!(entry.as_object().unwrap().len(), 3);
    let id = entry["id"].as_i64().unwrap();
    let delete_guest = format!("/api/blog/manage/guestbook/{id}/delete");
    let first = call(&app, "GET", guestbook, "", Value::Null).await.2;
    assert_eq!(first, json!({"entries":[entry],"next_before":null}));
    assert_eq!(
        call(
            &app,
            "GET",
            &format!("{guestbook}?before={id}"),
            "",
            Value::Null
        )
        .await
        .2["entries"],
        json!([])
    );
    for (method, path, body) in [
        ("GET", queue_path, Value::Null),
        (
            "POST",
            moderation_path,
            json!({"content":"link","id":1,"approved":true}),
        ),
        ("GET", status_path, Value::Null),
        ("POST", status_path, json!({})),
        ("POST", delete_guest.as_str(), json!({})),
    ] {
        assert_eq!(call(&app, method, path, "", body.clone()).await.0, 401);
        assert_eq!(call(&app, method, path, cookie, body).await.0, 403);
    }
    assert!(
        blog_site::set_admin(&blog, "READER", "admin-password".into())
            .await
            .is_err()
    );
    blog_site::set_admin(&blog, "editor", "admin-password".into())
        .await
        .unwrap();
    let (status, admin_headers, admin) = call(
        &app,
        "POST",
        login,
        "",
        json!({"username":"editor","password":"admin-password"}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(admin["is_admin"], true);
    let admin_cookie = admin_headers["set-cookie"]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap();
    let (_, _, overview) = call(&app, "GET", status_path, admin_cookie, Value::Null).await;
    assert_eq!(overview["post_count"], 1);
    assert_eq!(overview["last_auto_sync"], Value::Null);
    let next = overview["next_auto_sync_at"].as_i64().unwrap();
    assert_eq!(next % 86_400, 19 * 3600);
    assert!(next > chrono::Utc::now().timestamp());
    let (status, _, queue) = call(&app, "GET", queue_path, admin_cookie, Value::Null).await;
    assert_eq!(status, 200);
    assert!(queue.get("guestbook").is_none());
    for i in 0..5 {
        let expected = if i < 4 { 201 } else { 429 };
        assert_eq!(
            call(
                &app,
                "POST",
                guestbook,
                "",
                json!({"body": format!("留言 {i}")})
            )
            .await
            .0,
            expected
        );
    }
    for i in 0..31 {
        sqlx::query("INSERT INTO blog_guestbook(body) VALUES(?)")
            .bind(format!("公开留言 {i}"))
            .execute(&blog)
            .await
            .unwrap();
    }
    let first_page = call(&app, "GET", guestbook, "", Value::Null).await.2;
    assert_eq!(first_page["entries"].as_array().unwrap().len(), 30);
    let next = first_page["next_before"].as_i64().unwrap();
    let last_page = call(
        &app,
        "GET",
        &format!("{guestbook}?before={next}"),
        "",
        Value::Null,
    )
    .await
    .2;
    assert_eq!(last_page["entries"].as_array().unwrap().len(), 6);
    assert!(last_page["entries"][0]["id"].as_i64().unwrap() < next);
    assert_eq!(last_page["next_before"], Value::Null);
    let cross_site_delete = app
        .clone()
        .oneshot(
            Request::post(delete_guest.as_str())
                .header("cookie", admin_cookie)
                .header("sec-fetch-site", "cross-site")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cross_site_delete.status(), StatusCode::FORBIDDEN);
    assert_eq!(
        call(&app, "POST", &delete_guest, admin_cookie, json!({}))
            .await
            .0,
        204
    );
    assert_eq!(
        call(&app, "POST", &delete_guest, admin_cookie, json!({}))
            .await
            .0,
        409
    );
    let after_delete = call(
        &app,
        "GET",
        &format!("{guestbook}?before={next}"),
        "",
        Value::Null,
    )
    .await
    .2;
    assert_eq!(after_delete["entries"].as_array().unwrap().len(), 5);
    assert!(
        after_delete["entries"]
            .as_array()
            .unwrap()
            .iter()
            .all(|entry| entry["id"] != id)
    );
    assert!(
        sqlx::query_scalar::<_, bool>(
            "SELECT trim(body)='' AND deleted_at IS NOT NULL FROM blog_guestbook WHERE id=?"
        )
        .bind(id)
        .fetch_one(&blog)
        .await
        .unwrap()
    );
    for (path, content, kind, key) in [
        (comments, Content::Comment, "comment", "comments"),
        (links, Content::Link, "link", "links"),
    ] {
        assert_eq!(call(&app, "GET", path, "", Value::Null).await.2, json!([]));
        let pending: Value =
            serde_json::from_str(&blog_site::submissions(&blog, content).await.unwrap()).unwrap();
        assert_eq!(pending[0]["author"], "reader");
        let id = pending[0]["id"].as_i64().unwrap();
        assert_eq!(queue[key][0]["id"], id);
        let body = json!({"content":kind,"id":id,"approved":true});
        assert_eq!(
            call(&app, "POST", moderation_path, admin_cookie, body.clone())
                .await
                .0,
            204
        );
        assert_eq!(
            call(&app, "POST", moderation_path, admin_cookie, body)
                .await
                .0,
            409
        );
        assert_eq!(
            call(&app, "GET", path, "", Value::Null).await.2[0]["id"],
            id
        );
        blog_site::moderate(&blog, content, id, false)
            .await
            .unwrap();
        assert_eq!(call(&app, "GET", path, "", Value::Null).await.2, json!([]));
    }
    blog_site::set_admin(&blog, "editor", "new-admin-password".into())
        .await
        .unwrap();
    assert_eq!(
        call(&app, "GET", queue_path, admin_cookie, Value::Null)
            .await
            .0,
        401
    );
    assert_eq!(
        call(&app, "POST", "/api/blog/logout", cookie, Value::Null)
            .await
            .0,
        204
    );
    assert_eq!(
        call(&app, "GET", "/api/blog/me", cookie, Value::Null)
            .await
            .2,
        Value::Null
    );
    blog.close().await;
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn site_theme_wallpaper_palettes_and_reset() {
    let dir = std::env::temp_dir().join(format!("blog-theme-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let blog = blog_site::connect(&dir.join("blog.sqlite")).await.unwrap();
    let app = blog_site::router(blog.clone(), dir.clone(), true);

    let (status, _, theme) = call(&app, "GET", "/api/blog/theme", "", Value::Null).await;
    assert_eq!(status, 200);
    assert_eq!(theme["version"], 0);
    assert!(theme["wallpaper"].is_null() && theme["palettes"].is_null());

    blog_site::set_admin(&blog, "editor", "admin-password".into())
        .await
        .unwrap();
    let (_, headers, _) = call(
        &app,
        "POST",
        "/api/blog/login",
        "",
        json!({"username":"editor","password":"admin-password"}),
    )
    .await;
    let admin = headers["set-cookie"]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();

    // 1×1 PNG header is enough for the type sniffing.
    let png = base64::Engine::encode(
        &base64::engine::general_purpose::STANDARD,
        b"\x89PNG\r\n\x1a\nrest-of-image",
    );
    let palettes = json!({"dark":{"bg":"#101010","accent":"#ffb4aa"},"light":{"bg":"#fafafa","accent":"#904a43"}});
    let update = json!({"image":png,"palettes":palettes,"source_color":"#ff0000","scheme":"vibrant","effects":{"blur":8,"dim":60,"glass":80}});

    // Readers cannot change the theme; bad input is rejected.
    assert_eq!(
        call(&app, "POST", "/api/blog/manage/theme", "", update.clone())
            .await
            .0,
        401
    );
    let mut bad = update.clone();
    bad["palettes"]["dark"]["accent"] = json!("red; background:url(x)");
    assert_eq!(
        call(&app, "POST", "/api/blog/manage/theme", &admin, bad)
            .await
            .0,
        400
    );
    let mut bad = update.clone();
    bad["effects"]["glass"] = json!(5);
    assert_eq!(
        call(&app, "POST", "/api/blog/manage/theme", &admin, bad)
            .await
            .0,
        400
    );

    let (status, _, saved) = call(&app, "POST", "/api/blog/manage/theme", &admin, update).await;
    assert_eq!(status, 200);
    let url = saved["wallpaper"].as_str().unwrap().to_string();
    assert_eq!(saved["palettes"]["light"]["accent"], "#904a43");
    assert_eq!(saved["effects"]["blur"], 8);

    let response = app
        .clone()
        .oneshot(Request::builder().uri(&url).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(response.headers()["content-type"], "image/png");
    assert!(
        response.headers()["cache-control"]
            .to_str()
            .unwrap()
            .contains("immutable")
    );

    // Re-colouring without an image keeps the wallpaper under a new version.
    let recolor = json!({"keep_wallpaper":true,"palettes":palettes,"source_color":"#00ff00","scheme":"tonal-spot","effects":{"blur":0,"dim":40,"glass":90}});
    let (_, _, kept) = call(
        &app,
        "POST",
        "/api/blog/manage/theme",
        &admin,
        recolor.clone(),
    )
    .await;
    assert!(kept["version"].as_i64() > saved["version"].as_i64());
    assert!(kept["wallpaper"].is_string());
    let mut dropped = recolor;
    dropped["keep_wallpaper"] = json!(false);
    let (_, _, colour_only) = call(&app, "POST", "/api/blog/manage/theme", &admin, dropped).await;
    assert!(colour_only["wallpaper"].is_null());
    assert_eq!(colour_only["source_color"], "#00ff00");
    assert_eq!(
        call(&app, "GET", "/api/blog/theme/wallpaper", "", Value::Null)
            .await
            .0,
        404
    );

    let (status, _, reset) = call(
        &app,
        "POST",
        "/api/blog/manage/theme/reset",
        &admin,
        json!({}),
    )
    .await;
    assert_eq!(status, 200);
    assert!(reset["palettes"].is_null());
    blog.close().await;
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn html_shell_revalidates_and_hashed_assets_are_immutable() {
    let dir = std::env::temp_dir().join(format!("blog-cache-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(dir.join("assets")).unwrap();
    std::fs::write(dir.join("index.html"), "<!doctype html>").unwrap();
    std::fs::write(dir.join("assets/abc123.js"), "export{}").unwrap();
    let blog = blog_site::connect(&dir.join("blog.sqlite")).await.unwrap();
    let app = blog_site::router(blog.clone(), dir.clone(), true);
    let header = |path: &'static str| {
        let app = app.clone();
        async move {
            let response = app
                .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
                .await
                .unwrap();
            (
                response.status(),
                response
                    .headers()
                    .get("cache-control")
                    .map(|v| v.to_str().unwrap().to_string()),
            )
        }
    };
    assert_eq!(header("/").await, (StatusCode::OK, Some("no-cache".into())));
    assert_eq!(header("/guestbook").await.1.as_deref(), Some("no-cache"));
    assert!(
        header("/assets/abc123.js")
            .await
            .1
            .unwrap()
            .contains("immutable")
    );
    // A missing asset must not be cached for a year.
    let (status, cache) = header("/assets/missing.js").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(cache.is_none());
    assert_eq!(
        header("/api/blog/theme").await.1.as_deref(),
        Some("no-store")
    );
    blog.close().await;
    std::fs::remove_dir_all(dir).unwrap();
}
