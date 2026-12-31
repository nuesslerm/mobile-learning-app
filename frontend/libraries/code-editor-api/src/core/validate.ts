import {
  LANGUAGE_NAMES, MARK_KINDS, SEMANTIC_STEP_OPS,
  type CompletionConfig, type CompletionEntry, type TreeParams,
  type ApplyParams, type ConfigPatch, type Destination, type EditorError, type HistoryParams, type Language, type LoadParams, type MarkKind, type MarkSpec, type Palette, type Point, type Range, type ReadParams, type SelRange, type SemanticStep, type SemanticStepOp, type Step, type ViewParams,
} from '../ports/protocol';
import { normalizeText } from './changes';
import { MAX_MARKS } from './marks';

export type Parsed<T> = { readonly ok: true; readonly value: T } | { readonly ok: false; readonly error: EditorError };

const MAX_STEPS = 10_000;
const MAX_TYPED = 64; // a keystroke, not a paste
const MAX_COMPLETIONS = 200;
const COMPLETION_LABEL = /^[\w$]{1,64}$/;
const MAX_TREE_BUDGET_MS = 1000;
const MAX_HEADER = 200;
const MAX_NAME = 80;
const IDENTIFIER = /^[A-Za-z_][A-Za-z0-9_]*$/;
const MAX_SNIPPET = 4000;
const MAX_REINDENT = 8;
const LABEL = /^[a-z0-9][a-z0-9.-]{0,31}$/;
const PALETTE_KEYS = ['cursor', 'selection', 'background', 'gutter', 'border'] as const;

const bad = (path: string, message: string): Parsed<never> => ({ ok: false, error: { code: 'invalid', message, path } });
const isObject = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value);
const isInt = (value: unknown): value is number => typeof value === 'number' && Number.isInteger(value) && value >= 0;

type Field = readonly [key: string, holds: (value: unknown) => boolean, message: string];
const isBoolean = (value: unknown) => typeof value === 'boolean';
const isString = (value: unknown) => typeof value === 'string';
const isLabel = (value: unknown): value is string => typeof value === 'string' && LABEL.test(value);
const isIdentifier = (value: unknown): value is string => typeof value === 'string' && value.length <= MAX_NAME && IDENTIFIER.test(value);
const isTreeBudget = (value: unknown) => isInt(value) && value <= MAX_TREE_BUDGET_MS;
const isIntWithin = (value: unknown, from: number, to: number) => typeof value === 'number' && Number.isInteger(value) && value >= from && value <= to;

/** The refusal of the first given field that does not hold, null when all do. */
function refusedField(value: Record<string, unknown>, fields: readonly Field[], at = ''): Parsed<never> | null {
  const refused = fields.find(([key, holds]) => value[key] !== undefined && !holds(value[key]));
  return refused ? bad(`${at}${refused[0]}`, refused[2]) : null;
}

/** The given ones among `fields` of `value`, which were checked before. */
const givenFields = <T>(value: Record<string, unknown>, fields: readonly (keyof T & string)[]): Partial<T> =>
  Object.fromEntries(fields.filter((key) => value[key] !== undefined).map((key) => [key, value[key]])) as Partial<T>;

function parseRange(value: unknown, path: string): Parsed<Range> {
  if (!isObject(value) || !isInt(value.from) || !isInt(value.to)) return bad(path, 'a range is {from, to} of non-negative integers');
  if (value.from > value.to) return bad(path, 'a range has from <= to');
  return { ok: true, value: { from: value.from, to: value.to } };
}

function parsePoint(value: unknown, path: string, steps: readonly unknown[]): Parsed<Point> {
  if (isInt(value)) return { ok: true, value };
  if (!isObject(value)) return bad(path, 'a point is a position, {at, assoc} or {step}');
  if (!('at' in value)) return parseStepPoint(value, path, steps);
  if (!isInt(value.at) || (value.assoc !== 1 && value.assoc !== -1)) return bad(path, '{at, assoc} needs a non-negative integer and an assoc of -1 or 1');
  return { ok: true, value: { at: value.at, assoc: value.assoc } };
}

