import type { TextStyle } from 'react-native';
import { View } from 'react-native';

import { useSkin } from '../../SkinContext';
import { useSkinTheme } from '../../SkinThemeContext';
import type { ShowcaseState } from '../catalog';
import { stateItem } from '../stateItem';

const noop = () => undefined;

function useRowText(): { title: TextStyle; detail: TextStyle } {
  const { compact } = useSkinTheme();
  return {
    title: { color: compact.foreground, fontSize: 16, fontWeight: '600' },
    detail: { color: compact.muted, fontSize: 13 },
  };
}

function IconDefault() {
  const skin = useSkin();
  return <skin.Icon name="play" size={24} />;
}

function IconFilled() {
  const skin = useSkin();
  return <skin.Icon name="play" size={24} filled />;
}

export const ICON_STATES: readonly ShowcaseState[] = [
  { id: 'default', Component: IconDefault },
  { id: 'filled', Component: IconFilled },
];

function PlacedTextDefault() {
  const skin = useSkin();
  const text = useRowText();
  return <skin.PlacedText style={text.title}>Two Sum</skin.PlacedText>;
}

export const PlacedTextItem = stateItem({ id: 'placed-text', group: 'basics', title: 'PlacedText' }, [
  { id: 'default', Component: PlacedTextDefault },
]);

function CompactHeaderTitle() {
  const skin = useSkin();
  return <skin.CompactHeader title="Algorithms" onClose={noop} />;
}

function CompactHeaderBackWithActions() {
  const skin = useSkin();
  return (
    <skin.CompactHeader
      onClose={noop}
      closeIcon="chevron-left"
      trailing={<skin.CompactIconButton label="Save collection" icon="star" onPress={noop} />}
    />
  );
}

export const CompactHeaderItem = stateItem({ id: 'compact-header', group: 'navigation', title: 'CompactHeader' }, [
  { id: 'title', Component: CompactHeaderTitle, width: 'fill' },
  { id: 'back-with-actions', Component: CompactHeaderBackWithActions, width: 'fill' },
]);

function CompactIconButtonDefault() {
  const skin = useSkin();
  return <skin.CompactIconButton label="Save" icon="star" onPress={noop} />;
}

function CompactIconButtonFilled() {
  const skin = useSkin();
  return <skin.CompactIconButton label="Save" icon="star" filled onPress={noop} />;
}

function CompactIconButtonEmphasis() {
  const skin = useSkin();
  return <skin.CompactIconButton label="Play" icon="play" emphasis onPress={noop} />;
}

function CompactIconButtonDisabled() {
  const skin = useSkin();
  return <skin.CompactIconButton label="Save" icon="star" disabled onPress={noop} />;
}

export const CompactIconButtonItem = stateItem(
  { id: 'compact-icon-button', group: 'navigation', title: 'CompactIconButton' },
  [
    { id: 'default', Component: CompactIconButtonDefault },
    { id: 'filled', Component: CompactIconButtonFilled },
    { id: 'emphasis', Component: CompactIconButtonEmphasis },
    { id: 'disabled', Component: CompactIconButtonDisabled },
  ]
);

function DenseRow({ density }: { density: 'compact' | 'comfortable' }) {
  const skin = useSkin();
  const text = useRowText();
  return (
    <skin.DenseActionRow
      density={density}
      label="1. Two Sum"
      onPress={noop}
      trailing={<skin.CompactIconButton label="Actions for Two Sum" icon="ellipsis" onPress={noop} />}
    >
      <skin.PlacedText style={text.title}>1. Two Sum</skin.PlacedText>
      <skin.PlacedText style={text.detail}>Easy</skin.PlacedText>
    </skin.DenseActionRow>
  );
}

function DenseActionRowCompact() {
  return <DenseRow density="compact" />;
}

function DenseActionRowComfortable() {
  return <DenseRow density="comfortable" />;
}

export const DenseActionRowItem = stateItem({ id: 'dense-action-row', group: 'navigation', title: 'DenseActionRow' }, [
  { id: 'compact', Component: DenseActionRowCompact, width: 'fill' },
  { id: 'comfortable', Component: DenseActionRowComfortable, width: 'fill' },
]);

