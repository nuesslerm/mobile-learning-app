/** Splits a shell command into the simple commands it would run, including substitutions and heredoc-free bodies. */
export function splitCommands(command) {
  const segments = [];
  parse(command, 0, null, segments);
  return segments;
}

function parse(src, start, closer, segments) {
  let tokens = [];
  let word = null;
  let dropNextWord = false;
  let depth = 0;
  const pendingHeredocs = [];
  const flushWord = () => {
    if (word !== null && !dropNextWord) tokens.push(word);
    if (word !== null) dropNextWord = false;
    word = null;
  };
  const flushSegment = () => {
    flushWord();
    if (tokens.length > 0) segments.push(tokens);
    tokens = [];
  };
  const substitution = (from, close) => {
    const end = parse(src, from, close, segments);
    word = (word ?? '') + '$()';
    return end;
  };

  let i = start;
  while (i < src.length) {
    const c = src[i];
    const two = src.slice(i, i + 2);
    if (closer && c === closer && (closer === '`' || depth === 0)) {
      flushSegment();
      return i;
    }
    if (c === '\\') {
      if (src[i + 1] !== '\n') word = (word ?? '') + (src[i + 1] ?? '');
      i += 2;
    } else if (c === "'") {
      const end = src.indexOf("'", i + 1);
      if (end === -1) return finishUnclosed(src, segments);
      word = (word ?? '') + src.slice(i + 1, end);
      i = end + 1;
    } else if (c === '"') {
      word = word ?? '';
      i++;
      while (i < src.length && src[i] !== '"') {
        if (src[i] === '\\' && '"\\$`'.includes(src[i + 1] ?? '')) {
          word += src[i + 1];
          i += 2;
        } else if (src.startsWith('$(', i)) {
          i = substitution(i + 2, ')') + 1;
        } else if (src[i] === '`') {
          i = substitution(i + 1, '`') + 1;
        } else {
          word += src[i++];
        }
      }
      if (i >= src.length) return finishUnclosed(src, segments);
      i++;
    } else if (two === '$(' || two === '<(' || two === '>(') {
      if (two !== '$(') flushWord();
      i = substitution(i + 2, ')') + 1;
      if (two !== '$(') word = null;
    } else if (c === '`') {
      i = substitution(i + 1, '`') + 1;
    } else if (c === '#' && word === null) {
      while (i < src.length && src[i] !== '\n') i++;
    } else if (c === '\n') {
      flushSegment();
      i = skipHeredocBodies(src, i + 1, pendingHeredocs.splice(0));
    } else if (two === '&&' || two === '||' || two === '|&' || two === ';;') {
      flushSegment();
      i += 2;
    } else if (two === '&>' || c === '>' || c === '<') {
      if (word !== null && /^\d+$/.test(word)) word = null;
      flushWord();
      if (src.startsWith('<<<', i)) i += 3;
      else if (two === '<<') {
        i += src[i + 2] === '-' ? 3 : 2;
        const delim = /^\s*(['"]?)([^\s'";|&<>()]+)\1/.exec(src.slice(i));
        if (delim) {
          pendingHeredocs.push(delim[2]);
          i += delim[0].length;
        }
        continue;
      } else i += two === '&>' || two === '>>' || two === '>&' || two === '<&' || two === '>|' ? 2 : 1;
      if (src[i] === '&' || src[i - 1] === '&') {
        while (/[\d-]/.test(src[i] ?? '')) i++;
        continue;
      }
      dropNextWord = true;
    } else if (c === '|' || c === '&' || c === ';') {
      flushSegment();
      i++;
    } else if (c === '(' || c === ')') {
      if (c === '(') depth++;
      else depth--;
      flushSegment();
      i++;
    } else if (c === ' ' || c === '\t') {
      flushWord();
      i++;
    } else {
      word = (word ?? '') + c;
      i++;
    }
  }
  flushSegment();
  return i;
}

function skipHeredocBodies(src, from, delimiters) {
  let i = from;
  for (const delim of delimiters) {
    while (i < src.length) {
      const eol = src.indexOf('\n', i);
      const line = src.slice(i, eol === -1 ? src.length : eol);
      i = eol === -1 ? src.length : eol + 1;
      if (line.trim() === delim) break;
    }
  }
  return i;
}

// Unbalanced quotes: the shell would refuse it too, so match on the raw text as one opaque word.
function finishUnclosed(src, segments) {
  segments.length = 0;
  segments.push([src]);
  return src.length;
}

const SUDO_VALUE_OPTS = new Set(['-u', '-g', '-C', '-D', '-h', '-p', '-r', '-t', '-T', '-U']);
const ENV_VALUE_OPTS = new Set(['-u', '--unset', '-C', '--chdir', '-S', '--split-string']);
const ASSIGNMENT = /^[A-Za-z_][A-Za-z0-9_]*=/;

/** Drops what only launches the real command: `VAR=x`, sudo, env, command, rtk, `{`, `!`. */
export function stripWrappers(tokens) {
  let t = tokens;
  for (let guard = 0; guard < 20 && t.length > 0; guard++) {
    const head = t[0];
    if (ASSIGNMENT.test(head) || head === '{' || head === '!' || head === 'rtk') t = t.slice(1);
    else if (head === 'sudo') t = skipOptions(t.slice(1), SUDO_VALUE_OPTS);
    else if (head === 'env') t = skipOptions(t.slice(1), ENV_VALUE_OPTS);
    else if (head === 'command') t = skipOptions(t.slice(1), new Set());
    else break;
  }
  return t;
}

function skipOptions(tokens, valueOpts) {
  let i = 0;
  while (i < tokens.length && tokens[i].startsWith('-')) {
    if (tokens[i] === '--') return tokens.slice(i + 1);
    i += valueOpts.has(tokens[i]) ? 2 : 1;
  }
  return tokens.slice(i);
}

const SHELLS = new Set(['bash', 'sh', 'zsh', 'dash']);

/** Every simple command the string runs, wrappers stripped, `bash -c`/`eval` bodies expanded. */
export function commandsIn(command, depth = 0) {
  return splitCommands(command).flatMap((raw) => {
    const tokens = stripWrappers(raw);
    if (tokens.length === 0) return [];
    const self = [{ raw, tokens }];
    if (depth > 4) return self;
    const name = basename(tokens[0]);
    const c = tokens.findIndex((t, i) => i > 0 && /^-[a-z]*c[a-z]*$/.test(t));
    if (SHELLS.has(name) && c !== -1 && tokens[c + 1] !== undefined) {
      return [...self, ...commandsIn(tokens[c + 1], depth + 1)];
    }
    if (name === 'eval') return [...self, ...commandsIn(tokens.slice(1).join(' '), depth + 1)];
    return self;
  });
}


export const basename = (token) => token.split('/').pop() ?? token;
