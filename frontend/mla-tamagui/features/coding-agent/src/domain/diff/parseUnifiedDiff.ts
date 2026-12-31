// features/coding-agent/src/domain/diff/parseUnifiedDiff.ts
//
// Pure parser for unified-diff text. Returns the shape the contract promises:
// `ParsedDiffFile[] {path, oldPath?, additions, deletions, hunks: {header,
// lines: {kind: add|del|ctx, text, oldNo?, newNo?}[]}[]}`. Recognises
// `diff --git a/X b/Y` file headers, the `---`/`+++` path lines (including
// `/dev/null` for added/removed files), `@@ -a,b +c,d @@` hunk headers, and
// the per-line markers (`+`, `-`, ` `). Renames (`rename from` / `rename to`
// inside a `diff --git`) keep `oldPath`. Binary files surface as a file
// entry with an empty `hunks` array and zero counts. Malformed hunk headers
// abort the current file rather than throwing — the next `diff --git` still
// parses cleanly.

type ParsedDiffLineKind = 'add' | 'del' | 'ctx';

interface ParsedDiffLine {
  kind: ParsedDiffLineKind;
  text: string;
  oldNo?: number;
  newNo?: number;
}

interface ParsedDiffHunk {
  header: string;
  lines: ParsedDiffLine[];
}

export interface ParsedDiffFile {
  path: string;
  oldPath?: string;
  additions: number;
  deletions: number;
  hunks: ParsedDiffHunk[];
}

const HUNK_HEADER = /^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@/;
const GIT_HEADER = /^diff --git a\/(.+) b\/(.+)$/;
const RENAME_FROM = /^rename from (.+)$/;
const RENAME_TO = /^rename to (.+)$/;

function stripGitPrefix(rawPath: string): string {
  return rawPath.replace(/^a\//, '').replace(/^b\//, '');
}

function pushFile(
  files: ParsedDiffFile[],
  current: ParsedDiffFile | null
): void {
  if (current === null) {
    return;
  }
  if (
    current.path.length > 0 ||
    current.oldPath !== undefined ||
    current.hunks.length > 0
  ) {
    files.push(current);
  }
}

function startFile(line: string): ParsedDiffFile {
  const match = GIT_HEADER.exec(line);
  const oldPath = stripGitPrefix(match?.[1] ?? '');
  return {
    path: stripGitPrefix(match?.[2] ?? ''),
    ...(oldPath.length > 0 ? { oldPath } : {}),
    additions: 0,
    deletions: 0,
    hunks: [],
  };
}

function readOldPath(file: ParsedDiffFile, rawPath: string): void {
  if (rawPath === '/dev/null') {
    delete file.oldPath;
    return;
  }
  const oldPath = stripGitPrefix(rawPath);
  if (oldPath.length === 0) {
    return;
  }
  file.oldPath = oldPath;
  if (file.path.length === 0) {
    file.path = oldPath;
  }
}

/** Reads a line that names one of the file's paths; false when `line` is another kind of line. */
function readPathLine(file: ParsedDiffFile, line: string): boolean {
  const renamedFrom = RENAME_FROM.exec(line);
  if (renamedFrom) {
    file.oldPath = stripGitPrefix(renamedFrom[1] ?? '') || file.oldPath;
    return true;
  }
  const renamedTo = RENAME_TO.exec(line);
  if (renamedTo) {
    file.path = stripGitPrefix(renamedTo[1] ?? '') || file.path;
    return true;
  }
  if (line.startsWith('--- ')) {
    readOldPath(file, line.slice(4).trim());
    return true;
  }
  if (line.startsWith('+++ ')) {
    const newPath = line.slice(4).trim();
    if (newPath !== '/dev/null') {
      file.path = stripGitPrefix(newPath) || file.path;
    }
    return true;
  }
  return false;
}

/** The hunk whose header is `lines[at]`, read for as many lines as the header counts; null when the header is malformed. */
function readHunk(lines: readonly string[], at: number): ParsedDiffHunk | null {
  const header = lines[at] ?? '';
  const match = HUNK_HEADER.exec(header);
  if (!match) {
    return null;
  }
  let [oldNo, oldLeft, newNo, newLeft] = [match[1], match[2], match[3], match[4]].map((part) => Number.parseInt(part ?? '1', 10)) as [number, number, number, number];
  if (![oldNo, oldLeft, newNo, newLeft].every(Number.isFinite)) {
    return null;
  }
  const hunk: ParsedDiffHunk = { header, lines: [] };
  for (let index = at + 1; index < lines.length && (oldLeft > 0 || newLeft > 0); index += 1) {
    const line = lines[index] ?? '';
    const marker = line[0] ?? ' ';
    const text = line.slice(1);
    if (marker === '+') {
      hunk.lines.push({ kind: 'add', text, newNo });
    } else if (marker === '-') {
      hunk.lines.push({ kind: 'del', text, oldNo });
    } else if (marker === ' ') {
      hunk.lines.push({ kind: 'ctx', text, oldNo, newNo });
    } else {
      break;
    }
    if (marker !== '+') {
      oldNo += 1;
      oldLeft -= 1;
    }
    if (marker !== '-') {
      newNo += 1;
      newLeft -= 1;
    }
  }
  return hunk;
}

export function parseUnifiedDiff(text: string): ParsedDiffFile[] {
  const lines = text.replace(/\r\n/g, '\n').split('\n');
  const files: ParsedDiffFile[] = [];
  let current: ParsedDiffFile | null = null;
  let malformed = false;

  for (let index = 0; index < lines.length; index += 1) {
    const line = lines[index] ?? '';
    if (line.startsWith('diff --git ')) {
      if (!malformed) {
        pushFile(files, current);
      }
      current = startFile(line);
      malformed = false;
      continue;
    }
    if (current === null) {
      continue;
    }
    if (line.startsWith('Binary files ')) {
      pushFile(files, current);
      current = null;
      malformed = false;
      continue;
    }
    if (readPathLine(current, line) || malformed || !line.startsWith('@@')) {
      continue;
    }
    const hunk = readHunk(lines, index);
    if (hunk === null) {
      malformed = true;
      continue;
    }
    current.hunks.push(hunk);
    current.additions += hunk.lines.filter((l) => l.kind === 'add').length;
    current.deletions += hunk.lines.filter((l) => l.kind === 'del').length;
    index += hunk.lines.length;
  }

  pushFile(files, current);
  return files;
}
