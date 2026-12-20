import { memo, useCallback, useMemo, useRef, useState, type ComponentRef, type ComponentType, type ReactNode, type RefObject } from 'react';
import { FlatList, PanResponder, ScrollView, StyleSheet, View } from 'react-native';

import { useSkin } from '../SkinContext';
import { useSkinTheme } from '../SkinThemeContext';
import { DESIGN_LABELS, type SkinId } from '../skinSelection';
import { SHOWCASE_GROUPS, type ShowcaseGroupId, type ShowcaseItem } from './catalog';
import { SHOWCASE_ITEMS } from './items';
import { ScreenFrame } from './ScreenFrame';
import { ShowcaseEnvProvider, type ShowcaseEnv } from './showcaseEnv';

export interface SkinShowcaseProps {
  /** The item the page scrolls to when it opens. */
  initialItemId: string;
  skinName: SkinId;
  /** Mounts the preview skin's providers around its children; it never wraps the list itself, so the list keeps its scroll when the skin changes. */
  SkinWrap: ComponentType<{ name: SkinId; children: ReactNode }>;
  availableSkins: readonly SkinId[];
  onSelectSkin: (skin: SkinId) => void;
  onBack: () => void;
  onOpenDrawer?: () => void;
  renderApprovalSymbol?: ShowcaseEnv['renderApprovalSymbol'];
  renderExternalLink?: ShowcaseEnv['renderExternalLink'];
}

const PAD = 16;
const GAP = 32;
const SCRUB_WIDTH = 32;

/**
 * Shared Design System showcase over `@lib/skin`: every item on one scroll under its group, with a strip of
 * group chips to jump by and an edge scrubber to drag through the items. Works identically under every skin
 * and swaps skins inline when multiple skins are compiled into the build.
 */
