import { ALL_SKINS, DESIGN_LABELS, GALLERY_ENTRIES, GALLERY_SECTIONS } from '@lib/skin';
import { screen, userEvent, waitFor, flowSkin } from '@lib/flow-test-harness';
import { describe, expect, it } from 'vitest';

import { app } from '../../app';

describe(`DS golden tests under the ${flowSkin} skin`, () => {
  it.each(['index', ...GALLERY_SECTIONS])('Given the %s section, when it opens, then the skin draws it', async (section) => {
    await app.render('/ds-golden-tests', section === 'index' ? {} : { search: { section } });

    await waitFor(() => expect(screen.getByTestId(`SkinGallery-${section}`)).toBeTruthy());
  });
});

describe('DS golden tests skin switch', () => {
  it('Given a dev/lab build, when another skin is picked in the bottom sheet, then the gallery still draws and keeps the selector', async () => {
    const session = await app.render('/ds-golden-tests');
    expect(await screen.findByTestId('GallerySkinSwitch')).toBeTruthy();
    const other = ALL_SKINS.find((id) => id !== flowSkin) ?? flowSkin;

    await session.tap('GallerySkinSwitch');
    await userEvent.click(await screen.findByText(DESIGN_LABELS[other]));

    await waitFor(() => expect(screen.getByTestId('SkinGallery-index')).toBeTruthy());
    expect(screen.getByTestId('GallerySkinSwitch')).toBeTruthy();
  });
});

describe('DS golden tests skin switch keeps the screen', () => {
  it('Given a draft typed in the chat section, when another skin is picked, then the section and the draft stay', async () => {
    await app.render('/ds-golden-tests', { search: { section: 'chat' } });
    const other = ALL_SKINS.find((id) => id !== flowSkin) ?? flowSkin;
    const draft = () => screen.getByPlaceholderText('Message the agent') as HTMLTextAreaElement;
    await userEvent.type(await screen.findByPlaceholderText('Message the agent'), '!!');

    await userEvent.click(await screen.findByTestId('GallerySkinSwitch'));
    await userEvent.click(await screen.findByText(DESIGN_LABELS[other]));

    await waitFor(() => expect(screen.getByTestId('GallerySkinSwitch')).toBeTruthy());
    expect(screen.getByTestId('SkinGallery-chat')).toBeTruthy();
    expect(draft().value).toBe('Looks right. Ship it!!');
  });
});

describe('DS golden tests and the contract', () => {
  it('Given the contract, when its entries are listed, then every one has a section in DS golden tests', () => {
    expect(Object.values(GALLERY_ENTRIES).every((section) => GALLERY_SECTIONS.includes(section))).toBe(true);
    expect(Object.keys(GALLERY_ENTRIES).length).toBeGreaterThanOrEqual(54);
  });
});