const STEP_POINT_FIELDS: readonly Field[] = [
  ['edge', (value) => value === 'start' || value === 'end', 'edge is start or end'],
  ['offset', isInt, 'offset is a non-negative integer'],
];

function parseStepPoint(value: Record<string, unknown>, path: string, steps: readonly unknown[]): Parsed<Point> {
  if (!isInt(value.step) || value.step >= steps.length) return bad(`${path}.step`, 'a point names an existing step');
  const target = steps[value.step];
  if (isObject(target) && target.op === 'select') return bad(`${path}.step`, 'a point cannot name a select step');
  return refusedField(value, STEP_POINT_FIELDS, `${path}.`) ?? { ok: true, value: { step: value.step, ...givenFields<{ edge: 'start' | 'end'; offset: number }>(value, ['edge', 'offset']) } };
}

function parseTarget(value: unknown, path: string): Parsed<Range | 'selection'> {
  return value === 'selection' ? { ok: true, value } : parseRange(value, path);
}

function parseDestination(value: unknown, path: string): Parsed<Destination> {
  if (!isObject(value)) return bad(path, 'a destination is {before}, {after} or {into, at}');
  const named = (['before', 'after', 'into'] as const).filter((key) => value[key] !== undefined);
  if (named.length !== 1) return bad(path, 'a destination names exactly one of before, after or into');
  const key = named[0] as 'before' | 'after' | 'into';
  const range = parseRange(value[key], `${path}.${key}`);
  if (!range.ok) return range;
  if (key === 'before') return { ok: true, value: { before: range.value } };
  if (key === 'after') return { ok: true, value: { after: range.value } };
  if (value.at !== 'start' && value.at !== 'end') return bad(`${path}.at`, 'an into destination needs at: start or end');
  if (value.block !== undefined && !isInt(value.block)) return bad(`${path}.block`, 'block is a non-negative integer');
  return { ok: true, value: { into: range.value, at: value.at, ...(value.block === undefined ? {} : { block: value.block }) } };
}

type Guard = { expect?: string };

function parseSnippet(value: Record<string, unknown>, path: string): Parsed<SemanticStep> {
  const at = parseDestination(value.at, `${path}.at`);
  if (!at.ok) return at;
  if (typeof value.text !== 'string') return bad(`${path}.text`, 'text is a string');
  const text = normalizeText(value.text);
  if (text.trim() === '' || text.length > MAX_SNIPPET) return bad(`${path}.text`, `a snippet is 1 to ${MAX_SNIPPET} characters and not blank`);
  return { ok: true, value: { op: 'insertSnippet', at: at.value, text } };
}

function parseRename(value: Record<string, unknown>, path: string, guard: Guard): Parsed<SemanticStep> {
  if (!isInt(value.at)) return bad(`${path}.at`, 'at is a non-negative integer');
  if (!isIdentifier(value.to)) return bad(`${path}.to`, `to is an identifier of at most ${MAX_NAME} characters`);
  return { ok: true, value: { op: 'renameSymbol', at: value.at, to: value.to, ...guard } };
}

const isHeader = (value: unknown): value is string => typeof value === 'string' && value.trim() !== '' && value.length <= MAX_HEADER && !/[\r\n]/.test(value);

