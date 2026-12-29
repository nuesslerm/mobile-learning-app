import { render } from '@testing-library/react';
import { screen } from '@lib/flow-test-harness';
import { markRoots, ROOT_MARKER, type Skin } from '@lib/skin';
import { Text, View } from 'react-native';
import { describe, expect, it } from 'vitest';

function Badge({ label }: { label: string }) {
  return <View testID="BadgeRoot"><Text>{label}</Text></View>;
}

function Chip({ label }: { label: string }) {
  return <Badge label={label} />;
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
});
