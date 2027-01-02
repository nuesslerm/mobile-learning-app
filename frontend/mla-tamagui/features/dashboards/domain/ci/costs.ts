import { z } from 'zod';

const provider = z.object({
  provider: z.string(),
  ok: z.boolean(),
  currency: z.string().nullish(),
  spend: z.number().nullish(),
});

/** What each cache provider cost this month; written by `wf ci cost --publish`. */
export const cacheCostsSchema = z.object({ ok: z.literal(true), schemaVersion: z.literal(1), generatedAt: z.string(), providers: z.array(provider) });
export type CacheCosts = z.infer<typeof cacheCostsSchema>;

const NAMES: Record<string, string> = { azure: 'Azure', b2: 'Backblaze B2', r2: 'Cloudflare R2' };
const SIGNS: Record<string, string> = { EUR: '€', USD: '$' };

export function costLines(costs: CacheCosts): { provider: string; amount: string }[] {
  return costs.providers.map((p) => {
    const currency = p.currency ?? '';
    const known = p.ok && typeof p.spend === 'number';
    return { provider: NAMES[p.provider] ?? p.provider, amount: known ? `${SIGNS[currency] ?? `${currency} `}${(p.spend ?? 0).toFixed(2)}` : 'not reported' };
  });
}
