CREATE TABLE frontier_dispositions (
    crawl TEXT NOT NULL,
    screen TEXT NOT NULL,
    action TEXT NOT NULL,
    observation TEXT NOT NULL REFERENCES observations(digest),
    reason TEXT NOT NULL CHECK (length(trim(reason)) > 0),
    evidence TEXT NOT NULL CHECK (json_valid(evidence)),
    PRIMARY KEY (crawl, screen, action, observation),
    FOREIGN KEY (crawl, screen, action) REFERENCES interactions(crawl, screen, action)
);
