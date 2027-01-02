import type { Approach, ReaderAnswer } from './answer';
import type { interpret, parseAnswer } from './response';

type Task = ReturnType<typeof interpret>;
type Generated = ReturnType<typeof parseAnswer>;

export function questionOf({ question, assumptions }: Task) {
  const unstated = assumptions.filter((a) => !question.toLowerCase().includes(a.toLowerCase()));
  return [question, ...unstated.slice(0, 2)].join('\n');
}

export function promptOf({ attempt }: Task, question: string) {
  if (!attempt) return question;
  return (
    question +
    '\nAssess the captured attempt separately before explaining your answer. Captured attempt:\n' +
    attempt
  );
}

export function improvementLevels({ strategies }: Task) {
  return [1, 2].filter((level) => !strategies.length || strategies[level]);
}

function signature({ code = [] }: ReaderAnswer) {
  return code
    .flatMap((section) => section.lines)
    .map((line) => line.trim())
    .filter((line) => line && !line.startsWith('#'))
    .join('\n');
}

/** The improvements that arrived and differ from the answer and from each other. */
export function distinctApproaches(answer: Generated, improvements: readonly PromiseSettledResult<Generated>[]) {
  const alternatives: Approach[] = [];
  const known = new Set([signature(answer)]);
  for (const item of improvements) {
    if (item.status !== 'fulfilled' || known.has(signature(item.value))) continue;
    if (alternatives.some((a) => a.title === item.value.title)) continue;
    known.add(signature(item.value));
    alternatives.push({ ...item.value, id: 'opt-' + alternatives.length });
  }
  return alternatives;
}
