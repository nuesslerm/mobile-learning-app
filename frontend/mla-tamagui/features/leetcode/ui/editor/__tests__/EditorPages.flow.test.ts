import { describe, expect, it } from 'vitest';

import { EditorPages, type Owner } from '../EditorPage';

const owner = (): Owner => ({
  host: 'host',
  props: { current: { nativeRef: { current: null }, onData: () => undefined } as unknown as Owner['props']['current'] },
});

describe('the resident editor pages', () => {
  it('given nothing has loaded, when an editor takes a page, then it gets a page that is not ready and two spares remain', () => {
    const pages = new EditorPages({ html: '<p/>' });
    const before = pages.snapshot().length;

    pages.attach(owner());

    expect(pages.snapshot()).toHaveLength(before + 1);
    expect(pages.snapshot().filter((page) => !page.owner)).toHaveLength(2);
  });

  it('given the second spare has loaded, when an editor takes a page, then it gets the loaded one and not the first in line', () => {
    const pages = new EditorPages({ html: '<p/>' });
    const [first, second] = pages.snapshot();
    second.ready = '{"type":"ready"}';
    const received: string[] = [];
    const taker = owner();
    taker.props.current.onData = (raw) => received.push(raw);

    pages.attach(taker);

    expect(second.owner).toBe(taker);
    expect(first.owner).toBeUndefined();
    expect(received).toEqual(['{"type":"ready"}']);
  });

  it('given an editor opened right after another, when both take pages, then each has its own page and two spares are still waiting', () => {
    const pages = new EditorPages({ html: '<p/>' });
    const one = owner();
    const two = owner();

    pages.attach(one);
    pages.attach(two);

    const taken = pages.snapshot().filter((page) => page.owner);
    expect(taken).toHaveLength(2);
    expect(taken[0]).not.toBe(taken[1]);
    expect(pages.snapshot().filter((page) => !page.owner)).toHaveLength(2);
  });

  it('given an editor that leaves, when it detaches, then its page is dropped and the spares stay', () => {
    const pages = new EditorPages({ html: '<p/>' });
    const detach = pages.attach(owner());

    detach();

    expect(pages.snapshot().filter((page) => page.owner)).toHaveLength(0);
    expect(pages.snapshot()).toHaveLength(2);
  });
});