function parseSemanticStep(value: Record<string, unknown>, op: SemanticStepOp, path: string, guard: Guard): Parsed<SemanticStep> {
  if (op === 'insertSnippet') return parseSnippet(value, path);
  if (op === 'renameSymbol') return parseRename(value, path, guard);
  const node = parseTarget(value.node, `${path}.node`);
  if (!node.ok) return node;
  switch (op) {
    case 'extractNode':
      if (!isIdentifier(value.name)) return bad(`${path}.name`, `name is an identifier of at most ${MAX_NAME} characters`);
      return { ok: true, value: { op, node: node.value, name: value.name, ...guard } };
    case 'reindentBlock':
      if (value.by !== undefined && !isIntWithin(value.by, -MAX_REINDENT, MAX_REINDENT)) return bad(`${path}.by`, `by is an integer from -${MAX_REINDENT} to ${MAX_REINDENT}`);
      return { ok: true, value: { op, node: node.value, ...givenFields<{ by: number }>(value, ['by']) } };
    case 'moveNode': {
      const to = parseDestination(value.to, `${path}.to`);
      return to.ok ? { ok: true, value: { op, node: node.value, to: to.value, ...guard } } : to;
    }
    case 'wrapNode':
      if (!isHeader(value.header)) return bad(`${path}.header`, `a header is one non-empty line of at most ${MAX_HEADER} characters`);
      return { ok: true, value: { op, node: node.value, header: value.header, ...guard } };
    default:
      return { ok: true, value: { op, node: node.value, ...guard } };
  }
}

function parseSelect(value: Record<string, unknown>, path: string, steps: readonly unknown[]): Parsed<Step> {
  const anchor = parsePoint(value.anchor, `${path}.anchor`, steps);
  if (!anchor.ok) return anchor;
  if (value.reveal !== undefined && typeof value.reveal !== 'boolean') return bad(`${path}.reveal`, 'reveal is a boolean');
  const reveal = value.reveal === true ? { reveal: true } : {};
  if (value.head === undefined) return { ok: true, value: { op: 'select', anchor: anchor.value, ...reveal } };
  const head = parsePoint(value.head, `${path}.head`, steps);
  return head.ok ? { ok: true, value: { op: 'select', anchor: anchor.value, head: head.value, ...reveal } } : head;
}

function parseTyped(value: Record<string, unknown>, path: string): Parsed<Step> {
  if (typeof value.text !== 'string') return bad(`${path}.text`, 'text is a string');
  const text = normalizeText(value.text);
  if (text.length === 0 || text.length > MAX_TYPED) return bad(`${path}.text`, `a type step takes 1 to ${MAX_TYPED} characters: a keystroke, not a paste`);
  return { ok: true, value: { op: 'type', text } };
}

function parseStep(value: unknown, index: number, steps: readonly unknown[]): Parsed<Step> {
  const path = `steps[${index}]`;
  if (!isObject(value) || typeof value.op !== 'string') return bad(path, 'a step is an object with an op');
  const expect = value.expect;
  if (expect !== undefined && typeof expect !== 'string') return bad(`${path}.expect`, 'expect is a string');
  const guard = typeof expect === 'string' ? { expect: normalizeText(expect) } : {};
  switch (value.op) {
    case 'replace': {
      const range = parseTarget(value.range, `${path}.range`);
      if (!range.ok) return range;
      if (typeof value.text !== 'string') return bad(`${path}.text`, 'text is a string');
      return { ok: true, value: { op: 'replace', range: range.value, text: normalizeText(value.text), ...guard } };
    }
    case 'move': {
      const range = parseTarget(value.range, `${path}.range`);
      if (!range.ok) return range;
      if (!isInt(value.to)) return bad(`${path}.to`, 'to is a non-negative integer');
      return { ok: true, value: { op: 'move', range: range.value, to: value.to, ...guard } };
    }
    case 'select':
      return parseSelect(value, path, steps);
    case 'type':
      return parseTyped(value, path);
    case 'complete':
      return { ok: true, value: { op: 'complete' } };
  }
  if (isSemanticOp(value.op)) return parseSemanticStep(value, value.op, path, guard);
  return { ok: false, error: { code: 'unsupported', message: `this editor has no step ${value.op}`, what: `step:${value.op}` } };
}

const APPLY_FIELDS: readonly Field[] = [
  ['budgetMs', isTreeBudget, `budgetMs is an integer from 0 to ${MAX_TREE_BUDGET_MS}`],
  ['at', isInt, 'at is a revision: a non-negative integer'],
  ['stale', (value) => value === 'reject' || value === 'map', 'stale is reject or map'],
  ['instance', isString, 'instance is a string'],
  ['label', isLabel, 'a label matches /^[a-z0-9][a-z0-9.-]{0,31}$/'],
];

