import { z } from 'zod';
import { ciReportDocumentSchema } from './CiReportDocument';

// What `wf ci db report` prints and writes: the document plus "ok": true.
export const ciReportEnvelopeSchema = ciReportDocumentSchema.extend({ ok: z.literal(true) });
export type CiReportEnvelope = z.infer<typeof ciReportEnvelopeSchema>;
