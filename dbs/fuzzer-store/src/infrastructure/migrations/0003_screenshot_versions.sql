CREATE TABLE screenshot_members_rekeyed (
    archive TEXT NOT NULL REFERENCES screenshot_archives(id),
    source TEXT NOT NULL,
    member TEXT NOT NULL,
    width INTEGER NOT NULL,
    height INTEGER NOT NULL,
    sha256 TEXT NOT NULL,
    source_sha256 TEXT NOT NULL,
    PRIMARY KEY ({primary_key})
);
INSERT INTO screenshot_members_rekeyed SELECT * FROM screenshot_members;
DROP TABLE screenshot_members;
ALTER TABLE screenshot_members_rekeyed RENAME TO screenshot_members;
CREATE INDEX screenshot_member_by_source ON screenshot_members(source, source_sha256);
