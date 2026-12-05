CREATE TABLE IF NOT EXISTS companion_profiles (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    tagline TEXT NOT NULL DEFAULT '',
    description TEXT NOT NULL DEFAULT '',
    personality TEXT NOT NULL DEFAULT '',
    tags TEXT NOT NULL DEFAULT '',
    avatar_path TEXT,
    voice_id TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_companion_profiles_updated_at
    ON companion_profiles(updated_at DESC);