export function parseApply(params: unknown): Parsed<ApplyParams> {
  if (!isObject(params) || !Array.isArray(params.steps)) return bad('steps', 'apply takes {steps: Step[]}');
  if (params.steps.length > MAX_STEPS) return bad('steps', `a batch holds at most ${MAX_STEPS} steps`);
  const steps: Step[] = [];
  for (const [index, raw] of params.steps.entries()) {
    const step = parseStep(raw, index, params.steps);
    if (!step.ok) return step;
    steps.push(step.value);
  }
  const live = steps.some((step) => step.op === 'type' || step.op === 'complete');
  if (steps.length > 1 && live) return bad('steps', 'a type or complete step is the only step of its call');
  if (steps.some(isSemanticStep) && steps.some((step) => step.op === 'replace' || step.op === 'move')) return bad('steps', 'a node step cannot share a call with a replace or move step');
  if (params.preview !== undefined && typeof params.preview !== 'boolean') return bad('preview', 'preview is a boolean');
  if (params.preview === true && live) return bad('preview', 'a type or complete step cannot be previewed');
  return refusedField(params, APPLY_FIELDS) ?? { ok: true, value: { steps, ...givenFields<ApplyParams>(params, ['at', 'stale', 'instance', 'label', 'preview', 'budgetMs']) } };
}

export function parseRead(params: unknown): Parsed<ReadParams> {
  if (params === undefined || params === null) return { ok: true, value: {} };
  if (!isObject(params)) return bad('', 'read takes {range?}');
  if (params.range === undefined) return { ok: true, value: {} };
  const range = parseRange(params.range, 'range');
  return range.ok ? { ok: true, value: { range: range.value } } : range;
}

export function parseHistory(params: unknown): Parsed<HistoryParams> {
  if (!isObject(params) || (params.direction !== 'undo' && params.direction !== 'redo')) return bad('direction', 'direction is undo or redo');
  return { ok: true, value: { direction: params.direction } };
}

function parseSelRange(value: unknown, path: string): Parsed<SelRange> {
  if (!isObject(value) || !isInt(value.anchor) || !isInt(value.head)) return bad(path, 'a selection is {anchor, head} of non-negative integers');
  return { ok: true, value: { anchor: value.anchor, head: value.head } };
}

export function parseLoad(params: unknown): Parsed<LoadParams> {
  if (!isObject(params) || typeof params.text !== 'string') return bad('text', 'load takes {text: string}');
  if (params.selection === undefined) return { ok: true, value: { text: params.text } };
  const selection = parseSelRange(params.selection, 'selection');
  return selection.ok ? { ok: true, value: { text: params.text, selection: selection.value } } : selection;
}

function parseMark(raw: unknown, path: string, before: readonly MarkSpec[]): Parsed<MarkSpec> {
  if (!isObject(raw)) return bad(path, 'a mark is {id, kind, range}');
  if (!isLabel(raw.id)) return bad(`${path}.id`, 'an id matches /^[a-z0-9][a-z0-9.-]{0,31}$/');
  if (before.some((spec) => spec.id === raw.id)) return bad(`${path}.id`, 'an id appears once in a set');
  if (typeof raw.kind !== 'string' || !(MARK_KINDS as readonly string[]).includes(raw.kind)) return bad(`${path}.kind`, `kind is ${MARK_KINDS.join(' or ')}`);
  const range = parseRange(raw.range, `${path}.range`);
  if (!range.ok) return range;
  if (raw.hidden !== undefined && typeof raw.hidden !== 'boolean') return bad(`${path}.hidden`, 'hidden is a boolean');
  return { ok: true, value: { id: raw.id, kind: raw.kind as MarkKind, range: range.value, ...(raw.hidden === undefined ? {} : { hidden: raw.hidden }) } };
}

