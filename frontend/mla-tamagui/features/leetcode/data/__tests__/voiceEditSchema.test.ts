import { readFileSync } from 'node:fs';

import { describe, expect, it } from 'vitest';

import { generate, OUTPUT } from '../../../../scripts/voice-edit-schema.mjs';
import { voiceEditResponseSchema } from '../voiceEditSchema.generated';

const alternative = (commands: unknown[], over: Record<string, unknown> = {}) => ({ id: 'a', label: 'Rename', summary: 'Renames x', confidence: 0.8, commands, ...over });
const reply = (...alternatives: unknown[]) => ({ transcript: 'rename x to y', alternatives });

describe('the voice-edit reply schema generated from the server type', () => {
  it('given the schema the Rust type emits, when the phone file is generated again, then it is the committed file', () => {
    expect(readFileSync(OUTPUT, 'utf8')).toBe(generate());
  });

  it.each([
    ['a line command', { type: 'replaceLines', startLine: 2, endLine: 3, newText: 'x = 1' }],
    ['an offset command', { type: 'replaceRange', start: 0, end: 4, newText: 'y' }],
    ['a rename', { type: 'renameSymbol', position: 8, newName: 'high' }],
    ['an extraction', { type: 'extractBlock', start: 10, end: 40, newName: 'helper' }],
  ])('given a reply with %s, when it is parsed, then it is accepted with the command kept', (_, command) => {
    const parsed = voiceEditResponseSchema.parse(reply(alternative([command])));

    expect(parsed.alternatives[0]?.commands[0]).toEqual(command);
  });

  it.each([
    ['a negative offset', alternative([{ type: 'insertAt', position: -1, text: 'x' }])],
    ['a line number of zero for a replacement', alternative([{ type: 'replaceLines', startLine: 0, endLine: 1, newText: '' }])],
    ['an empty rename target', alternative([{ type: 'renameSymbol', position: 1, newName: '' }])],
    ['a command of an unknown type', alternative([{ type: 'teleport' }])],
    ['a confidence above one', alternative([], { confidence: 1.5 })],
    ['an empty label', alternative([], { label: '' })],
  ])('given a reply with %s, when it is parsed, then the whole reply is refused', (_, bad) => {
    expect(voiceEditResponseSchema.safeParse(reply(bad)).success).toBe(false);
  });
});
