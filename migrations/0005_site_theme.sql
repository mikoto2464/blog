-- Site appearance: optional wallpaper, Material palettes derived from it (or
-- from a chosen seed colour) and backdrop effects. No row = built-in theme.
CREATE TABLE site_theme (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    version INTEGER NOT NULL,
    wallpaper BLOB,
    wallpaper_mime TEXT,
    palettes TEXT NOT NULL,
    source_color TEXT,
    scheme TEXT,
    effects TEXT NOT NULL,
    CHECK ((wallpaper IS NULL) = (wallpaper_mime IS NULL))
);
