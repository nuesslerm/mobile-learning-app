import { afterEach, describe, expect, it, vi } from 'vitest';

import { VoiceEditTransportError } from '../../domain/ports';
import { createLiveVoiceEditTransport } from '../voiceEditTransport';

const request = { transcript: 'rename x to y', currentCode: 'x = 1', language: 'python', source: 'voice' as const, editId: 'e1' };
const answer = (body: unknown) => vi.stubGlobal('fetch', vi.fn(async () => new Response(JSON.stringify(body))));

describe('the planner reply on the phone', () => {
  afterEach(() => vi.unstubAllGlobals());

  it('given a reply of the server contract, when a plan is asked for, then the alternatives come back with the wall time', async () => {
    answer({ transcript: 'rename x to y', alternatives: [{ id: 'a', label: 'Rename', summary: 'x to y', confidence: 0.9, commands: [{ type: 'renameSymbol', position: 0, newName: 'y' }] }] });

    const plan = await createLiveVoiceEditTransport().plan(request);

    expect(plan.alternatives[0]?.commands).toEqual([{ type: 'renameSymbol', position: 0, newName: 'y' }]);
    expect(typeof plan.wallMs).toBe('number');
  });

  it('given a reply that breaks the contract, when a plan is asked for, then the turn fails as a transport error instead of reaching the editor', async () => {
    answer({ transcript: 't', alternatives: [{ id: 'a', label: 'x', summary: 'x', confidence: 3, commands: [] }] });

    await expect(createLiveVoiceEditTransport().plan(request)).rejects.toBeInstanceOf(VoiceEditTransportError);
  });
});
