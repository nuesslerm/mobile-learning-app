import { describe, expect, it } from 'vitest';

import { splitCommands, stripWrappers } from '../commands.mjs';

describe('given a compound shell command', () => {
  it.each([
    ['echo a && xcrun simctl boot X', [['echo', 'a'], ['xcrun', 'simctl', 'boot', 'X']]],
    ['false || b; c | d & e', [['false'], ['b'], ['c'], ['d'], ['e']]],
    ['echo "a && b"', [['echo', 'a && b']]],
    ["echo 'a;b' 2>&1 > /tmp/x", [['echo', 'a;b']]],
    ['echo "$(git reset --hard)"', [['git', 'reset', '--hard'], ['echo', '$()']]],
    ['diff <(git show HEAD) x', [['git', 'show', 'HEAD'], ['diff', 'x']]],
    ['', []],
  ])('when %j is split, then each simple command is its own segment', (command, expected) => {
    expect(splitCommands(command)).toEqual(expected);
  });

  it('when a heredoc body mentions a dangerous command, then the body is not treated as commands', () => {
    const command = "git commit -F - <<'EOF'\ngit reset --hard\nEOF\ngit status";
    expect(splitCommands(command)).toEqual([['git', 'commit', '-F', '-'], ['git', 'status']]);
  });

  it.each([
    [['sudo', '-u', 'root', 'git', 'push'], ['git', 'push']],
    [['env', 'FOO=1', 'git', 'push'], ['git', 'push']],
    [['FOO=1', 'BAR=2', 'command', 'rtk', 'git', 'push'], ['git', 'push']],
    [['git', 'push'], ['git', 'push']],
  ])('when wrappers %j are stripped, then the real command remains', (tokens, expected) => {
    expect(stripWrappers(tokens)).toEqual(expected);
  });
});
