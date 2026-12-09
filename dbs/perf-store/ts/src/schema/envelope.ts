import { z } from 'zod';
import { perfReportDocumentSchema } from './PerfReportDocument';

// What `wf perf report --json` prints: the document plus "ok": true.
export const perfReportEnvelopeSchema = perfReportDocumentSchema.extend({ ok: z.literal(true) });
export type PerfReportEnvelope = z.infer<typeof perfReportEnvelopeSchema>;
