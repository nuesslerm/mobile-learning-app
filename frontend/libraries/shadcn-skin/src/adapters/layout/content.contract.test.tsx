import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';

import { Markdown } from './content';

describe('Given Markdown with one block of each kind', () => {
  it('when the skin draws it, then every text shows in order, without its markers', () => {
    const drawn = renderToStaticMarkup(<Markdown content={'# Title\n\n- one\n- two\n\n1. first\n\n> said\n\n```ts\nconst a = 1;\n```\n\nplain *text*'} />);
    const shown = drawn.replace(/<[^>]*>/g, ' ').replace(/\s+/g, ' ').trim();

    expect(shown).toMatch(/^Title .*one .*two .*first said .*const a = 1; .*plain text$/);
    expect(shown).not.toMatch(/[#>`*]/);
  });
});
