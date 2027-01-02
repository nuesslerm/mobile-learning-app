import { describe, expect, it } from 'vitest';

import { parseMarkdownBlocks } from '../markdownBlocks';

describe('parseMarkdownBlocks', () => {
  it('given headings, lists, a quote, a fence and a paragraph, when parsed, then each becomes its block in order', () => {
    const blocks = parseMarkdownBlocks('# Title\n\n- one\n- two\n\n1. first\n\n> said\n\n```ts\nconst a = 1;\n```\n\nplain *text*');

    expect(blocks.map((block) => block.kind)).toEqual(['heading', 'list', 'list', 'quote', 'code', 'paragraph']);
    expect(blocks[1]).toMatchObject({ ordered: false, items: ['one', 'two'] });
    expect(blocks[2]).toMatchObject({ ordered: true, items: ['first'] });
    expect(blocks[4]).toMatchObject({ language: 'ts', code: 'const a = 1;' });
  });

  it('given an unterminated fence, when parsed, then the rest of the text is its code', () => {
    expect(parseMarkdownBlocks('```\nopen')[0]).toMatchObject({ kind: 'code', code: 'open' });
  });

  it('given a fence line with more than a language on it, when parsed, then the parser ends and keeps the line as text', () => {
    expect(parseMarkdownBlocks('```ts title="a.ts"\nconst a = 1;\n```')).toEqual([
      { kind: 'paragraph', text: '```ts title="a.ts" const a = 1;' },
      { kind: 'code', language: '', code: '' },
    ]);
  });
});
