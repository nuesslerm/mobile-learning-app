ALTER TABLE snapshots ADD COLUMN screenshot_sha256 TEXT;
CREATE TABLE screenshot_archives (
    id TEXT PRIMARY KEY NOT NULL,
    archive_sha256 TEXT NOT NULL,
    bytes INTEGER NOT NULL
);
CREATE TABLE screenshot_archive_runs (
    archive TEXT NOT NULL REFERENCES screenshot_archives(id),
    run TEXT NOT NULL REFERENCES runs(id),
    PRIMARY KEY (archive, run)
);
CREATE TABLE screenshot_members (
    archive TEXT NOT NULL REFERENCES screenshot_archives(id),
    source TEXT NOT NULL,
    member TEXT NOT NULL,
    width INTEGER NOT NULL,
    height INTEGER NOT NULL,
    sha256 TEXT NOT NULL,
    source_sha256 TEXT NOT NULL,
    PRIMARY KEY (archive, source)
);
CREATE INDEX screenshot_member_by_source ON screenshot_members(source);
