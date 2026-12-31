import { describe, it } from 'vitest';
import { RuleTester } from 'oxlint/plugins-dev';

import rule from '../rules/use-case-runs-through-its-binding.js';

RuleTester.describe = describe;
RuleTester.it = it;

new RuleTester().run('use-case-runs-through-its-binding', rule as unknown as Parameters<RuleTester['run']>[1], {
  valid: [
    { code: "import { planHandlers } from '../state/plans'; const run = bindUseCases(planHandlers, ports); run({ kind: 'LoadPlan', slug });", filename: 'valid-bound.ts' },
    { code: "import { loadPlanHandler } from './plans'; export const planHandlers = { LoadPlan: loadPlanHandler };", filename: 'valid-listed.ts' },
    { code: 'function Row({ pressHandler }) { const closeHandler = () => 1; return () => { pressHandler(); closeHandler(); }; }', filename: 'valid-component.tsx' },
    { code: 'const handlers = []; listen((handler) => handlers.push(handler)); handlers[0]?.();', filename: 'valid-local-list.ts' },
    { code: "import { createPageHandlers } from './page'; const page = createPageHandlers(host);", filename: 'valid-factory.ts' },
    { code: "import { registerSkinSwitchHandler } from '@lib/skin'; registerSkinSwitchHandler(persist);", filename: 'valid-other-package.ts' },
  ],
  invalid: [
    { code: "import { loadPlanHandler } from './plans'; await loadPlanHandler({ kind: 'LoadPlan', slug }, ports);", filename: 'invalid-imported.ts', errors: [{ messageId: 'bare' }] },
    { code: 'export const loadPlanHandler = async () => 1; export const openPlanHandler = async (message, ports) => loadPlanHandler(message, ports);', filename: 'invalid-composed.ts', errors: [{ messageId: 'bare' }] },
    { code: 'import { planHandlers } from "./plans"; export const handlers = {}; handlers.LoadPlan(message, ports); planHandlers["LoadPlan"](message, ports);', filename: 'invalid-map.ts', errors: [{ messageId: 'bare' }, { messageId: 'bare' }] },
  ],
});