function Surface({ tone }: { tone: 'regular' | 'subtle' | 'overlay' }) {
  const skin = useSkin();
  const { compact } = useSkinTheme();
  return (
    <skin.FloatingSurface tone={tone}>
      <skin.PlacedText style={{ color: compact.foreground, fontSize: 16, fontWeight: '700' }}>Practice</skin.PlacedText>
    </skin.FloatingSurface>
  );
}

function FloatingSurfaceRegular() {
  return <Surface tone="regular" />;
}

function FloatingSurfaceSubtle() {
  return <Surface tone="subtle" />;
}

function FloatingSurfaceOverlay() {
  return <Surface tone="overlay" />;
}

export const FloatingSurfaceItem = stateItem({ id: 'floating-surface', group: 'navigation', title: 'FloatingSurface' }, [
  { id: 'regular', Component: FloatingSurfaceRegular },
  { id: 'subtle', Component: FloatingSurfaceSubtle },
  { id: 'overlay', Component: FloatingSurfaceOverlay },
]);

function FloatingBarDefault() {
  const skin = useSkin();
  const { compact } = useSkinTheme();
  return (
    <View style={{ height: 96 }}>
      <skin.FloatingBar bottom={12}>
        <skin.FloatingSurface>
          <skin.PlacedText style={{ color: compact.foreground, paddingHorizontal: 6 }}>Two Sum</skin.PlacedText>
        </skin.FloatingSurface>
        <skin.CompactIconButton label="Resume" icon="play" emphasis onPress={noop} />
      </skin.FloatingBar>
    </View>
  );
}

export const FloatingBarItem = stateItem({ id: 'floating-bar', group: 'navigation', title: 'FloatingBar' }, [
  { id: 'default', Component: FloatingBarDefault, width: 'fill' },
]);

function SearchPillEmpty() {
  const skin = useSkin();
  return <skin.SearchPill value="" onChangeText={noop} testID="ShowcaseSearchPill-empty" />;
}

function SearchPillFilled() {
  const skin = useSkin();
  return <skin.SearchPill value="two sum" onChangeText={noop} testID="ShowcaseSearchPill-filled" />;
}

function SearchPillWithCancel() {
  const skin = useSkin();
  return <skin.SearchPill value="two sum" onChangeText={noop} onCancel={noop} testID="ShowcaseSearchPill-with-cancel" />;
}

export const SearchPillItem = stateItem({ id: 'search-pill', group: 'navigation', title: 'SearchPill' }, [
  { id: 'empty', Component: SearchPillEmpty, width: 'fill' },
  { id: 'filled', Component: SearchPillFilled, width: 'fill' },
  { id: 'with-cancel', Component: SearchPillWithCancel, width: 'fill' },
]);

// A pause this long keeps the label at rest, so a capture never catches it mid-scroll.
const RESTING = 600000;

function MarqueeLabelFits() {
  const skin = useSkin();
  const text = useRowText();
  return <skin.MarqueeLabel label="1. Two Sum" pauseMs={RESTING} textStyle={text.title} />;
}

function MarqueeLabelOverflows() {
  const skin = useSkin();
  const text = useRowText();
  return (
    <View style={{ width: 160 }}>
      <skin.MarqueeLabel
        label="3. Longest Substring Without Repeating Characters"
        pauseMs={RESTING}
        textStyle={text.title}
      />
    </View>
  );
}

export const MarqueeLabelItem = stateItem({ id: 'marquee-label', group: 'navigation', title: 'MarqueeLabel' }, [
  { id: 'fits', Component: MarqueeLabelFits },
  { id: 'overflows', Component: MarqueeLabelOverflows },
]);

function MenuPanelClosed() {
  const skin = useSkin();
  return (
    <skin.MenuPanel
      icon="ellipsis"
      size={42}
      accessibilityLabel="Library actions"
      testID="ShowcaseMenuPanel"
      items={[
        { label: 'Share', icon: 'share', testID: 'ShowcaseMenuShare', onPress: noop },
        { label: 'Add to List', icon: 'star', testID: 'ShowcaseMenuAdd', onPress: noop },
      ]}
    />
  );
}

export const MenuPanelItem = stateItem({ id: 'menu-panel', group: 'navigation', title: 'MenuPanel' }, [
  { id: 'closed', Component: MenuPanelClosed },
]);
