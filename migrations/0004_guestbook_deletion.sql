ALTER TABLE blog_guestbook ADD COLUMN deleted_at INTEGER;
CREATE INDEX blog_guestbook_visible ON blog_guestbook(id) WHERE deleted_at IS NULL;