export function SkinShowcase({
  initialItemId,
  skinName,
  SkinWrap,
  availableSkins,
  onSelectSkin,
  onBack,
  onOpenDrawer,
  renderApprovalSymbol,
  renderExternalLink,
}: SkinShowcaseProps) {
  const list = useRef<FlatList<ShowcaseItem>>(null);
  const initialIndex = Math.max(0, SHOWCASE_ITEMS.findIndex((item) => item.id === initialItemId));
  // Only items near the viewport mount; a link to a deep item mounts down to it so it can be measured and reached.
  const pendingIndex = useRef<number | null>(initialIndex > 0 ? initialIndex : null);
  const [activeId, setActiveId] = useState(SHOWCASE_ITEMS[0].id);
  const [scrubId, setScrubId] = useState<string | null>(null);
  const [trackHeight, setTrackHeight] = useState(0);
  const track = useRef<ComponentRef<typeof View>>(null);
  const trackTop = useRef(0);

  const activeIndex = SHOWCASE_ITEMS.findIndex((item) => item.id === activeId);
  const activeGroup = SHOWCASE_ITEMS[activeIndex]?.group;

  const chipStrip = useRef<ComponentRef<typeof ScrollView>>(null);
  const chipBox = useRef(new Map<string, { x: number; width: number }>());
  const stripWidth = useRef(0);
  const centeredGroup = useRef<ShowcaseGroupId | undefined>(activeGroup);
  const centerChip = (group: ShowcaseGroupId) => {
    if (group === centeredGroup.current) return;
    centeredGroup.current = group;
    const box = chipBox.current.get(group);
    if (!box) return;
    chipStrip.current?.scrollTo({ x: Math.max(0, box.x + box.width / 2 - stripWidth.current / 2), animated: true });
  };

  const jumpToIndex = useCallback((index: number, animated: boolean) => {
    list.current?.scrollToIndex({ index, animated, viewOffset: 0 });
  }, []);
  const jumpTo = useCallback(
    (id: string, animated: boolean) => jumpToIndex(SHOWCASE_ITEMS.findIndex((item) => item.id === id), animated),
    [jumpToIndex]
  );

  // An unmeasured row cannot be scrolled to: go near it by the average height, then finish once it is on screen.
  const scrollFailed = useRef(false);
  const onScrollToIndexFailed = useCallback(
    (info: { index: number; averageItemLength: number }) => {
      scrollFailed.current = true;
      pendingIndex.current = info.index;
      list.current?.scrollToOffset({ offset: info.averageItemLength * info.index, animated: false });
    },
    []
  );
  // scrollToIndex reports a miss synchronously; no miss means the row was reached and the wait is over.
  const finishPending = useCallback(() => {
    const pending = pendingIndex.current;
    if (pending === null) return;
    scrollFailed.current = false;
    list.current?.scrollToIndex({ index: pending, animated: false });
    if (!scrollFailed.current) pendingIndex.current = null;
  }, []);

  const onViewableItemsChanged = useRef(({ viewableItems }: { viewableItems: { index?: number | null; item?: ShowcaseItem | null; isViewable: boolean }[] }) => {
    const first = viewableItems.find((token) => token.isViewable && token.item);
    if (first?.item) {
      setActiveId(first.item.id);
      centerChip(first.item.group);
    }
    finishPending();
  }).current;

  const scrub = useMemo(() => {
    const scrubTo = (pageY: number, height: number) => {
      const ratio = Math.min(Math.max((pageY - trackTop.current) / Math.max(height, 1), 0), 0.999);
      const item = SHOWCASE_ITEMS[Math.floor(ratio * SHOWCASE_ITEMS.length)];
      setScrubId(item.id);
      jumpTo(item.id, false);
    };
    return {
      scrubTo,
      responder: PanResponder.create({
        onStartShouldSetPanResponder: () => true,
        onMoveShouldSetPanResponder: () => true,
        onPanResponderTerminationRequest: () => false,
        onPanResponderGrant: (event) => {
          const { pageY } = event.nativeEvent;
          track.current?.measureInWindow((_x, y, _w, h) => {
            trackTop.current = y;
            scrubTo(pageY, h);
          });
        },
        onPanResponderMove: (_event, gesture) => {
          track.current?.measureInWindow((_x, y, _w, h) => {
            trackTop.current = y;
            scrubTo(gesture.moveY, h);
          });
        },
        onPanResponderRelease: () => setScrubId(null),
        onPanResponderTerminate: () => setScrubId(null),
      }),
    };
  }, [jumpTo]);

  const thumbRatio = (activeIndex + 0.5) / SHOWCASE_ITEMS.length;
  const scrubItem = SHOWCASE_ITEMS.find((item) => item.id === scrubId);

  const Wrap = SkinWrap;
  const onChipPress = useCallback(
    (group: string) => {
      const first = SHOWCASE_ITEMS.find((item) => item.group === group);
      if (first) jumpTo(first.id, true);
    },
    [jumpTo]
  );

  // The list stays mounted when the preview skin changes, so the scroll position survives; only the chrome and the rows re-skin.
  return (
    <ShowcaseEnvProvider
      value={{
        skinLabel: DESIGN_LABELS[skinName],
        renderApprovalSymbol,
        renderExternalLink,
        onOpenDrawer,
      }}
    >
      <View style={styles.screen} testID="ShowcaseScreen">
        <View pointerEvents="none" style={StyleSheet.absoluteFill}>
          <Wrap name={skinName}>
            <Backdrop />
          </Wrap>
        </View>
        <Wrap name={skinName}>
          <Chrome
            onBack={onOpenDrawer ?? onBack}
            drawer={Boolean(onOpenDrawer)}
            activeGroup={activeGroup}
            onChipPress={onChipPress}
            chipStrip={chipStrip}
            chipBox={chipBox}
            stripWidth={stripWidth}
          />
        </Wrap>
        <View style={styles.body}>
          <FlatList
            ref={list}
            testID="ShowcaseScroll"
            showsVerticalScrollIndicator={false}
            data={SHOWCASE_ITEMS}
            keyExtractor={(item) => item.id}
            renderItem={({ item, index }) => (
              <Wrap name={skinName}>
                <ShowcaseRow item={item} firstInGroup={SHOWCASE_ITEMS[index - 1]?.group !== item.group} />
              </Wrap>
            )}
            extraData={skinName}
            ListHeaderComponent={
              availableSkins.length > 1 ? (
                <Wrap name={skinName}>
                  <View style={styles.skinSwitch}>
                    <SkinSwitch skinName={skinName} availableSkins={availableSkins} onSelectSkin={onSelectSkin} />
                  </View>
                </Wrap>
              ) : undefined
            }
            ItemSeparatorComponent={Gap}
            contentContainerStyle={styles.content}
            initialNumToRender={Math.max(4, initialIndex + 4)}
            windowSize={5}
            maxToRenderPerBatch={2}
            updateCellsBatchingPeriod={50}
            removeClippedSubviews
            onViewableItemsChanged={onViewableItemsChanged}
            viewabilityConfig={VIEWABILITY}
            onScrollToIndexFailed={onScrollToIndexFailed}
            onContentSizeChange={finishPending}
          />
          <View
            ref={track}
            testID="ShowcaseScrubber"
            accessibilityLabel="Scrub through components"
            style={styles.scrubber}
            onLayout={(event) => setTrackHeight(event.nativeEvent.layout.height)}
            {...scrub.responder.panHandlers}
          >
            <Wrap name={skinName}>
              <ScrubberRail thumbTop={thumbRatio * trackHeight - 14} />
            </Wrap>
          </View>
          {scrubItem ? (
            <Wrap name={skinName}>
              <ScrubBubble title={scrubItem.title} top={Math.max(0, thumbRatioOf(scrubItem.id) * trackHeight - 20)} />
            </Wrap>
          ) : null}
        </View>
      </View>
    </ShowcaseEnvProvider>
  );
}

function Backdrop() {
  const skin = useSkin();
  return <skin.Stack grow surface="base" />;
}

