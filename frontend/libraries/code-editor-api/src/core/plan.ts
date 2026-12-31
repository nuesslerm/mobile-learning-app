import type { DocView } from '../ports/host';
import type { Assoc, Change, EditorError, Point, Pos, Range, SelRange, Step } from '../ports/protocol';
import { mapPos, mapRange } from './changes';

export type ResolvedStep =
  | { readonly op: 'replace'; readonly range: Range; readonly text: string }
  | { readonly op: 'move'; readonly range: Range; readonly to: Pos }
  | { readonly op: 'select'; readonly anchor: Point; readonly head?: Point }
  // edits are in the planned document and may sit anywhere; `landed` names one edit and the part of its insert that is the step's own text (null: where the text it deleted was, as a caret)
  | { readonly op: 'splice'; readonly edits: readonly Change[]; readonly landed: { readonly edit: number; readonly from: number; readonly to: number } | null };

export type Plan = {
  /** individual, sorted, simultaneous, in the coordinates of the document the plan was made against */
  readonly changes: readonly Change[];
  /** per step, where its inserted text sits in the result; null for a select step */
  readonly landed: readonly (Range | null)[];
  /** per step, all it inserts as one range of the result (the hull of its inserts); null when it inserts nothing */
  readonly written: readonly (Range | null)[];
  /** the explicit selection in result coordinates, null when the host's default mapping applies */
  readonly select: SelRange | null;
};

type Entry = { readonly from: number; readonly to: number; readonly insert: string; readonly step: number; readonly seq: number };
type Planned = { ok: true; plan: Plan } | { ok: false; error: EditorError };

type SelectStep = Extract<Step, { readonly op: 'select' }>;

/** A select step with its bare and `at` points moved from the revision the call names to the head; a point past that document is `outOf`. `{step}` points are left for planBatch. */
export function rebaseSelect(step: SelectStep, length: number, rebase: (pos: Pos, assoc: Assoc) => Pos, outOf: () => EditorError): Extract<ResolvedStep, { readonly op: 'select' }> | EditorError {
  const point = (value: Point): Point | EditorError => {
    if (typeof value === 'number') return value > length ? outOf() : rebase(value, 1);
    if ('at' in value) return value.at > length ? outOf() : { at: rebase(value.at, value.assoc), assoc: value.assoc };
    return value;
  };
  const anchor = point(step.anchor);
  if (typeof anchor === 'object' && 'code' in anchor) return anchor;
  const head = step.head === undefined ? undefined : point(step.head);
  if (typeof head === 'object' && 'code' in head) return head;
  return head === undefined ? { op: 'select', anchor } : { op: 'select', anchor, head };
}

const isPos = (value: number, length: number) => Number.isInteger(value) && value >= 0 && value <= length;
const fail = (error: EditorError): Planned => ({ ok: false, error });
const rank = (entry: Entry) => (entry.to > entry.from ? 1 : 0);

type Edit = Omit<Entry, 'step' | 'seq'>;
/** What one step adds to the batch: its edits, and which of them holds the step's own text; without one it rests at `idle`. */
type Added = { readonly edits: readonly Edit[]; readonly landed: { readonly edit: number; readonly from: number; readonly to: number } | null; readonly idle: Range | null };
type AddedStep = { readonly ok: true; readonly added: Added } | { readonly ok: false; readonly error: EditorError };

const idleAt = (range: Range): AddedStep => ({ ok: true, added: { edits: [], landed: null, idle: range } });

function outside(range: Range, length: number, step: number): { ok: false; error: EditorError } | null {
  if (isPos(range.from, length) && isPos(range.to, length) && range.from <= range.to) return null;
  return { ok: false, error: { code: 'out-of-range', message: `step ${step} names a range outside the document (length ${length})`, length, step } };
}

function addSplice(resolved: Extract<ResolvedStep, { readonly op: 'splice' }>, step: number, length: number): AddedStep {
  for (const edit of resolved.edits) {
    const refused = outside(edit, length, step);
    if (refused) return refused;
  }
  const { landed } = resolved;
  const isNothing = (edit: Change) => edit.from === edit.to && edit.insert === '';
  const edits = resolved.edits.filter((edit) => !isNothing(edit));
  if (!landed) {
    const first = Math.min(...resolved.edits.map((edit) => edit.from));
    return { ok: true, added: { edits, landed: null, idle: resolved.edits.length > 0 ? { from: first, to: first } : null } };
  }
  const chosen = resolved.edits[landed.edit];
  if (!chosen || isNothing(chosen) || landed.from < 0 || landed.from > landed.to || landed.to > chosen.insert.length) {
    return { ok: false, error: { code: 'internal', message: `step ${step} names text that its edits do not insert` } };
  }
  return { ok: true, added: { edits, landed: { ...landed, edit: edits.indexOf(chosen) }, idle: null } };
}

function addMove(doc: DocView, { range, to }: Extract<ResolvedStep, { readonly op: 'move' }>, step: number): AddedStep {
  const { length } = doc;
  if (!isPos(to, length)) return { ok: false, error: { code: 'out-of-range', message: `step ${step} moves to a position outside the document (length ${length})`, length, step } };
  if (range.from < to && to < range.to) return { ok: false, error: { code: 'invalid', message: 'a range cannot move into itself', path: `steps[${step}].to` } };
  if (range.from === range.to || to === range.from || to === range.to) return idleAt(range);
  const insert = doc.slice(range.from, range.to);
  return { ok: true, added: { edits: [{ ...range, insert: '' }, { from: to, to, insert }], landed: { edit: 1, from: 0, to: insert.length }, idle: null } };
}

