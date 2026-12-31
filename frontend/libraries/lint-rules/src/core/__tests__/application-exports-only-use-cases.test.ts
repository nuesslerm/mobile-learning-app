import { describe, it } from 'vitest';
import { RuleTester } from 'oxlint/plugins-dev';

import rule from '../rules/application-exports-only-use-cases.js';

RuleTester.describe = describe;
RuleTester.it = it;

new RuleTester().run('application-exports-only-use-cases', rule as unknown as Parameters<RuleTester['run']>[1], {
  valid: [
    { code: 'export const loadPlanHandler = async (message, ports) => ports.plans.read(message.slug);', filename: 'valid-handler.ts' },
    { code: 'export const planHandlers = { LoadPlan: loadPlanHandler };', filename: 'valid-handlers.ts' },
    { code: 'export function usePlan(slug) { return useQuery(slug); } export const usePlanStore = create(() => ({}));', filename: 'valid-hooks.ts' },
    { code: 'export function DashboardsUseCasesProvider({ children }) { return children; }', filename: 'valid-provider.tsx' },
    { code: "export type LoadPlan = { kind: 'LoadPlan' }; export interface Plan { slug: string } export type { Series } from './series';", filename: 'valid-types.ts' },
    { code: 'function keyOf(slug) { return [slug]; } const MAX = 3;', filename: 'valid-private.ts' },
  ],
  invalid: [
    { code: 'export function nextMastery(rung) { return rung + 1; }', filename: 'invalid-rule.ts', errors: [{ messageId: 'other' }] },
    { code: 'export const MAX = 3, planQuery = () => ({});', filename: 'invalid-values.ts', errors: [{ messageId: 'other' }, { messageId: 'other' }] },
    { code: 'export function useDashboardsPorts() { return useContext(Ports); }', filename: 'invalid-ports.ts', errors: [{ messageId: 'ports' }] },
    { code: "export * from './plans';", filename: 'invalid-star.ts', errors: [{ messageId: 'all' }] },
    { code: 'const load = () => 1; export { load };', filename: 'invalid-specifier.ts', errors: [{ messageId: 'other' }] },
    { code: 'export default function plan() {}', filename: 'invalid-default.ts', errors: [{ messageId: 'other' }] },
  ],
});
