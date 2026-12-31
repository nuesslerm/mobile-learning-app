// T3's contracts are Effect schemas in TypeScript and `effect` is not installed in this repo, so they are read as text: a top-level
// index of `const Name = <expr>;` declarations, a balanced-bracket splitter and a resolver from an expression to a Shape. What the
// resolver does not know (a constructor it has no rule for) becomes `any`, never a guess; `unknown` counts what fell through.
import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import type { Json } from '../../core/protocol.ts'
import type { Shape } from '../../core/crawl/shape.ts'

const OPENERS: Record<string, string> = { '(': ')', '[': ']', '{': '}' }
const CLOSERS = new Set(Object.values(OPENERS))
const MAX_DEPTH = 12

/** Where the string or comment that starts at `i` ends; `i` itself when none starts there. */
function skipQuoted(text: string, i: number): number {
  const c = text[i]!
  if (c === '"' || c === "'" || c === '`') {
    let at = i + 1
    while (at < text.length && text[at] !== c) at += text[at] === '\\' ? 2 : 1
    return at + 1
  }
  if (text.startsWith('//', i)) {
    const newline = text.indexOf('\n', i)
    return newline < 0 ? text.length : newline + 1
  }
  if (!text.startsWith('/*', i)) return i
  const close = text.indexOf('*/', i + 2)
  return close < 0 ? text.length : close + 2
}

/** Characters of `text` from `from` up to (not including) the first `stop` at bracket depth zero, strings and comments skipped. */
function scan(text: string, from: number, stop: (c: string, i: number) => boolean): number {
  let depth = 0
  for (let i = from; i < text.length; i++) {
    const next = skipQuoted(text, i)
    if (next > i) {
      i = next - 1
      continue
    }
    const c = text[i]!
    if (depth === 0 && stop(c, i)) return i
    if (OPENERS[c]) depth++
    else if (CLOSERS.has(c)) {
      if (depth === 0) return i
      depth--
    }
  }
  return text.length
}

