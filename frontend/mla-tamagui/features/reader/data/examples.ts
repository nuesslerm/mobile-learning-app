import { parents, indexed, wordLadder } from './wordLadder';
import type { Demo } from '../domain/ports';
import type { Turn } from '../domain/journal';
import type { CodeSection, Approach } from '../domain/answer';

const rebuild: CodeSection = {
  step: 'reconstruct',
  note: 'One predecessor per word is enough for one representative path.',
  lines: [
    'def rebuild(end, parent):',
    '  path = []',
    '  while end is not None:',
    '    path.append(end)',
    '    end = parent[end]',
    '  return path[::-1]',
  ],
  pseudo: [
    'FUNCTION Rebuild(end, parent):',
    '  path <- []',
    '  WHILE end IS NOT NONE DO',
    '    APPEND end TO path',
    '    end <- parent[end]',
    '  END WHILE',
    '  RETURN REVERSE(path)',
    'END FUNCTION',
  ],
  highlighted: [4, 5],
  pseudoHighlights: [4, 6],
};

function summed(single: boolean, approach: Approach): Approach {
  const one = single ? ['  parent = {start: None}'] : [];
  const step: CodeSection = {
    step: 'find',
    note: 'Only retire a layer after every route into its words has been counted.',
    lines: [
      'def count(start, end, words):',
      '  ways = {start: 1}',
      ...one,
      '  unused = set(words)',
      '  layer = {start}',
      '  while layer:',
      '    if end in layer:',
      single ? '      return ways[end], rebuild(end, parent)' : '      return ways[end]',
      '    unused -= layer',
      '    following = set()',
      '    for word in layer:',
      '      for nxt in neighbors(word, unused):',
      '        # Each prefix extends to this neighbor.',
      '        ways[nxt] = ways.get(nxt, 0) + ways[word]',
      ...(single ? ['        parent.setdefault(nxt, word)'] : []),
      '        following.add(nxt)',
      '    layer = following',
      single ? '  return 0, []' : '  return 0',
    ],
    pseudo: [
      'FUNCTION Count(start, end, words):',
      '  ways <- {start: 1}',
      ...(single ? ['  parent <- {start: NONE}'] : []),
      '  unused <- SET(words)',
      '  layer <- {start}',
      '  WHILE layer IS NOT EMPTY DO',
      '    IF end IN layer THEN',
      single ? '      RETURN ways[end], Rebuild(end, parent)' : '      RETURN ways[end]',
      '    END IF',
      '    unused <- unused - layer',
      '    following <- {}',
      '    FOR EACH word IN layer DO',
      '      FOR EACH next IN Neighbors(word, unused) DO',
      '        ways[next] <- GET(ways, next, 0) + ways[word]',
      ...(single
        ? ['        IF next NOT IN parent THEN', '          parent[next] <- word', '        END IF']
        : []),
      '        ADD next TO following',
      '      END FOR',
      '    END FOR',
      '    layer <- following',
      '  END WHILE',
      single ? '  RETURN 0, []' : '  RETURN 0',
      'END FUNCTION',
    ],
    highlighted: single ? [2, 7, 13, 14] : [1, 6, 12],
    pseudoHighlights: single ? [2, 7, 13, 15] : [1, 6, 12],
  };
  const edits = approach.id === 'edits';
  return {
    ...approach,
    title: edits
      ? 'Probe letter edits and add route counts'
      : single
        ? 'Sum counts and save one predecessor'
        : 'Sum counts without building paths',
    code: [approach.code[0], ...(single ? [rebuild] : []), step],
    focusSteps: single ? ['reconstruct', 'find'] : ['find'],
    explanation: {
      answer: single
        ? 'Count every route into a word, but save only the first predecessor to reconstruct one example.'
        : 'Add the number of ways into each word instead of copying each path.',
      examples: single
        ? ['2 routes · hit → hot → lot → log → cog']
        : ['ways[dog] = 1, ways[log] = 1', 'ways[cog] = 1 + 1 = 2'],
      takeaway: 'All parents at the same distance contribute before the next layer starts.',
      walkthrough: [
        edits
          ? 'Try one-letter edits against the set of unused words.'
          : 'Scan the remaining dictionary for words one letter away.',
        'Extend each shortest prefix once per valid next word.',
        single
          ? 'Trace parent links from cog and reverse them.'
          : 'Return the total at cog once its layer is complete.',
      ],
      cost:
        'For N words of length L, expected time is ' +
        (edits ? 'O(26 × N × L²) including candidate hashing.' : 'O(N² × L) for dictionary scans.') +
        ' Extra space is O(N) entries, treating counts as machine integers.',
    },
  };
}

export function followup(base: Turn, single: boolean) {
  const question = single
    ? 'Can you show just one shortest chain alongside the count, even when two routes share their final word?'
    : 'How many shortest chains connect hit to cog, including routes that share the same last word?';
  const step: CodeSection = {
    step: 'result',
    note: 'The list contains only shortest paths, including all ties.',
    lines: [
      'def count(start, end, words):',
      '  paths = find_ladders(start, end, words)',
      single ? '  return len(paths), paths[0] if paths else []' : '  return len(paths)',
    ],
    pseudo: [
      'FUNCTION Count(start, end, words)',
      '  paths <- FindLadders(start, end, words)',
      single ? '  RETURN LENGTH(paths), FIRST_OR_EMPTY(paths)' : '  RETURN LENGTH(paths)',
      'END FUNCTION',
    ],
    highlighted: [2],
    pseudoHighlights: [2],
  };
  const code = base.code ?? [];
  const optimized = !code.some((section) => section.step === 'extend');
  const compact = summed(single, code[0]?.lines.some((l) => l.includes('enumerate')) ? indexed : parents);
  if (optimized)
    return {
      question,
      code: compact.code,
      focusSteps: compact.focusSteps,
      explanation: compact.explanation,
      alternatives: [],
    };
  return {
    question,
    code: [...code.filter((s) => s.step !== 'result'), step],
    focusSteps: ['result'],
    explanation: {
      answer: single
        ? 'Return the number of chains and any one chain from the first successful layer.'
        : 'Count complete chains, not distinct last words. Both routes end in cog.',
      examples: single
        ? ['2 routes · hit → hot → dot → dog → cog']
        : ['via dot and dog   +1', 'via lot and log   +1', 'Total   2'],
      takeaway: single
        ? 'An empty result needs a guard before indexing.'
        : 'Two different parents contribute two routes.',
      walkthrough: [
        'The search processes one distance at a time.',
        'Count the complete paths returned by find_ladders.',
      ],
      cost: 'Counting the resulting paths adds O(1) time and space. ' + (base.explanation?.cost ?? ''),
    },
    alternatives: base.alternatives?.length === 0 ? [] : [parents, indexed].map((a) => summed(single, a)),
  };
}

export const ladders: Demo = {
  title: 'Word Ladder II',
  evidence:
    'Change hit into cog one letter at a time. Each new word must come from hot, dot, dog, lot, log or cog. Return every shortest chain, or an empty list if no chain exists.',
  prompts: ['How many shortest chains are there?', 'Can I get the count and one path?'],
  source: wordLadder,
  followup,
};
