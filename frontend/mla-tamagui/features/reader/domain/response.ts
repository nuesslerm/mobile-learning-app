import { z } from 'zod';
const line = z.string().max(800);
const text = z.string().min(1).max(8192);
const step = z.object({
  step: text,
  note: text.optional(),
  lines: z.array(line).min(1).max(200),
  pseudo: z.array(line).min(1).max(200),
  highlighted: z.array(z.number().int().nonnegative()),
  pseudoHighlights: z.array(z.number().int().nonnegative()).default([]),
});
const answer = z.object({
  title: text,
  code: z.array(step).min(1).max(40),
  focusSteps: z.array(text),
  explanation: z.object({
    answer: text,
    examples: z.array(text).min(1),
    takeaway: text,
    walkthrough: z.array(text).min(1),
    cost: text,
  }),
});
export function payload(raw: string): unknown {
  const start = raw.indexOf('{'),
    end = raw.lastIndexOf('}');
  if (start < 0 || end <= start) throw new Error('Missing answer');
  return JSON.parse(raw.slice(start, end + 1));
}
const capture = z.object({
  request: z.string().trim().min(1).max(8192),
  constraints: z.array(text).max(40),
  example: z.string().max(4096),
});
export function interpret(raw: string, fromPhotos = false) {
  const value = payload(raw);
  const task = z
    .object({
      problemTitle: z.string().trim().min(1).max(100).optional().catch(undefined),
      question: text,
      attempt: z.string().optional(),
      alternates: z.array(text).max(2).optional(),
      kind: z.enum(['context', 'followup', 'problem']),
      assumptions: z.array(text).default([]),
      strategies: z.array(text).max(3).default([]),
    })
    .parse(value);
  if (!fromPhotos) return task;
  const { evidence } = z.object({ evidence: capture }).parse(value);
  // A paraphrase or suggested strategy can silently change the required output.
  const question = captureQuestion([evidence.request, ...evidence.constraints, evidence.example]);
  return { ...task, question, strategies: [], assumptions: [] };
}

function captureQuestion(fragments: string[]) {
  const parts: string[] = [];
  const seen: string[] = [];
  for (const fragment of fragments) {
    const original = fragment.trim();
    if (!original) continue;
    const words = original
      .replace(/(?:\.|→|->)\s*(?=expected output\b)/gi, ' ')
      .replace(/\.(?=\s|$)/g, '')
      .replace(/\s+/g, ' ')
      .trim();
    const key = ' ' + words + ' ';
    if (seen.some((part) => part.includes(key))) continue;
    seen.push(key);
    parts.push(original);
  }
  return parts.join('\n');
}

export function parseAnswer(raw: string) {
  const result = answer.parse(payload(raw));
  const steps = new Set(result.code.map((s) => s.step));
  if (
    steps.size !== result.code.length ||
    result.focusSteps.some((id) => !steps.has(id)) ||
    result.code.some(
      (s) =>
        s.highlighted.some((i) => i >= s.lines.length) || s.pseudoHighlights.some((i) => i >= s.pseudo.length)
    )
  )
    throw new Error('Invalid step references');
  const { merged, aliases } = distinctSections(result.code);
  const names = merged.flatMap((part) =>
    part.lines.filter((l) => l.startsWith('def ')).map((l) => l.split('(')[0])
  );
  if (new Set(names).size !== names.length) throw new Error('Conflicting functions');
  return {
    ...result,
    code: merged,
    focusSteps: [...new Set(result.focusSteps.map((id) => aliases.get(id) ?? id))],
  };
}

export function distinctSections<
  T extends { lines: readonly string[]; highlighted: readonly number[]; step: string },
>(sections: readonly T[]) {
  const functions = new Map<string, T>();
  const merged: T[] = [];
  const aliases = new Map<string, string>();
  for (const part of sections) {
    const body = part.lines.join('\n');
    const prev = functions.get(body);
    if (!prev || !body.startsWith('def ')) {
      functions.set(body, part);
      merged.push(part);
      continue;
    }
    aliases.set(part.step, prev.step);
    const combined = { ...prev, highlighted: [...new Set([...prev.highlighted, ...part.highlighted])] };
    merged[merged.indexOf(prev)] = combined;
    functions.set(body, combined);
  }
  return { merged, aliases };
}
