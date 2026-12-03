// The stdio loop of a driver: one request line at a time, or up to MIMIC_DRIVER_CONCURRENCY at once; the protocol itself is in protocol.ts.
import { StringDecoder } from 'node:string_decoder'

import { answer, type Driver, type Json } from '../core/protocol.ts'

/** Lines end at \n only: readline also ends them at U+2028 and U+2029, which a request may carry inside a string. */
async function* lines(input: NodeJS.ReadableStream): AsyncGenerator<string> {
  const decoder = new StringDecoder('utf8')
  let rest = ''
  for await (const chunk of input) {
    rest += typeof chunk === 'string' ? chunk : decoder.write(chunk as Buffer)
    let end: number
    while ((end = rest.indexOf('\n')) >= 0) {
      yield rest.slice(0, end).replace(/\r$/, '')
      rest = rest.slice(end + 1)
    }
  }
  rest += decoder.end()
  if (rest !== '') yield rest
}

const isControl = (line: string) => /^\s*\{\s*"(hello|reset)"/.test(line)

export async function serve(driver: Driver, input: NodeJS.ReadableStream, output: NodeJS.WritableStream): Promise<void> {
  const limit = Math.max(1, Number(process.env.MIMIC_DRIVER_CONCURRENCY ?? 1) || 1)
  const inflight = new Set<Promise<void>>()
  const write = (reply: Json) => void output.write(JSON.stringify(reply) + '\n')
  for await (const line of lines(input)) {
    if (line.trim() === '') continue
    if (limit === 1 || isControl(line)) {
      await Promise.all(inflight)
      write(await answer(driver, line))
      continue
    }
    while (inflight.size >= limit) await Promise.race(inflight)
    const p: Promise<void> = answer(driver, line).then(write).finally(() => inflight.delete(p))
    inflight.add(p)
  }
  await Promise.all(inflight)
  await driver.close?.()
}
