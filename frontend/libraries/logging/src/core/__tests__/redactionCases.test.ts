import { readFileSync } from 'node:fs';
import { describe, it, expect } from 'vitest';

import { createScrubber, scrubSecrets } from '../primitives/secretRedaction.js';

type Cases = {
  keys: { name: string; sensitive: boolean }[];
  scrub: { what: string; secrets: string[]; input: string; output: string }[];
  fields: { what: string; key: string; value: string; output: string }[];
};

const cases: Cases = JSON.parse(readFileSync(new URL('../../../../../../libraries/logging/cases.json', import.meta.url), 'utf8'));

describe('given the shared redaction cases (libraries/logging/cases.json)', () => {
  it.each(cases.keys)('when the name is $name then it is sensitive: $sensitive', ({ name, sensitive }) => {
    expect(scrubSecrets({ [name]: 'value' })[name] === '[REDACTED]').toBe(sensitive);
  });

  it.each(cases.scrub)('when scrubbing, then $what', ({ secrets, input, output }) => {
    expect(createScrubber({ extraSecretValues: secrets })(input)).toBe(output);
  });

  it.each(cases.fields)('when a field is scrubbed, then $what', ({ key, value, output }) => {
    expect(createScrubber()({ [key]: value })[key]).toBe(output);
  });
});