function SkinSwitch({
  skinName,
  availableSkins,
  onSelectSkin,
}: {
  skinName: SkinId;
  availableSkins: readonly SkinId[];
  onSelectSkin: (skin: SkinId) => void;
}) {
  const skin = useSkin();
  return (
    <skin.SegmentedControl
      options={availableSkins.map((id) => ({ value: id, label: DESIGN_LABELS[id] }))}
      value={skinName}
      onChange={(value) => onSelectSkin(value as SkinId)}
      testID="ShowcaseSkinSwitch"
    />
  );
}

function Chrome({
  onBack,
  drawer,
  activeGroup,
  onChipPress,
  chipStrip,
  chipBox,
  stripWidth,
}: {
  onBack: () => void;
  drawer: boolean;
  activeGroup: string | undefined;
  onChipPress: (group: string) => void;
  chipStrip: RefObject<ComponentRef<typeof ScrollView> | null>;
  chipBox: RefObject<Map<string, { x: number; width: number }>>;
  stripWidth: RefObject<number>;
}) {
  const skin = useSkin();
  return (
    <View>
      <skin.ScreenHeader
        title="Design system"
        testID="ShowcaseNavigation"
        leading={drawer ? 'drawer' : undefined}
        onBack={onBack}
      />
      <ScrollView
        ref={chipStrip}
        onLayout={(event) => {
          stripWidth.current = event.nativeEvent.layout.width;
        }}
        horizontal
        showsHorizontalScrollIndicator={false}
        style={styles.chipStrip}
        contentContainerStyle={styles.chips}
        testID="ShowcaseGroupJump"
      >
        {SHOWCASE_GROUPS.map((group) => (
          <View key={group.id} onLayout={(event) => chipBox.current.set(group.id, event.nativeEvent.layout)}>
            <skin.Chip
              label={group.title}
              size="sm"
              selected={group.id === activeGroup}
              testID={`ShowcaseGroupChip-${group.id}`}
              onPress={() => onChipPress(group.id)}
            />
          </View>
        ))}
      </ScrollView>
    </View>
  );
}

function ScrubberRail({ thumbTop }: { thumbTop: number }) {
  const { colors } = useSkinTheme();
  return (
    <>
      <View style={[styles.rail, { backgroundColor: colors.fillStrong }]} />
      <View pointerEvents="none" style={[styles.thumb, { backgroundColor: colors.textPrimary, top: thumbTop }]} />
    </>
  );
}

function ScrubBubble({ title, top }: { title: string; top: number }) {
  const skin = useSkin();
  const { colors } = useSkinTheme();
  return (
    <View pointerEvents="none" testID="ShowcaseScrubBubble" style={[styles.bubble, { backgroundColor: colors.bgRaised, top }]}>
      <skin.Text>{title}</skin.Text>
    </View>
  );
}

const VIEWABILITY = { itemVisiblePercentThreshold: 10 };

function Gap() {
  return <View style={styles.gap} />;
}

const ShowcaseRow = memo(function ShowcaseRow({ item, firstInGroup }: { item: ShowcaseItem; firstInGroup: boolean }) {
  const skin = useSkin();
  const { colors } = useSkinTheme();
  const group = SHOWCASE_GROUPS.find((entry) => entry.id === item.group);
  const Item = item.Component;
  return (
    <View testID={`ShowcaseItem-${item.id}`}>
      <skin.Stack gap="md">
        <skin.Stack gap="xs">
          {firstInGroup ? (
            <skin.Text variant="muted" testID={`ShowcaseGroup-${item.group}`}>
              {group?.title}
            </skin.Text>
          ) : null}
          <skin.PlacedText
            accessibilityRole="header"
            testID={`ShowcaseItemTitle-${item.id}`}
            style={[styles.heading, { color: colors.textPrimary }]}
          >
            {item.title}
          </skin.PlacedText>
        </skin.Stack>
        {item.frame === 'screen' ? (
          <ScreenFrame>
            <Item />
          </ScreenFrame>
        ) : (
          <Item />
        )}
      </skin.Stack>
    </View>
  );
});

function thumbRatioOf(id: string): number {
  return (SHOWCASE_ITEMS.findIndex((item) => item.id === id) + 0.5) / SHOWCASE_ITEMS.length;
}

const styles = StyleSheet.create({
  heading: { fontSize: 28, lineHeight: 34, fontWeight: '700' },
  screen: { flex: 1 },
  chipStrip: { flexGrow: 0 },
  chips: { paddingHorizontal: PAD, paddingVertical: 8, gap: 8 },
  body: { flex: 1 },
  content: { padding: PAD, paddingRight: PAD + SCRUB_WIDTH },
  gap: { height: GAP },
  skinSwitch: { marginBottom: GAP },
  scrubber: { position: 'absolute', top: 0, right: 0, bottom: 0, width: SCRUB_WIDTH, alignItems: 'center' },
  rail: { position: 'absolute', top: 8, bottom: 8, width: 3, borderRadius: 2, opacity: 0.5 },
  thumb: { position: 'absolute', width: 6, height: 28, borderRadius: 3 },
  bubble: { position: 'absolute', right: SCRUB_WIDTH + 8, paddingHorizontal: 14, paddingVertical: 8, borderRadius: 14 },
});
