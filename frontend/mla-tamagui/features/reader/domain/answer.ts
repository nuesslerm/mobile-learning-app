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
  examples: readonly string[];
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
  code?: readonly CodeSection[];
  explanation?: Explanation;
};

export type ReaderSource = {
  prompt: string;
  start: (publish: (part: Partial<ReaderAnswer>) => void) => () => void;
};
