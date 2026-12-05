#!/bin/sh

branch=${2:-$(git symbolic-ref --quiet HEAD)}
case "$branch" in
  dev|refs/heads/dev)
    printf '%s\n' "Rebasing dev is disabled. Fetch origin/dev, merge if needed, then push." >&2
    exit 1
    ;;
esac