function parseMarkSet(value: unknown): Parsed<MarkSpec[]> {
  if (!Array.isArray(value) || value.length > MAX_MARKS) return bad('marks.set', `set is an array of at most ${MAX_MARKS} marks`);
  const specs: MarkSpec[] = [];
  for (const [index, raw] of value.entries()) {
    const spec = parseMark(raw, `marks.set[${index}]`, specs);
    if (!spec.ok) return spec;
    specs.push(spec.value);
  }
  return { ok: true, value: specs };
}

function parseMarkClear(value: unknown): Parsed<readonly string[] | 'all'> {
  if (value === 'all') return { ok: true, value };
  if (!Array.isArray(value) || value.length > MAX_MARKS) return bad('marks.clear', `clear is all or an array of at most ${MAX_MARKS} ids`);
  const wrong = value.findIndex((id) => !isLabel(id));
  return wrong < 0 ? { ok: true, value: [...value] as string[] } : bad(`marks.clear[${wrong}]`, 'an id matches /^[a-z0-9][a-z0-9.-]{0,31}$/');
}

function parseMarks(value: unknown): Parsed<NonNullable<ViewParams['marks']>> {
  if (!isObject(value)) return bad('marks', 'marks is {set?, clear?}');
  const parsed: { set?: MarkSpec[]; clear?: readonly string[] | 'all' } = {};
  if (value.set !== undefined) {
    const set = parseMarkSet(value.set);
    if (!set.ok) return set;
    parsed.set = set.value;
  }
  if (value.clear !== undefined) {
    const clear = parseMarkClear(value.clear);
    if (!clear.ok) return clear;
    parsed.clear = clear.value;
  }
  return { ok: true, value: parsed };
}

export function parseView(params: unknown): Parsed<ViewParams> {
  if (params === undefined || params === null) return { ok: true, value: {} };
  if (!isObject(params)) return bad('', 'view takes {focus?, at?, instance?, marks?, reveal?}');
  if (params.focus !== undefined && typeof params.focus !== 'boolean') return bad('focus', 'focus is a boolean');
  if (params.at !== undefined && !isInt(params.at)) return bad('at', 'at is a revision: a non-negative integer');
  if (params.instance !== undefined && typeof params.instance !== 'string') return bad('instance', 'instance is a string');
  const value: { -readonly [K in keyof ViewParams]?: ViewParams[K] } = {};
  if (params.focus !== undefined) value.focus = params.focus;
  if (params.at !== undefined) value.at = params.at;
  if (params.instance !== undefined) value.instance = params.instance;
  if (params.marks !== undefined) {
    const marks = parseMarks(params.marks);
    if (!marks.ok) return marks;
    value.marks = marks.value;
  }
  if (params.reveal !== undefined) {
    const reveal = parseRange(params.reveal, 'reveal');
    if (!reveal.ok) return reveal;
    value.reveal = reveal.value;
  }
  return { ok: true, value };
}

const finite = (value: unknown): value is number => typeof value === 'number' && Number.isFinite(value);
const short = (value: unknown): value is string => typeof value === 'string' && value.length <= 128;

const COMPLETION_ENTRY_FIELDS: readonly Field[] = [
  ['type', (value) => typeof value === 'string' && value.length <= 32, 'type is a string of at most 32 characters'],
  ['detail', (value) => typeof value === 'string' && value.length <= 64, 'detail is a string of at most 64 characters'],
  ['boost', (value) => isIntWithin(value, -99, 99), 'boost is an integer from -99 to 99'],
];

function parseCompletionEntry(raw: unknown, path: string): Parsed<CompletionEntry> {
  if (!isObject(raw) || typeof raw.label !== 'string' || !COMPLETION_LABEL.test(raw.label)) return bad(`${path}.label`, 'a label is 1 to 64 word characters');
  return refusedField(raw, COMPLETION_ENTRY_FIELDS, `${path}.`) ?? { ok: true, value: { label: raw.label, ...givenFields<CompletionEntry>(raw, ['type', 'detail', 'boost']) } };
}

