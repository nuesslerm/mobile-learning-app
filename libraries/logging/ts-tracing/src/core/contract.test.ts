import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { ATTR, LLM_CHAT, UI_FCP, UI_LCP, dbSpan, httpClientSpan, httpServerSpan, appSpan } from './contract';

type Contract = {
  spans: Record<string, { attributes: string[] }>;
  examples: { span: string; with: Record<string, string>; name: string }[];
};

const contract = JSON.parse(readFileSync(new URL('../../../spans.json', import.meta.url), 'utf8')) as Contract;

describe('span contract shared with the Rust telemetry crate', () => {
  it('builds every example name of the contract', () => {
    // Given the shared contract file, when TypeScript builds each example, then the names match
    const build: Record<string, (w: Record<string, string>) => string> = {
      llm: () => LLM_CHAT,
      app: (w) => appSpan(w.use_case!),
      db: (w) => dbSpan(w.store!, w.op!),
      'http.client': (w) => httpClientSpan(w.method!, w.route!),
      'http.server': (w) => httpServerSpan(w.method!, w.route!),
      'ui.fcp': () => UI_FCP,
      'ui.lcp': () => UI_LCP,
    };
    for (const e of contract.examples) {
      expect(build[e.span], `no builder for ${e.span}`).toBeDefined();
      expect(build[e.span]!(e.with)).toBe(e.name);
    }
  });

  it('names exactly the attribute keys of the contract', () => {
    const declared = new Set(Object.values(contract.spans).flatMap((s) => s.attributes));
    expect(new Set(Object.values(ATTR))).toEqual(declared);
  });
});
