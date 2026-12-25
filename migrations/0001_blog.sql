CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE blog_cache (id INTEGER PRIMARY KEY CHECK(id=1), snapshot TEXT NOT NULL);
CREATE TABLE blog_users (
    id INTEGER PRIMARY KEY,
    username TEXT NOT NULL UNIQUE COLLATE NOCASE,
    password_hash TEXT NOT NULL
);
CREATE TABLE blog_sessions (
    token_hash TEXT PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES blog_users(id) ON DELETE CASCADE,
    expires_at INTEGER NOT NULL
);
CREATE INDEX blog_sessions_expiry ON blog_sessions(expires_at);
CREATE TABLE blog_comments (
    id INTEGER PRIMARY KEY,
    slug TEXT NOT NULL,
    user_id INTEGER NOT NULL REFERENCES blog_users(id) ON DELETE CASCADE,
    body TEXT NOT NULL,
    created_at INTEGER NOT NULL DEFAULT (unixepoch()),
    status TEXT NOT NULL DEFAULT 'pending' CHECK(status IN ('pending','approved','rejected'))
);
CREATE INDEX blog_comments_public ON blog_comments(slug,status,id);
CREATE INDEX blog_comments_author ON blog_comments(user_id,created_at);
CREATE TABLE blog_links (
    id INTEGER PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES blog_users(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    url TEXT NOT NULL,
    description TEXT NOT NULL,
    created_at INTEGER NOT NULL DEFAULT (unixepoch()),
    status TEXT NOT NULL DEFAULT 'pending' CHECK(status IN ('pending','approved','rejected')),
    UNIQUE(user_id,url)
);
CREATE INDEX blog_links_author ON blog_links(user_id,created_at);
