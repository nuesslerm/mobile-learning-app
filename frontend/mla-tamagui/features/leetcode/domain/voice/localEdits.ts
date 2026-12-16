import { highlightForOverlay } from '../editor/overlayHighlight';
import type { EditAlternative } from './commands';

/**
 * Edits that can be resolved from the transcript alone, without an LLM.
 *
 * A rename is mechanical: the transcript names the old symbol and the new one,
 * and the buffer says where it is. Sending it to the planner buys nothing and
 * costs the whole planning round trip -- measured against the deployed planner,
 * rename requests came back in 6.8s, 8.8s and 11.2s, and the same planner took
 * 20.5-75.7s on larger requests. Resolving it here is immediate.
 *
 * Deliberately narrow. This is a fast path, not a parser: anything that is not
 * unmistakably a rename returns null and goes to the planner as before, because
 * a wrong local guess is far worse than a slow correct answer.
 */
const RENAME_PATTERNS: RegExp[] = [
  // "rename the variable left to low", "rename left to low everywhere".
  // `re name` / `we name` are there because that is what whisper actually
  // produces: a live run of "rename the variable right to high everywhere"
  // came back as "We name the variable right to high everywhere", which the
  // strict spelling missed -- and a fast path that misses is just latency.
  /\b(?:rename|re[- ]name|we name)\s+(?:the\s+)?(?:variable\s+|symbol\s+|function\s+)?["']?([A-Za-z_][A-Za-z0-9_]*(?:\s+[a-z]+){0,2})["']?\s+to\s+["']?([A-Za-z_][A-Za-z0-9_]*)["']?/i,
  // "call the variable left low instead"
  /\bcall\s+(?:the\s+)?(?:variable\s+|symbol\s+)?["']?([A-Za-z_][A-Za-z0-9_]*)["']?\s+["']?([A-Za-z_][A-Za-z0-9_]*)["']?\s+instead\b/i,
];

function codeIdentifiers(code: string, language: string): Map<string, number> {
  const positions = new Map<string, number>();
  let offset = 0;
  for (const token of highlightForOverlay(code, language.startsWith('python') ? 'python' : 'javascript')) {
    if (token.kind === 'text' || token.kind === 'function' || token.kind === 'type') {
      for (const match of token.text.matchAll(/[A-Za-z_$][\w$]*/g)) {
        const name = match[0];
        if (!positions.has(name)) positions.set(name, offset + match.index);
      }
    }
    offset += token.text.length;
  }
  return positions;
}

const NOT_RENAMEABLE = new Set([
  'and', 'as', 'assert', 'async', 'await', 'break', 'class', 'continue', 'def', 'del', 'elif', 'else',
  'except', 'finally', 'for', 'from', 'global', 'if', 'import', 'in', 'is', 'lambda', 'nonlocal', 'not',
  'or', 'pass', 'raise', 'return', 'try', 'while', 'with', 'yield', 'True', 'False', 'None', 'self',
  'len', 'range', 'enumerate', 'print', 'str', 'int', 'float', 'list', 'dict', 'set', 'tuple', 'bool',
  'max', 'min', 'sum', 'abs', 'sorted', 'reversed', 'zip', 'map', 'filter', 'any', 'all', 'List', 'Dict',
  'Optional',
]);

/** A rough English sound key, so "scene" meets `seen`: whisper spells a homophone as the commoner word. */
export function soundKey(word: string): string {
  const w = word
    .toLowerCase()
    .replace(/[^a-z]/g, '')
    .replace(/^kn/, 'n')
    .replace(/^wr/, 'r')
    .replace(/^wh/, 'w')
    .replace(/sch/g, 'sk')
    .replace(/sc(?=[eiy])/g, 's')
    .replace(/igh/g, 'i')
    .replace(/ph/g, 'f')
    .replace(/ck/g, 'k')
    .replace(/qu/g, 'kw')
    .replace(/c(?=[eiy])/g, 's')
    .replace(/[cq]/g, 'k')
    .replace(/x/g, 'ks')
    .replace(/z/g, 's');
  if (!w) return '';
  const rest = w.slice(1).replace(/[aeiouyh]/g, '');
  return (w[0] + rest).replace(/(.)\1+/g, '$1');
}

function editDistance(a: string, b: string): number {
  const row = Array.from({ length: b.length + 1 }, (_, j) => j);
  for (let i = 1; i <= a.length; i++) {
    let diagonal = row[0];
    row[0] = i;
    for (let j = 1; j <= b.length; j++) {
      const above = row[j];
      row[j] = Math.min(row[j] + 1, row[j - 1] + 1, diagonal + (a[i - 1] === b[j - 1] ? 0 : 1));
      diagonal = above;
    }
  }
  return row[b.length];
}

/** The one buffer name that sounds like `heard`, within two edits; ambiguity goes to the planner. */
function soundAlikeIdentifier(identifiers: Map<string, number>, heard: string): string | null {
  const key = soundKey(heard);
  const lower = heard.toLowerCase();
  const matches = [...identifiers.keys()].filter(
    (name) => !NOT_RENAMEABLE.has(name) && soundKey(name) === key && editDistance(name.toLowerCase(), lower) <= 2
  );
  return matches.length === 1 ? matches[0] : null;
}

const TRAILING_FILLER = new Set(['everywhere', 'instead', 'please', 'now', 'too', 'again', 'there', 'here', 'throughout']);

/** Whisper splits compounds ("lookup" comes back as "look up"): one bare word closing the sentence belongs to the name. */
function joinedTail(suffix: string, match: RegExpExecArray): string {
  if (/["']$/.test(match[0])) return '';
  const tail = /^\s+([a-z]+)\s*[.!?]?\s*$/.exec(suffix);
  return tail && !TRAILING_FILLER.has(tail[1]) ? tail[1] : '';
}

/** The buffer name a heard phrase stands for: "max area" is `max_area` or `maxArea`; one word may be a homophone. */
function spokenIdentifier(identifiers: Map<string, number>, heard: string): string | null {
  const words = heard.trim().split(/\s+/);
  if (words.length === 1) return identifiers.has(heard) ? heard : soundAlikeIdentifier(identifiers, heard);
  const camel = words[0] + words.slice(1).map((w) => w[0].toUpperCase() + w.slice(1)).join('');
  return [words.join('_'), camel, words.join('')].find((name) => identifiers.has(name)) ?? null;
}

export function parseLocalEdit(
  transcript: string,
  code: string,
  language = 'python3',
): EditAlternative | null {
  for (const pattern of RENAME_PATTERNS) {
    const match = pattern.exec(transcript);
    if (!match) continue;
    const [, heardName, spokenName] = match;
    if (!heardName || !spokenName) continue;
    const suffix = transcript.slice(match.index + match[0].length);
    if (/^\s*[,;]?\s*(?:and|then)\b/i.test(suffix)) continue;
    const newName = spokenName + joinedTail(suffix, match);
    // The symbol has to be in the buffer, or the fast path is a silent no-op; a homophone of it counts.
    const identifiers = codeIdentifiers(code, language);
    const oldName = spokenIdentifier(identifiers, heardName);
    const position = oldName ? identifiers.get(oldName) : undefined;
    if (!oldName || oldName === newName || position === undefined) continue;

    return {
      id: 'local-rename',
      label: `Rename ${oldName} to ${newName}`,
      summary: `Renames every occurrence of \`${oldName}\` to \`${newName}\`. Resolved locally, without the planner.`,
      confidence: 0.99,
      commands: [{ type: 'renameSymbol', position, newName }],
      valid: true,
    };
  }
  return null;
}
