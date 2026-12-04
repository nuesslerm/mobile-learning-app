import { GALLERY_ENTRIES, GALLERY_SECTIONS } from '@lib/skin';
import { screen, waitFor, flowSkin } from '@lib/flow-test-harness';
import { describe, expect, it } from 'vitest';

import { app } from './app';

describe(`DS golden tests under the ${flowSkin} skin`, () => {
  it.each(['index', ...GALLERY_SECTIONS])('Given the %s section, when it opens, then the skin draws it', async (section) => {
    await app.render('/ds-golden-tests', section === 'index' ? {} : { search: { section } });

    await waitFor(() => expect(screen.getByTestId(`SkinGallery-${section}`)).toBeTruthy());
  });
});

describe('DS golden tests and the contract', () => {
  it('Given the contract, when its entries are listed, then every one has a section in DS golden tests', () => {
    expect(Object.values(GALLERY_ENTRIES).every((section) => GALLERY_SECTIONS.includes(section))).toBe(true);
    expect(Object.keys(GALLERY_ENTRIES).length).toBeGreaterThanOrEqual(54);
  });
});
