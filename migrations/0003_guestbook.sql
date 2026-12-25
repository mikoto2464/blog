CREATE TABLE blog_guestbook (
    id INTEGER PRIMARY KEY,
    body TEXT NOT NULL CHECK(length(body) BETWEEN 1 AND 1000),
    created_at INTEGER NOT NULL DEFAULT (unixepoch())
);
CREATE INDEX blog_guestbook_created ON blog_guestbook(created_at);