/** `text` split on commas at depth zero, comments removed, empty pieces dropped. */
export function splitTop(text: string): string[] {
  const out: string[] = []
  let at = 0
  while (at < text.length) {
    const end = scan(text, at, (c) => c === ',')
    out.push(text.slice(at, end))
    at = end + 1
  }
  return out.map((s) => s.replace(/\/\/[^\n]*/g, '').replace(/\/\*[\s\S]*?\*\//g, '').trim()).filter(Boolean)
}

/** The text inside the bracket pair that opens at `open`. */
export function inside(text: string, open: number): string {
  const end = scan(text, open + 1, () => false)
  return text.slice(open + 1, end)
}

export type Index = Map<string, string>

/** Every top-level `const Name = expr;` and `class Name extends Schema.Class<Name>("n")({fields})` of the files, by name. */
export function indexSource(texts: string[]): Index {
  const index: Index = new Map()
  for (const text of texts) {
    for (const m of text.matchAll(/^(?:export )?const ([A-Za-z_]\w*)(?:\s*:[^=\n]+)? = /gm)) {
      const start = m.index! + m[0].length
      const end = scan(text, start, (c) => c === ';')
      if (!index.has(m[1]!)) index.set(m[1]!, text.slice(start, end).trim())
    }
    for (const m of text.matchAll(/^(?:export )?class ([A-Za-z_]\w*) extends Schema\.(?:Class|TaggedClass|TaggedErrorClass)<[^>]*>\([^)]*\)\(\s*\{/gm)) {
      const open = m.index! + m[0].length - 1
      if (!index.has(m[1]!)) index.set(m[1]!, `Schema.Struct({${inside(text, open)}})`)
    }
  }
  return index
}

export function readContracts(dir: string): string[] {
  const walk = (d: string): string[] => readdirSync(d, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? walk(join(d, e.name)) : [join(d, e.name)]))
  return walk(dir).filter((f) => f.endsWith('.ts') && !f.endsWith('.test.ts') && !f.endsWith('.d.ts')).sort().map((f) => readFileSync(f, 'utf8'))
}

const TAIL = /^\.(pipe|check|annotate|annotateKey|brand|makeUnsafe|mapFields|withDecodingDefault|withConstructorDefault|mutable|pick|omit)\(/
const NUMBERS = /^Schema\.(Number|Int|Finite|NonNegativeInt|PositiveInt|Positive|NonNegative|Int32|Uint8)$/

type Resolved = { shape: Shape; opt: boolean }

const STRINGS = /^Schema\.(String|NonEmptyString|Trimmed|NonEmptyTrimmedString|Uuid|URL|Date|DateTimeUtc|DateTimeUtcFromString|DateFromString|BigInt|Redacted)$/
const plain = (shape: Shape): Resolved => ({ shape, opt: false })
const anything = (): Resolved => plain({ k: 'any' })

/** `s` with the length or range its checks (`.check(Schema.isMinLength(1))`) name. */
function bounded(s: Shape, checks: string): Shape {
  const names = s.k === 'str' ? ['isMinLength', 'isMaxLength'] : s.k === 'num' ? ['isGreaterThan(?:OrEqualTo)?', 'isLessThan(?:OrEqualTo)?'] : null
  if (!names) return s
  const [min, max] = names.map((name) => new RegExp(`${name}\\((-?\\d+)\\)`).exec(checks)?.[1])
  return { ...s, ...(min ? { min: Number(min) } : {}), ...(max ? { max: Number(max) } : {}) }
}

/** The shape of a schema that takes no arguments; undefined for a name that is none. */
function constant(head: string, checks: string): Resolved | undefined {
  if (STRINGS.test(head)) return plain(bounded({ k: 'str', ...(head.includes('NonEmpty') ? { min: 1 } : {}) }, checks))
  if (NUMBERS.test(head)) return plain(bounded({ k: 'num' }, checks))
  if (head === 'Schema.Boolean') return plain({ k: 'bool' })
  if (head === 'Schema.Null') return plain({ k: 'lit', v: [null] })
  return /^Schema\.(Unknown|Any|Object|Json|Void|Undefined|Never)$/.test(head) ? anything() : undefined
}

export class Resolver {
  unknown = new Set<string>()
  private index: Index
  constructor(index: Index) {
    this.index = index
  }

  has(name: string): boolean {
    return this.index.has(name)
  }

  expr(name: string): string | undefined {
    return this.index.get(name)
  }

  /** The object literal `{ key: expr }` of an expression as entries, or null when it is not one. */
  entries(expr: string): [string, string][] | null {
    const t = expr.trim()
    if (!t.startsWith('{')) return null
    return splitTop(inside(t, 0)).flatMap((p) => {
      const m = /^(?:"([^"]+)"|'([^']+)'|([A-Za-z_]\w*))\s*:\s*([\s\S]+)$/.exec(p)
      return m ? [[(m[1] ?? m[2] ?? m[3])!, m[4]!] as [string, string]] : p.startsWith('...') ? [['...', p.slice(3).trim()] as [string, string]] : []
    })
  }

  /** `Name.a.b` followed through the object literals the index holds. */
  member(expr: string, depth: number): string | null {
    const parts = expr.split('.')
    let cur = this.index.get(parts[0]!)
    for (const key of parts.slice(1)) {
      const found = cur ? this.entries(cur)?.find(([k]) => k === key) : undefined
      if (!found) return null
      cur = found[1]
    }
    return cur && depth < MAX_DEPTH ? cur : null
  }

  fields(entries: [string, string][], depth: number): Record<string, { s: Shape; opt: boolean }> {
    const f: Record<string, { s: Shape; opt: boolean }> = {}
    for (const [key, e] of entries) {
      if (key === '...') {
        const spread = this.resolve(e, depth + 1).shape
        if (spread.k === 'obj') Object.assign(f, spread.f)
        continue
      }
      const r = this.resolve(e, depth + 1)
      f[key] = { s: r.shape, opt: r.opt }
    }
    return f
  }

  resolve(raw: string, depth = 0): Resolved {
    if (depth > MAX_DEPTH) return anything()
    const expr = raw.trim()
    const tailAt = scan(expr, 0, (_c, i) => TAIL.test(expr.slice(i)) && expr[i] === '.')
    const head = expr.slice(0, tailAt).trim()
    const checks = expr.slice(tailAt)
    if (head.startsWith('{')) return plain({ k: 'obj', f: this.fields(this.entries(head) ?? [], depth) })
    const call = /^([A-Za-z_][\w.]*)\(/.exec(head)
    if (call) return this.constructed(call[1]!, splitTop(inside(head, call[0].length - 1)), checks, depth)
    const fixed = constant(head, checks)
    if (fixed) return fixed
    const named = this.named(head, depth)
    if (named !== undefined) return this.resolve(named, depth + 1)
    if (head) this.unknown.add(head.slice(0, 60))
    return anything()
  }

  /** What `Name` or `Name.a.b` stands for in the index. */
  private named(head: string, depth: number): string | undefined {
    if (/^[A-Za-z_]\w*$/.test(head)) return this.index.get(head)
    const isPath = /^[A-Za-z_]\w*(\.\w+)+$/.test(head) && !head.startsWith('Schema.')
    return (isPath && this.member(head, depth)) || undefined
  }

  /** The shape of `name(...args)`. */
  private constructed(name: string, args: string[], checks: string, depth: number): Resolved {
    const [first = ''] = args
    switch (name) {
      case 'Schema.Struct':
        return plain({ k: 'obj', f: this.fields(this.entries(first || '{}') ?? [], depth) })
      case 'Schema.optional':
      case 'Schema.optionalKey':
      case 'Schema.UndefinedOr':
      case 'Schema.optionalWith':
        return { shape: this.resolve(first, depth + 1).shape, opt: true }
      case 'Schema.NullOr':
      case 'Schema.mutable':
      case 'Schema.Option':
      case 'Schema.suspend':
        return plain(this.resolve(first.replace(/^\(\)\s*=>\s*/, ''), depth + 1).shape)
      case 'Schema.Array':
      case 'Schema.NonEmptyArray':
      case 'Schema.mutableArray': {
        const min = name === 'Schema.NonEmptyArray' ? 1 : Number(/isMinLength\((\d+)\)/.exec(checks)?.[1] ?? 0)
        return plain({ k: 'arr', of: this.resolve(first, depth + 1).shape, ...(min ? { min } : {}) })
      }
      case 'Schema.Union':
      case 'Schema.Union.members': {
        const members = first.startsWith('[') ? splitTop(inside(first, 0)) : args
        return plain({ k: 'union', of: members.map((a) => this.resolve(a, depth + 1).shape) })
      }
      case 'Schema.Literal':
        return plain({ k: 'lit', v: [literal(first)] })
      case 'Schema.Literals':
      case 'Schema.Enum':
        return plain({ k: 'lit', v: splitTop(inside(first || '[]', 0)).map(literal) })
      case 'Schema.Record':
      case 'Schema.ReadonlyMap':
        return plain({ k: 'rec' })
      case 'Schema.TemplateLiteral':
        return plain({ k: 'str' })
    }
    const alias = this.index.get(name)
    if (alias !== undefined) return this.resolve(alias, depth + 1)
    this.unknown.add(name)
    return anything()
  }
}

function literal(text: string): Json {
  const t = text.trim()
  if (/^["'`]/.test(t)) return t.slice(1, -1)
  if (t === 'null') return null
  if (t === 'true' || t === 'false') return t === 'true'
  const n = Number(t)
  return Number.isNaN(n) ? t : n
}

/** The variants of a discriminated union: one entry per member object that carries a literal `type`. */
export function variants(r: Resolver, expr: string): { type: string; shape: Shape }[] {
  const s = r.resolve(expr).shape
  if (s.k !== 'union') return []
  const out: { type: string; shape: Shape }[] = []
  for (const m of s.of) {
    const t = m.k === 'obj' ? m.f.type?.s : undefined
    if (t?.k === 'lit' && typeof t.v[0] === 'string') out.push({ type: t.v[0], shape: m })
  }
  return out
}