function parseCompletion(value: unknown): Parsed<CompletionConfig> {
  if (!isObject(value) || typeof value.enabled !== 'boolean') return bad('completion.enabled', 'enabled is a boolean');
  const given = value.entries === undefined ? [] : value.entries;
  if (!Array.isArray(given)) return bad('completion.entries', 'entries is an array');
  if (given.length > MAX_COMPLETIONS) return bad('completion.entries', `at most ${MAX_COMPLETIONS} entries`);
  const entries: CompletionEntry[] = [];
  for (const [index, raw] of given.entries()) {
    const entry = parseCompletionEntry(raw, `completion.entries[${index}]`);
    if (!entry.ok) return entry;
    entries.push(entry.value);
  }
  return { ok: true, value: { enabled: value.enabled, entries } };
}

export function parseTree(params: unknown): Parsed<TreeParams> {
  if (params === undefined || params === null) return { ok: true, value: {} };
  if (!isObject(params)) return bad('', 'tree takes {range?, detail?, budgetMs?}');
  const value: { -readonly [K in keyof TreeParams]?: TreeParams[K] } = {};
  if (params.range !== undefined) {
    const range = parseRange(params.range, 'range');
    if (!range.ok) return range;
    value.range = range.value;
  }
  if (params.detail !== undefined) {
    if (params.detail !== 'outline' && params.detail !== 'full') return bad('detail', 'detail is outline or full');
    value.detail = params.detail;
  }
  if (params.budgetMs !== undefined) {
    if (!isInt(params.budgetMs) || params.budgetMs > MAX_TREE_BUDGET_MS) return bad('budgetMs', `budgetMs is an integer from 0 to ${MAX_TREE_BUDGET_MS}`);
    value.budgetMs = params.budgetMs;
  }
  return { ok: true, value };
}

const CONFIG_FIELDS: readonly Field[] = [
  ['language', isString, 'language is a string'],
  ['wrap', isBoolean, 'wrap is a boolean'],
  ['whitespace', isBoolean, 'whitespace is a boolean'],
  ['tabSize', (value) => isIntWithin(value, 1, 32), 'tabSize is an integer from 1 to 32'],
  ['fontSize', finite, 'fontSize is a finite number'],
  ['lineHeight', finite, 'lineHeight is a finite number'],
];
const PALETTE_FIELDS: readonly Field[] = [
  ['dark', isBoolean, 'dark is a boolean'],
  ['syntax', (value) => value === 'default' || value === 'contrast', 'syntax is default or contrast'],
  ...PALETTE_KEYS.map((key): Field => [key, short, `${key} is a string of at most 128 characters`]),
];

function parsePalette(value: unknown): Parsed<Partial<Palette>> {
  if (!isObject(value)) return bad('palette', 'palette is an object');
  return refusedField(value, PALETTE_FIELDS, 'palette.') ?? { ok: true, value: givenFields<Palette>(value, ['dark', 'syntax', ...PALETTE_KEYS]) };
}

export function parseConfigPatch(params: unknown): Parsed<ConfigPatch> {
  if (!isObject(params)) return bad('', 'configure takes an object');
  const refused = refusedField(params, CONFIG_FIELDS);
  if (refused) return refused;
  const patch: { -readonly [K in keyof ConfigPatch]?: ConfigPatch[K] } = givenFields<ConfigPatch>(params, ['language', 'wrap', 'whitespace', 'tabSize', 'fontSize', 'lineHeight']);
  if (params.completion !== undefined) {
    const completion = parseCompletion(params.completion);
    if (!completion.ok) return completion;
    patch.completion = completion.value;
  }
  if (params.palette !== undefined) {
    const palette = parsePalette(params.palette);
    if (!palette.ok) return palette;
    patch.palette = palette.value;
  }
  return { ok: true, value: patch };
}

export const isLanguage = (value: string): value is Language => (LANGUAGE_NAMES as readonly string[]).includes(value);
export const isSemanticOp = (op: string): op is SemanticStepOp => (SEMANTIC_STEP_OPS as readonly string[]).includes(op);
export const isSemanticStep = (step: Step): step is SemanticStep => isSemanticOp(step.op);
