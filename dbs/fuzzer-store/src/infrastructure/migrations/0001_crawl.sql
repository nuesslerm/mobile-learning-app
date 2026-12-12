CREATE TABLE fixtures (
    id TEXT NOT NULL,
    platform TEXT NOT NULL,
    PRIMARY KEY (id, platform)
);
CREATE TABLE builds (id TEXT PRIMARY KEY NOT NULL);
CREATE TABLE crawls (
    id TEXT PRIMARY KEY NOT NULL,
    fixture TEXT NOT NULL,
    platform TEXT NOT NULL,
    build TEXT NOT NULL REFERENCES builds(id),
    start TEXT,
    graph TEXT NOT NULL,
    UNIQUE (fixture, platform, build),
    FOREIGN KEY (fixture, platform) REFERENCES fixtures(id, platform)
);
CREATE TABLE snapshots (
    crawl TEXT NOT NULL REFERENCES crawls(id),
    fingerprint TEXT NOT NULL,
    identity TEXT NOT NULL,
    observation TEXT,
    screenshot TEXT,
    PRIMARY KEY (crawl, fingerprint)
);
CREATE TABLE observations (
    digest TEXT PRIMARY KEY NOT NULL,
    hierarchy TEXT NOT NULL
);
CREATE TABLE interactions (
    crawl TEXT NOT NULL,
    screen TEXT NOT NULL,
    action TEXT NOT NULL,
    definition TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('pending', 'occluded', 'blocked', 'verified')),
    reason TEXT,
    PRIMARY KEY (crawl, screen, action),
    FOREIGN KEY (crawl, screen) REFERENCES snapshots(crawl, fingerprint)
);
CREATE TABLE transitions (
    crawl TEXT NOT NULL,
    source TEXT NOT NULL,
    action TEXT NOT NULL,
    destination TEXT NOT NULL,
    evidence TEXT NOT NULL,
    before_screenshot TEXT,
    after_screenshot TEXT,
    PRIMARY KEY (crawl, source, action, destination),
    FOREIGN KEY (crawl, source, action) REFERENCES interactions(crawl, screen, action),
    FOREIGN KEY (crawl, destination) REFERENCES snapshots(crawl, fingerprint)
);
CREATE TABLE paths (
    crawl TEXT NOT NULL REFERENCES crawls(id),
    id TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('recorded', 'shortest', 'journey')),
    name TEXT,
    destination TEXT NOT NULL,
    completion TEXT,
    PRIMARY KEY (crawl, id),
    FOREIGN KEY (crawl, destination) REFERENCES snapshots(crawl, fingerprint)
);
CREATE TABLE path_steps (
    crawl TEXT NOT NULL,
    path TEXT NOT NULL,
    position INTEGER NOT NULL,
    source TEXT NOT NULL,
    action TEXT NOT NULL,
    destination TEXT NOT NULL,
    PRIMARY KEY (crawl, path, position),
    FOREIGN KEY (crawl, path) REFERENCES paths(crawl, id)
);
CREATE TABLE runs (
    id TEXT PRIMARY KEY NOT NULL,
    crawl TEXT NOT NULL REFERENCES crawls(id),
    kind TEXT NOT NULL CHECK (kind IN ('crawl', 'replay')),
    verdict TEXT NOT NULL,
    duration_ms INTEGER,
    report TEXT NOT NULL
);
CREATE TABLE recordings (
    run TEXT NOT NULL REFERENCES runs(id),
    file TEXT NOT NULL,
    bundle TEXT,
    PRIMARY KEY (run, file)
);
CREATE TABLE imports (
    digest TEXT PRIMARY KEY NOT NULL,
    crawl TEXT NOT NULL REFERENCES crawls(id)
);
CREATE INDEX paths_by_name ON paths (crawl, name, kind);
CREATE INDEX runs_by_crawl ON runs (crawl, kind);
