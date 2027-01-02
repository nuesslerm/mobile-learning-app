import type { constructorGuide } from './presentation';
export type CodeSection = {
  step: string;
  note?: string;
  pseudo?: readonly string[];
  pseudoHighlights?: readonly number[];
  lines: readonly string[];
  highlighted: readonly number[];
};

export type Explanation = {
  answer: string;
  formula?: { expression: string; cue: string; after?: string };
  reading?: string;
  symbols?: readonly { expression: string; meaning: string }[];
  exampleFormula?: { expression: string; cue: string; after?: string };
  examples: readonly string[];
  choices?: string[][];
  guide?: ReturnType<typeof constructorGuide>;
  diagram?: boolean;
  takeaway: string;
  walkthrough: readonly string[];
  cost: string;
};

export type Approach = {
  id: string;
  title: string;
  code: readonly CodeSection[];
  explanation: Explanation;
  focusSteps: readonly string[];
};

export type ReaderAnswer = {
  problemTitle?: string;
  title?: string;
  alternatives?: readonly Approach[];
  question?: string;
  questionFormula?: Explanation['formula'];
  code?: readonly CodeSection[];
  explanation?: Explanation;
};

export type ReaderSource = {
  prompt: string;
  start: (publish: (part: Partial<ReaderAnswer>) => void) => () => void;
};

export function branchingExample(examples: readonly string[]) {
  if (examples.length !== 2) return;
  const [a, b] = examples.map((path) => path.split('→').map((word) => word.trim()));
  if (
    a.length < 3 ||
    a.length > 5 ||
    b.length !== a.length ||
    a[0] !== b[0] ||
    a.at(-1) !== b.at(-1) ||
    !a.some((word, i) => word !== b[i]) ||
    [...a, ...b].some((word) => !/^[a-zA-Z]{1,4}$/.test(word))
  )
    return;
  return a.map((word, i) => (word === b[i] ? [word] : [word, b[i]]));
}
