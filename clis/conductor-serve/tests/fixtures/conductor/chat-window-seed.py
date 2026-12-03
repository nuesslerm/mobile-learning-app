"""Prepare a fresh, synthetic seed for the pinned Conductor chat fixture."""

import argparse
from contextlib import closing
import json
import os
from pathlib import Path
import sqlite3
import subprocess
from uuid import uuid4


HERE = Path(__file__).resolve().parent


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, help="new directory for the synthetic seed")
    parser.add_argument("--app", type=Path, default=Path("/Applications/Conductor.app"))
    args = parser.parse_args()
    os.umask(0o077)
    root = args.root.resolve()
    root.mkdir(mode=0o700)
    profile = root / "profile"
    repository = root / "conductor-fixture"
    with (root / "prepare.json").open("w") as report:
        subprocess.run(["wf", "mimic", "electron", "conductor", "prepare", profile, "--app", args.app],
                       check=True, stdout=report)
    with (root / "startup.json").open("w") as report:
        subprocess.run(
            ["wf", "mimic", "electron", "conductor", "run", "reference", profile, HERE / "desktop-startup.lua",
             "--offscreen", "--out", root / "startup"],
            check=True, stdout=report,
        )
    subprocess.run(["git", "init", "--quiet", "-b", "main", repository], check=True)
    (repository / "README.md").write_text("Synthetic Conductor chat fixture\n")
    subprocess.run(["git", "add", "README.md"], cwd=repository, check=True)
    subprocess.run(
        ["git", "-c", "user.name=Fixture User", "-c", "user.email=fixture@example.invalid",
         "-c", "commit.gpgsign=false", "commit", "--quiet", "-m", "Create synthetic chat fixture"],
        cwd=repository, check=True,
    )
    subprocess.run(["git", "branch", "fixture-target"], cwd=repository, check=True)
    database = (profile / "native" / "conductor.db").resolve(strict=True)
    if not database.is_relative_to(profile):
        raise ValueError("The native database must be inside the disposable profile")
    with closing(sqlite3.connect(database)) as db, db:
        if db.execute("SELECT COUNT(*) FROM repos").fetchone() != (0,):
            raise ValueError("The newly prepared profile must have no repositories")
        db.execute(
            """INSERT INTO repos (id, remote_url, name, default_branch, root_path, remote, storage_version)
               VALUES (?, ?, 'conductor-fixture', 'main', ?, 'origin', 3)""",
            (str(uuid4()), str(repository), str(repository)),
        )
        db.execute(
            """INSERT OR REPLACE INTO settings (key, value, created_at, value_changed_at, updated_at)
               VALUES ('branch_prefix_type', 'none', datetime('now'), datetime('now'), datetime('now'))"""
        )
    (profile / "native" / "secrets.json").write_text(
        json.dumps({"conductor_api_token": "fx-chat-window"})
    )
    print(json.dumps({"ok": True, "profile": str(profile), "repository": str(repository)}))


if __name__ == "__main__":
    main()
