// frontend/libraries/remote-chat-agent-contracts/src/core/contracts/health.ts
//
// `GET /health` — see `backend/remote-chat-agent/service/src/api`.
import { z } from 'zod';

export const HealthResponseSchema = z.object({
  status: z.literal('ok'),
});
export type HealthResponse = z.infer<typeof HealthResponseSchema>;
