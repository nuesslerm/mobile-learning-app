import type { Approach, CodeSection, Explanation, ReaderSource } from '../domain/answer';

const scan: CodeSection = {
  step: 'neighbors',
  lines: [
    'def neighbors(word, unused):',
    '  # Keep words one edit away.',
    '  for other in unused:',
    '    pairs = zip(word, other)',
    '    if sum(a != b for a, b in pairs) == 1:',
    '      yield other',
  ],
  highlighted: [],
};

const code: CodeSection[] = [
  scan,
  {
    step: 'extend',
    lines: [
      'def extend(paths, unused):',
      '  # Each branch copies its prefix.',
      '  result = []',
      '  for path in paths:',
      '    for nxt in neighbors(path[-1], unused):',
      '      result.append(path + [nxt])',
      '  return result',
    ],
    highlighted: [5],
  },
  {
    step: 'find',
    lines: [
      'def find_ladders(start, end, words):',
      '  unused = set(words)',
      '  paths = [[start]]',
      '  while paths:',
      '    # Keep every hit at this depth.',
      '    hits = [p for p in paths if p[-1] == end]',
      '    if hits:',
      '      return hits',
      '    unused -= {p[-1] for p in paths}',
      '    paths = extend(paths, unused)',
      '  return []',
    ],
    highlighted: [4, 5, 6, 7, 8],
  },
];

const explanation: Explanation = {
  answer: 'Extend every path one step at a time. Stop after the first round that reaches cog.',
  examples: ['hit → hot → dot → dog → cog', 'hit → hot → lot → log → cog'],
  takeaway: 'Two shortest paths, four moves each.',
  walkthrough: [
    'Start with hit. Each new word differs by exactly one letter.',
    'Copy the path at each branch. Both dog and log can reach cog because we retire words only after the whole round.',
    'Check every path at the first successful depth. Returning the first match alone would lose the other answer.',
  ],
  cost: 'For N words of length L and P path prefixes of depth at most D, time is O(P × (N × L + D)). Peak extra space is O(N + W × D) for the set and up to W paths per round, excluding output. W can grow exponentially.',
};

const reconstruct: CodeSection = {
  step: 'reconstruct',
  lines: [
    'def rebuild(word, parents):',
    '  if not parents[word]:',
    '    return [[word]]',
    '  # Unwind every shortest route.',
    '  result = []',
    '  for prev in parents[word]:',
    '    for path in rebuild(prev, parents):',
    '      result.append(path + [word])',
    '  return result',
  ],
  highlighted: [5, 6, 7],
};

const search: CodeSection = {
  step: 'find',
  lines: [
    'def find_ladders(start, end, words):',
    '  unused = set(words)',
    '  parents = {start: []}',
    '  layer = {start}',
    '  while layer:',
    '    if end in layer:',
    '      return rebuild(end, parents)',
    '    unused -= layer',
    '    following = set()',
    '    for word in layer:',
    '      for nxt in neighbors(word, unused):',
    '        # Keep all parents at this depth.',
    '        parents.setdefault(nxt, []).append(word)',
    '        following.add(nxt)',
    '    layer = following',
    '  return []',
  ],
  highlighted: [2, 6, 11, 12],
};

const edits: CodeSection = {
  step: 'neighbors',
  lines: [
    'def neighbors(word, unused):',
    '  # Try lowercase letters at each position.',
    '  for i, old in enumerate(word):',
    '    for letter in "abcdefghijklmnopqrstuvwxyz":',
    '      if letter != old:',
    '        edit = word[:i] + letter + word[i+1:]',
    '        if edit in unused:',
    '          yield edit',
  ],
  highlighted: [1, 5, 6, 7],
};

const parents: Approach = {
  id: 'parents',
  title: 'Store parents instead of copying paths',
  code: [scan, reconstruct, search],
  focusSteps: ['reconstruct', 'find'],
  explanation: {
    answer: 'Store each word once per round and remember every word that led to it. Rebuild the paths only when you reach cog.',
    examples: ['cog ← dog ← dot ← hot ← hit', 'cog ← log ← lot ← hot ← hit'],
    takeaway: 'Keep both parents of cog. A single parent would lose a shortest path.',
    walkthrough: [
      'Start with hit and an empty parent list. Remove a whole layer from unused before looking for its children.',
      'Record dog and log as parents of cog, even though cog is in the next layer only once.',
      'Walk the parent links back to hit. Append each child as the recursion returns.',
    ],
    cost: 'For N words of length L, scanning costs O(N² × L). Rebuilding K paths of length D costs O(K × D²) with list copies. Space is O(N + E + K × D) including E parent links and output.',
  },
};

const indexed: Approach = {
  id: 'edits',
  title: 'Look up one-letter edits in a set',
  code: [edits, { ...reconstruct, highlighted: [] }, { ...search, highlighted: [1, 10] }],
  focusSteps: ['neighbors', 'find'],
  explanation: {
    answer: 'Replace each letter in turn and check the dictionary set. This avoids scanning every remaining word for every neighbor.',
    examples: ['hot → dot, lot', 'dog → cog   ·   log → cog'],
    takeaway: 'For three lowercase letters, try at most 75 changes per word, even with a huge dictionary.',
    walkthrough: [
      'Try 25 replacements per position. Keep a candidate only if it is still unused.',
      'Finish the whole layer before retiring its children. The same parent links still reconstruct both shortest chains.',
    ],
    cost: 'For N words of length L, building and hashing candidates takes O(26 × N × L²) expected time. Copying K paths of length D adds O(K × D²). Space is O(N + E + K × D) references plus up to O(E × L) characters for generated words in the worst case, with E parent links.',
  },
};

export const wordLadder: ReaderSource = {
  prompt: 'Tap + to try Word Ladder II  →',
  start(publish) {
    publish({ question: 'Given hit, cog and a dictionary of equal-length words, return every shortest chain from hit to cog. Change one letter per move. Each new word must be in the dictionary. Return [] if no chain exists.' });
    const text = setTimeout(() => publish({ explanation }), 240);
    const source = setTimeout(() => publish({ code }), 520);
    const choices = setTimeout(() => publish({ alternatives: [parents, indexed] }), 660);
    return () => {
      clearTimeout(choices);
      clearTimeout(text);
      clearTimeout(source);
    };
  },
};
