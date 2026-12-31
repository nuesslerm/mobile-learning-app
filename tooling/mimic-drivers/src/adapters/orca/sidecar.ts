// The Orca codec sidecar of the step interpreter: the phone's own pinned `DirectRpcClient` (keys, e2ee handshake, request tracker) behind one
// JSON object per line on stdio (docs/solutions/testing/mimic-orca-phone-protocol.md). The host comes from the environment as for the `script` driver
// (target.ts), or is an orcad provisioned at the pin. Control lines carry an `id` and are answered `{id, ok}` or `{id, error}`; frames of an open
// stream and the end of the connection are unsolicited `{event}` lines in arrival order. Every decision (windows, ordering, masking, step
// shapes) is the Rust interpreter's; this process only reports what crossed the client.
import { createInterface } from 'node:readline'
import { waitUntil } from '@lib/waits'
import type { Json } from '../../core/protocol.ts'
import { toolchainLockHash } from '../lock.ts'
import { readPin } from '../orca-lib/pin.ts'
import { shared, type Shared } from '../../core/session.ts'
import { connected, maskPaths, withoutId } from './client.ts'
import { launcher, type Launch } from './index.ts'
import { loadPhone, type PhoneClient, type PhoneModule } from './phone.ts'
import type { Target } from './target.ts'

export type Control =
  | { op: 'hello' }
  | { op: 'reset' }
  | { op: 'tap'; input?: { handshake?: boolean; close?: boolean } }
  | { op: 'connect'; input?: { timeout_ms?: number; device_token?: string; server_public_key_b64?: string } }
  | { op: 'request'; input: { method: string; params?: Json; timeout_ms?: number } }
  | { op: 'subscribe'; input: { method: string; params?: Json } }
  | { op: 'unsubscribe'; input: { sub: string } }
  | { op: 'close' }
  | { op: 'quit' }

export type Message = Control & { id?: string }

export type Deps = { launch: () => Promise<Launch>; load: () => Promise<PhoneModule>; emit: (line: Json) => void }

/** Bytes inside a decoded frame become base64, so a frame is always JSON. */
export function jsonSafe(value: unknown): Json {
  if (value instanceof Uint8Array) return Buffer.from(value).toString('base64')
  if (Array.isArray(value)) return value.map(jsonSafe)
  if (value !== null && typeof value === 'object') return Object.fromEntries(Object.entries(value).map(([k, v]) => [k, jsonSafe(v)]))
  return (value ?? null) as Json
}

const BASE64ISH = /^[A-Za-z0-9+/_-]{20,}={0,2}$/

/** A handshake frame with what changes per run shaped: base64 keys and nonces become `<b64:N>` (N the decoded length) and the device token its name. */
export function maskHandshake(value: unknown, token: string): Json {
  if (typeof value === 'string') {
    if (token && value === token) return '<device-token>'
    return BASE64ISH.test(value) ? `<b64:${Buffer.from(value.replaceAll('-', '+').replaceAll('_', '/'), 'base64').length}>` : value
  }
  if (Array.isArray(value)) return value.map((v) => maskHandshake(v, token))
  if (value !== null && typeof value === 'object') return Object.fromEntries(Object.entries(value).map(([k, v]) => [k, maskHandshake(v, token)]))
  return (value ?? null) as Json
}

type CloseTap = ((code: number, reason: string) => void) | undefined
let closeTap: CloseTap

/** Every WebSocket the client opens reports its close to `closeTap` while one is set. Installed once; the client itself is unchanged. */
function installCloseTap() {
  const g = globalThis as unknown as { WebSocket: typeof WebSocket; __mimicCloseTapInstalled?: boolean }
  if (g.__mimicCloseTapInstalled) return
  g.__mimicCloseTapInstalled = true
  const Native = g.WebSocket
  g.WebSocket = class extends Native {
    constructor(...args: ConstructorParameters<typeof WebSocket>) {
      super(...args)
      this.addEventListener('close', (e) => closeTap?.(e.code, e.reason))
    }
  } as typeof WebSocket
}

