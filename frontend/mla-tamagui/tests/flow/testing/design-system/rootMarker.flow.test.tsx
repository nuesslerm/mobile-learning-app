import { act, render } from '@testing-library/react';
import { screen } from '@lib/flow-test-harness';
import { GALLERY_ENTRIES, markRoots, ROOT_MARKER, type Skin } from '@lib/skin';
import { useSyncExternalStore } from 'react';
import { createPortal } from 'react-dom';
import { hydrateRoot } from 'react-dom/client';
import { renderToString } from 'react-dom/server';
import { Text, View } from 'react-native';
import { describe, expect, it } from 'vitest';

function Badge({ label }: { label: string }) {
  return <View testID="BadgeRoot"><Text>{label}</Text></View>;
}

function Chip({ label }: { label: string }) {
  return <Badge label={label} />;
}

function OpenedSheet() {
  const hydrated = useSyncExternalStore(() => () => {}, () => true, () => false);
  return hydrated ? createPortal(<Text>Two Sum</Text>, document.body) : null;
}

describe('design system root marker', () => {
  it('Given a skin with marked members, When one renders another, Then each drawn root sits in a boxless wrapper named after its member', () => {
    const skin = markRoots({ Badge, Chip } as unknown as Skin) as unknown as { Badge: typeof Badge; Chip: typeof Chip };

    render(
      <View testID="Screen" style={{ flexDirection: 'row' }}>
        <skin.Chip label="New" />
        <skin.Badge label="Old" />
      </View>,
    );

    const [chip, badge] = Array.from(screen.getByTestId('Screen').children);
    expect([chip.getAttribute(ROOT_MARKER), badge.getAttribute(ROOT_MARKER)]).toEqual(['Chip', 'Badge']);
    expect([getComputedStyle(chip).display, getComputedStyle(badge).display]).toEqual(['contents', 'contents']);
    expect(screen.getAllByTestId('BadgeRoot').map((root) => root.textContent)).toEqual(['New', 'Old']);
    expect(chip.firstElementChild).toBe(screen.getAllByTestId('BadgeRoot')[0]);
  });

  it('Given a page exported without its overlay, When the browser hydrates it with the overlay open, Then nothing mismatches', async () => {
    const skin = markRoots({ Sheet: OpenedSheet } as unknown as Skin) as unknown as { Sheet: typeof OpenedSheet };
    const page = document.body.appendChild(document.createElement('div'));
    page.innerHTML = renderToString(<View />);
    const mismatches: unknown[] = [];

    await act(async () => { hydrateRoot(page, <View><skin.Sheet /></View>, { onRecoverableError: (error) => mismatches.push(error) }); });

    expect(screen.getByText('Two Sum')).toBeTruthy();
    expect(mismatches).toEqual([]);
  });

  it('Given the gallery\'s overlay sections, When a skin is marked, Then only the parts drawn inside a sheet carry a marker', () => {
    const overlays = Object.entries(GALLERY_ENTRIES).filter(([, section]) => /^(overlay|sheet)-|^image-viewer$/.test(section)).map(([name]) => name);
    const plain = Object.fromEntries(overlays.map((name) => [name, () => null]));

    const marked = Object.entries(markRoots(plain as unknown as Skin)).filter(([name, member]) => member !== plain[name]).map(([name]) => name);

    expect(marked.sort()).toEqual(['SheetHeader', 'SheetPager', 'SheetScroll']);
  });
});