function addStep(doc: DocView, resolved: Exclude<ResolvedStep, { readonly op: 'select' }>, step: number): AddedStep {
  if (resolved.op === 'splice') return addSplice(resolved, step, doc.length);
  const { range } = resolved;
  const refused = outside(range, doc.length, step);
  if (refused) return refused;
  if (resolved.op === 'move') return addMove(doc, resolved, step);
  if (range.from === range.to && resolved.text === '') return idleAt(range);
  return { ok: true, added: { edits: [{ from: range.from, to: range.to, insert: resolved.text }], landed: { edit: 0, from: 0, to: resolved.text.length }, idle: null } };
}

/** The pair of neighbours in the sorted `entries` that touch the same text. */
function overlap(entries: readonly Entry[]): EditorError | null {
  for (const [i, current] of entries.entries()) {
    const previous = entries[i - 1];
    if (previous && previous.to > current.from) return { code: 'overlap', message: `steps ${previous.step} and ${current.step} touch the same text`, steps: [previous.step, current.step] };
  }
  return null;
}

/** Per step, the hull of its inserts in the result. */
function writtenBy(entries: readonly Entry[], startOf: ReadonlyMap<Entry, number>, steps: number): (Range | null)[] {
  const written = Array.from({ length: steps }, (): Range | null => null);
  for (const entry of entries) {
    if (entry.insert === '') continue;
    const start = startOf.get(entry) as number;
    const soFar = written[entry.step];
    written[entry.step] = { from: Math.min(soFar?.from ?? start, start), to: Math.max(soFar?.to ?? 0, start + entry.insert.length) };
  }
  return written;
}

export function planBatch(doc: DocView, steps: readonly ResolvedStep[]): Planned {
  const { length } = doc;
  const entries: Entry[] = [];
  const idle: { step: number; range: Range }[] = [];
  const producer = new Map<number, { entry: Entry; from: number; to: number }>(); // the entry whose insert holds a step's text, and where in it
  let selectAt = -1;
  for (const [step, resolved] of steps.entries()) {
    if (resolved.op === 'select') {
      if (selectAt >= 0) return fail({ code: 'invalid', message: 'a batch holds at most one select step', path: `steps[${step}]` });
      selectAt = step;
      continue;
    }
    const result = addStep(doc, resolved, step);
    if (!result.ok) return result;
    const { edits, landed, idle: rests } = result.added;
    const own = edits.map((edit, at): Entry => ({ from: edit.from, to: edit.to, insert: edit.insert, step, seq: entries.length + at }));
    entries.push(...own);
    if (landed) producer.set(step, { entry: own[landed.edit] as Entry, from: landed.from, to: landed.to });
    if (rests) idle.push({ step, range: rests });
  }
  entries.sort((a, b) => a.from - b.from || rank(a) - rank(b) || a.step - b.step || a.seq - b.seq);
  const touching = overlap(entries);
  if (touching) return fail(touching);
  const changes: Change[] = [];
  const startOf = new Map<Entry, number>();
  let delta = 0;
  for (const entry of entries) {
    startOf.set(entry, entry.from + delta);
    changes.push({ from: entry.from, to: entry.to, insert: entry.insert });
    delta += entry.insert.length - (entry.to - entry.from);
  }
  const landed: (Range | null)[] = steps.map(() => null);
  for (const [step, { entry, from, to }] of producer) {
    const start = startOf.get(entry) as number;
    landed[step] = { from: start + from, to: start + to };
  }
  for (const { step, range } of idle) landed[step] = mapRange(range, changes);
  const select = selectAt < 0 ? null : resolveSelect(steps[selectAt] as Extract<ResolvedStep, { op: 'select' }>, selectAt, changes, landed, length);
  if (select !== null && 'code' in select) return fail(select);
  return { ok: true, plan: { changes, landed, written: writtenBy(entries, startOf, steps.length), select } };
}

function resolveSelect(step: Extract<ResolvedStep, { op: 'select' }>, index: number, changes: readonly Change[], landed: readonly (Range | null)[], length: number): SelRange | EditorError {
  const head = step.head ?? step.anchor;
  const bothBare = typeof step.anchor === 'number' && typeof head === 'number' && step.anchor !== head;
  const bare = (value: number, assoc: Assoc): number | EditorError =>
    isPos(value, length) ? mapPos(value, changes, assoc) : { code: 'out-of-range', message: `the selection names a position outside the document (length ${length})`, length, step: index };
  const point = (value: Point, other: Point): number | EditorError => {
    if (typeof value === 'number') {
      const assoc: Assoc = bothBare && typeof other === 'number' && value > other ? -1 : 1;
      return bare(value, assoc);
    }
    if ('at' in value) return bare(value.at, value.assoc);
    const target = landed[value.step];
    if (!target) return { code: 'invalid', message: `a point refers to step ${value.step}, which inserts nothing`, path: `steps[${index}]` };
    const pos = (value.edge === 'end' ? target.to : target.from) + (value.offset ?? 0);
    return Number.isInteger(pos) && pos >= target.from && pos <= target.to ? pos : { code: 'out-of-range', message: `a point leaves the text step ${value.step} inserted`, length, step: value.step };
  };
  const anchor = point(step.anchor, head);
  if (typeof anchor !== 'number') return anchor;
  const resolvedHead = step.head === undefined ? anchor : point(head, step.anchor);
  if (typeof resolvedHead !== 'number') return resolvedHead;
  const crossed = typeof step.anchor === 'number' && typeof step.head === 'number' && step.anchor < step.head !== anchor < resolvedHead && anchor !== resolvedHead;
  return crossed ? { anchor: Math.max(anchor, resolvedHead), head: Math.max(anchor, resolvedHead) } : { anchor, head: resolvedHead };
}
