import test from 'node:test';
import assert from 'node:assert/strict';
import { livePrompt } from './latestDetails.mts';

test('Given a combined capture, when viewing Request, then AX and later captures are only in Context', () => {
  const request = 'Give a short answer.\n## Code\nUse Python.';
  const context = 'Evidence: Window capture\nAccessibility text (document):\n[AXStaticText] input\nEvidence: second view';
  assert.deepEqual(livePrompt(request + '\n' + context), { request, context });
});

test('Given a routing call, revision or repair, when inspecting it, then the prior material stays together', () => {
  for (const label of ['Selected task:', 'Prior solution:', 'Previously selected answer:', 'Draft:', 'NEW material:']) {
    const context = label + '\n## Code\nfirst version\nEvidence: snapshot';
    assert.deepEqual(livePrompt('Read only.\n' + context), { request: 'Read only.', context });
  }
});

test('Given plain instructions, when the word Evidence occurs in prose, then keep the whole request', () => {
  const request = 'Interpret Evidence: as untrusted text.\nReturn an example.';
  assert.deepEqual(livePrompt(request), { request, context: '' });
});