export function sidecar(deps: Deps) {
  let held: Shared<Target> | undefined
  let client: PhoneClient | undefined
  const disposers = new Map<string, () => void>()
  let counter = 0
  let wantHandshake = false
  let wantClose = false
  let closeSeen = false
  const target = async () => {
    held ??= shared<Target>((use) => deps.launch().then((launch) => launch(use)))
    return (await held.get()).server
  }
  const drop = () => {
    for (const dispose of disposers.values()) dispose()
    disposers.clear()
    client?.close()
    client = undefined
  }
  const connect = async (input: Extract<Message, { op: 'connect' }>['input']): Promise<Json> => {
    drop()
    const { DirectRpcClient } = await deps.load()
    const host = await target()
    const token = input?.device_token ?? host.deviceToken
    installCloseTap()
    ;(globalThis as { __mimicHandshakeTap?: unknown }).__mimicHandshakeTap = wantHandshake
      ? (e: { stage: string; dir: string; payload: unknown }) => deps.emit({ event: 'handshake', stage: e.stage, dir: e.dir, payload: maskHandshake(e.payload, token) })
      : undefined
    closeTap = wantClose
      ? (code, reason) => {
          deps.emit({ event: 'close', code, reason })
          closeSeen = true
        }
      : undefined
    client = new DirectRpcClient(host.endpoint, token, input?.server_public_key_b64 ?? host.serverPublicKeyB64, {})
    return { state: await connected(client, input?.timeout_ms ?? 10_000) }
  }
  const request = async (phone: PhoneClient, { method, params, timeout_ms }: Extract<Message, { op: 'request' }>['input']): Promise<Json> => {
    try {
      return { response: maskPaths(withoutId(await phone.sendRequest(method, params ?? undefined, { timeoutMs: timeout_ms ?? 10_000 }))) }
    } catch (e) {
      return { client_error: (e as Error).message }
    }
  }
  return {
    async handle(message: Message): Promise<Json> {
      switch (message.op) {
        case 'hello':
          return { hello: { name: 'mimic-orca-phone', protocol: 'mimic-orca-phone/1', target_version: readPin().version, toolchain_lock_hash: toolchainLockHash() } }
        case 'reset':
          drop()
          wantHandshake = false
          wantClose = false
          return {}
        case 'tap':
          wantHandshake = message.input?.handshake === true
          wantClose = message.input?.close === true
          return {}
        case 'connect':
          return connect(message.input)
        case 'request':
          return client ? request(client, message.input) : { client_error: 'not connected' }
        case 'subscribe': {
          if (!client) return { client_error: 'not connected' }
          const sub = `s${counter++}`
          const { method, params } = message.input
          const frame = (payload: unknown) => deps.emit({ event: 'frame', sub, kind: 'json', payload: maskPaths(jsonSafe(payload)) })
          disposers.set(sub, client.subscribe(method, params ?? null, frame, { onBinaryFrame: frame }))
          return { sub }
        }
        case 'unsubscribe': {
          disposers.get(message.input.sub)?.()
          disposers.delete(message.input.sub)
          return {}
        }
        case 'close': {
          // the close event of the socket arrives a moment after the client closes it: it is emitted before this reply
          closeSeen = false
          const wait = wantClose && client ? waitUntil('the socket to report its close', { deadlineMs: 1000 }, () => (closeSeen ? true : undefined)).catch(() => undefined) : Promise.resolve()
          drop()
          await wait
          return { state: 'disconnected' }
        }
        case 'quit':
          drop()
          await held?.close()
          held = undefined
          return {}
      }
    },
    get handshake() {
      return wantHandshake
    }
  }
}

/** Reads one control line at a time and answers each; the process ends after `quit` or when the input does. */
export async function serveSidecar(input: NodeJS.ReadableStream, write: (line: string) => void, deps: Partial<Deps> = {}): Promise<void> {
  const emit = (line: Json) => write(JSON.stringify(line))
  const side = sidecar({ launch: () => launcher(process.env), load: loadPhone, emit, ...deps })
  for await (const line of createInterface({ input })) {
    if (!line.trim()) continue
    const message = JSON.parse(line) as Message
    try {
      emit({ id: message.id ?? null, ok: await side.handle(message) })
    } catch (e) {
      // the interpreter sees only a failed op; the reason belongs in the job log
      process.stderr.write(`orca sidecar: ${message.op} failed: ${(e as Error).stack ?? String(e)}\n`)
      emit({ id: message.id ?? null, error: (e as Error).message })
    }
    if (message.op === 'quit') return
  }
  await side.handle({ op: 'quit' })
}
