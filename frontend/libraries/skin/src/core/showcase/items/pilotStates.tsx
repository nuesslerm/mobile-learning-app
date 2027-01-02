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

/** A problem of a list: its difficulty as a badge before the title, its actions in a menu at the end. */
function ProblemRow({ difficulty, tint }: { difficulty: string; tint: 'green' | 'gold' | 'red' }) {
  const skin = useSkin();
  const { compact } = useSkinTheme();
  return (
    <skin.DenseActionRow
      density="comfortable"
      label="1. Two Sum"
      onPress={noop}
      trailing={
        <skin.MenuPanel
          icon="ellipsis"
          size={34}
          accessibilityLabel="Actions for Two Sum"
          testID="ShowcaseProblemActions"
          glass
          placement="overlap"
          panelWidth={246}
          panelRadius={30}
          items={[
            { label: 'Share', icon: 'share', testID: 'ShowcaseProblemShare', onPress: noop },
            { label: 'Add to List', icon: 'star', testID: 'ShowcaseProblemAdd', onPress: noop },
          ]}
        />
      }
    >
      <View style={{ flexDirection: 'row', alignItems: 'center', gap: 9 }}>
        <skin.PlacedText
          style={{ paddingHorizontal: 4, paddingVertical: 1, borderRadius: 3, minWidth: 38, textAlign: 'center', fontSize: 11, fontWeight: '700', color: compact[tint], backgroundColor: `${compact[tint]}23` }}
        >
          {difficulty}
        </skin.PlacedText>
        <skin.PlacedText numberOfLines={1} style={{ flex: 1, fontSize: 15, fontWeight: '600', color: compact.foreground }}>
          1. Two Sum
        </skin.PlacedText>
      </View>
    </skin.DenseActionRow>
  );
}

function DenseActionRowProblem() {
  return <ProblemRow difficulty="Easy" tint="green" />;
}

function DenseActionRowMedium() {
  return <ProblemRow difficulty="Medium" tint="gold" />;
}

function DenseActionRowHard() {
  return <ProblemRow difficulty="Hard" tint="red" />;
}

export const DenseActionRowItem = stateItem({ id: 'dense-action-row', group: 'navigation', title: 'DenseActionRow' }, [
  { id: 'compact', Component: DenseActionRowCompact, width: 'fill' },
  { id: 'comfortable', Component: DenseActionRowComfortable, width: 'fill' },
  { id: 'problem', Component: DenseActionRowProblem, width: 'fill' },
  { id: 'problem-medium', Component: DenseActionRowMedium, width: 'fill' },
  { id: 'problem-hard', Component: DenseActionRowHard, width: 'fill' },
]);

function Dock({ items }: { items: readonly { id: string; icon: 'book-open' | 'message-square' | 'calendar-days' | 'user' | 'search' | 'pencil'; disabled?: boolean }[] }) {
  const skin = useSkin();
  return (
    <View style={{ height: 88 }}>
      <skin.TabDock bottom={12} value="Library" onSelect={noop} items={items.map((item) => ({ ...item, label: item.id }))} />
    </View>
  );
}

function TabDockFiveTabs() {
  return (
    <Dock
      items={[
        { id: 'Library', icon: 'book-open' },
        { id: 'Discuss', icon: 'message-square' },
        { id: 'Calendar', icon: 'calendar-days', disabled: true },
        { id: 'You', icon: 'user' },
        { id: 'Search', icon: 'search' },
      ]}
    />
  );
}

function TabDockThreeTabs() {
  return <Dock items={[{ id: 'Library', icon: 'book-open' }, { id: 'All Topics', icon: 'search' }, { id: 'Handwriting', icon: 'pencil' }]} />;
}

export const TabDockItem = stateItem({ id: 'tab-dock', group: 'navigation', title: 'TabDock' }, [
  { id: 'five-tabs', Component: TabDockFiveTabs, width: 'fill' },
  { id: 'three-tabs', Component: TabDockThreeTabs, width: 'fill' },
]);

function Hero({ compact = false, progress = false }: { compact?: boolean; progress?: boolean }) {
  const skin = useSkin();
  const colors = useSkinTheme().compact;
  return (
    <skin.CollectionHero
      testID="ShowcaseCollectionHero"
      compact={compact}
      title={progress ? 'Letters' : 'Algorithms'}
      artwork={<skin.Icon name={progress ? 'book-open' : 'network'} color={colors.gold} size={43} />}
      meta={progress ? ['3/12 tasks completed · 1,240 exercises'] : ['LeetCode', '150 problems']}
      progress={progress ? { done: 3, total: 12 } : undefined}
      action={{ label: 'Practice', onPress: noop }}
    />
  );
}

function CollectionHeroDefault() {
  return <Hero />;
}

function CollectionHeroWithProgress() {
  return <Hero progress />;
}

function CollectionHeroCompact() {
  return <Hero compact />;
}

export const CollectionHeroItem = stateItem({ id: 'collection-hero', group: 'navigation', title: 'CollectionHero' }, [
  { id: 'default', Component: CollectionHeroDefault, width: 'fill' },
  { id: 'with-progress', Component: CollectionHeroWithProgress, width: 'fill' },
  { id: 'compact', Component: CollectionHeroCompact, width: 'fill' },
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

/** A card of content; `DsSlot` marks where a design file takes the content of its own. */
function FloatingSurfaceCard() {
  const skin = useSkin();
  const { compact } = useSkinTheme();
  return (
    <skin.FloatingSurface glass={false} style={{ borderRadius: 9, paddingHorizontal: 14, paddingVertical: 13 }}>
      <View testID="DsSlot">
        <skin.PlacedText style={{ color: compact.muted, fontSize: 13 }}>Content</skin.PlacedText>
      </View>
    </skin.FloatingSurface>
  );
}

export const FloatingSurfaceItem = stateItem({ id: 'floating-surface', group: 'navigation', title: 'FloatingSurface' }, [
  { id: 'regular', Component: FloatingSurfaceRegular },
  { id: 'subtle', Component: FloatingSurfaceSubtle },
  { id: 'overlay', Component: FloatingSurfaceOverlay },
  { id: 'card', Component: FloatingSurfaceCard, width: 'fill' },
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
