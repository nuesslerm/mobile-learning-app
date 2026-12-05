import { z } from 'zod';

import { useConsoleCasesStore } from '../state/console/consoleCasesStore';

export const consoleCasesProjectionSchema = z.strictObject({
  problemId: z.string().min(1),
  customCaseIds: z.array(z.string().regex(/^custom:[0-9]+$/)),
  selectedCaseId: z.string().regex(/^(bundled|custom):[0-9]+$/).nullable(),
});

export const consoleCasesTransitionSchema = z.strictObject({
  kind: z.literal('state'),
  projection: z.literal('leetcode.console-cases/1'),
  runId: z.string().min(1),
  before: consoleCasesProjectionSchema,
  after: consoleCasesProjectionSchema,
});

export function readConsoleCasesProjection(problemId: string): z.infer<typeof consoleCasesProjectionSchema> {
  const state = useConsoleCasesStore.getState();
  return consoleCasesProjectionSchema.parse({
    problemId,
    customCaseIds: state.drafts[problemId]?.items.map(({ id }) => id) ?? [],
    selectedCaseId: state.selected[problemId] ?? null,
  });
}
