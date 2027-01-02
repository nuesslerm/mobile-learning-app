import { Logger } from '@lib/logging';
import { useSkinTheme, type ButtonLook } from '@lib/skin';
import { Stack, Text } from '@lib/skin/layout';
import { Button, PageSheet, PlacedInput, PlacedText, Sheet, SheetHeader, SheetScroll, Switch } from '@lib/skin/ui';
import { useCallback, type ReactNode } from 'react';
import { Platform, ScrollView, StyleSheet, View, useColorScheme } from 'react-native';

import {
  groupLabel,
  isDefaultGroups,
  moveBetween,
  type SymbolGroup,
} from '../../domain/editor-settings/symbolGroups';
import { useSymbolBarStore } from '../../state/editor/symbolBarStore';
import { RAIL_STYLES } from '../../domain/editor-settings/defaults';
import { ReorderableList } from '../ReorderableList';

import { RAIL_STYLE_LABELS } from './railStyleMenu';

const nativePage = Platform.OS === 'ios';
const ROW_HEIGHT = nativePage ? 55.75 : 56;
const CHARS_STYLE = { fontFamily: nativePage ? 'Menlo' : 'Menlo, Courier, monospace', textAlign: 'right' } as const;
const LIFTED_ROW = {
  dark: { backgroundColor: '#19181b', left: -11, right: -1 },
  light: { backgroundColor: '#fff', left: -11, right: -1 },
} as const;

const pageColors = {
  dark: { page: '#0d0d0f', group: '#1b1a1d', divider: '#272629', pill: '#29282b', pillBorder: '#444247', label: '#fff', caption: '#8d8d93', handle: '#555459' },
  light: { page: '#f2f2f7', group: '#ffffff', divider: '#dedee3', pill: '#e5e5ea', pillBorder: '#d1d1d6', label: '#17171a', caption: '#696970', handle: '#8e8e93' },
} as const;
type PageColors = (typeof pageColors)[keyof typeof pageColors];

const SIZES = nativePage
  ? { font: 18, title: 17, inset: 21, bodyGap: 26, sectionGap: 8, radius: 28, switchRow: { height: 56, paddingVertical: 0 } }
  : { font: 16, title: 20, inset: 18, bodyGap: 18, sectionGap: 7, radius: 10, switchRow: { paddingVertical: 13 } };

/** The colours of the sheet: iOS shows a page of its own, everything else the skin's sheet. */
function useSheetColors() {
  const { colors } = useSkinTheme();
  const scheme = useColorScheme() === 'dark' ? 'dark' : 'light';
  if (!nativePage)
    return {
      page: undefined,
      lifted: undefined,
      ink: colors.textPrimary,
      group: { borderRadius: SIZES.radius, backgroundColor: colors.bgRaised },
      caption: { fontSize: 13, color: colors.textSecondary, paddingHorizontal: 7 },
    };
  const page = pageColors[scheme];
  return {
    page,
    lifted: LIFTED_ROW[scheme],
    ink: page.label,
    group: { borderRadius: SIZES.radius, backgroundColor: page.group },
    caption: { ...styles.caption, color: page.caption, paddingHorizontal: SIZES.inset },
  };
}

type Props = {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onDismiss?: () => void;
  showRailStyle?: boolean;
  testID?: string;
};

function GroupRow({
  group,
  index,
  last,
  page,
  handle,
}: {
  group: SymbolGroup;
  index: number;
  last: boolean;
  page?: PageColors;
  handle: ReactNode;
}) {
  const { colors } = useSkinTheme();
  const setGroup = useSymbolBarStore((s) => s.setGroup);
  const ink = page?.label ?? colors.textPrimary;
  return (
    <View testID={`SymbolBarRow-${group.id}`} style={{ flexDirection: 'row', height: ROW_HEIGHT, alignItems: 'center', gap: page ? 0 : 13, paddingLeft: page ? 21 : 18, paddingRight: page ? 12 : 0 }}>
      <PlacedText testID={`SymbolBarRowLabel-${group.id}`} style={{ flex: 1, color: ink, fontSize: page ? 18 : 16 }}>
        {groupLabel(index)}
      </PlacedText>
      <PlacedInput
        testID={`SymbolBarChars-${group.id}`}
        accessibilityLabel={`${groupLabel(index)} characters`}
        value={group.chars}
        autoCapitalize="none"
        autoCorrect={false}
        style={[CHARS_STYLE, { width: page ? 84 : 104, height: 44, color: ink, fontSize: page ? 18 : 16, paddingHorizontal: page ? 0 : 13 }]}
        onChangeText={(text) => setGroup(group.id, text)}
      />
      {handle}
      {page && !last ? <View pointerEvents="none" style={[styles.divider, { backgroundColor: page.divider }]} /> : null}
    </View>
  );
}

function ShowSwitch() {
  const { page, ink, group, caption } = useSheetColors();
  const shown = useSymbolBarStore((s) => s.shown);
  const setShown = useSymbolBarStore((s) => s.setShown);
  return (
    <View style={{ gap: SIZES.sectionGap }}>
      <View style={[group, styles.switchRow, SIZES.switchRow, { paddingHorizontal: SIZES.inset }]}>
        <PlacedText style={{ color: ink, fontSize: SIZES.font }}>Show Symbol Bar</PlacedText>
        <View style={page && styles.switchFrame}>
          <Switch testID="SymbolBarSwitch" accessibilityLabel="Show Symbol Bar" value={shown} onValueChange={setShown} onColor={page ? '#24cc46' : undefined} />
        </View>
      </View>
      <PlacedText testID="SymbolBarSwitchCaption" style={caption}>
        Shown above the keyboard while editing code.
      </PlacedText>
    </View>
  );
}

function Groups() {
  const { page, lifted, group, caption } = useSheetColors();
  const groups = useSymbolBarStore((s) => s.groups);
  const move = useSymbolBarStore((s) => s.move);
  const onReorder = useCallback(
    (next: SymbolGroup[]) => {
      const moved = moveBetween(groups, next);
      if (moved) move(moved.from, moved.to);
    },
    [groups, move]
  );
  const keyOf = useCallback((entry: SymbolGroup) => entry.id, []);
  const indexOf = (entry: SymbolGroup) => groups.findIndex((candidate) => candidate.id === entry.id);
  return (
    <View style={{ gap: SIZES.sectionGap }}>
      <View testID="SymbolBarGroups" style={[group, { overflow: page ? 'visible' : 'hidden' }]}>
        <ReorderableList
          data={groups.slice()}
          keyExtractor={keyOf}
          rowHeight={ROW_HEIGHT}
          activation="immediate"
          handleIcon="menu"
          handleIconColor={page?.handle}
          handleSystemSymbol={page ? 'line.3.horizontal' : undefined}
          liftedRowStyle={lifted}
          onReorder={onReorder}
          renderItem={(item, handle) => <GroupRow group={item} index={indexOf(item)} last={item.id === groups.at(-1)?.id} page={page} handle={handle} />}
        />
      </View>
      <PlacedText testID="SymbolBarGroupsCaption" style={caption}>
        Each group holds up to 4 characters. Leave a group empty to hide it. Drag the handle to reorder.
      </PlacedText>
    </View>
  );
}

function RailStyleChoice() {
  const railStyle = useSymbolBarStore((s) => s.railStyle);
  const setRailStyle = useSymbolBarStore((s) => s.setRailStyle);
  return (
    <Stack gap="sm" testID="SymbolBarRailStyleRow">
      <View role="radiogroup" aria-label="Which keys sit above the keyboard" testID="SymbolBarRailStyle" style={{ flexDirection: 'row', gap: 7 }}>
        {RAIL_STYLES.map((style) => (
          <Stack key={style} fill>
            <Button
              label={RAIL_STYLE_LABELS[style]}
              selected={railStyle === style}
              testID={`SymbolBarRailStyle-${style}`}
              onPress={() => {
                Logger.info('leetcode.symbol_bar.rail_style_tap', { railStyle: style });
                if (railStyle !== style) setRailStyle(style);
              }}
            />
          </Stack>
        ))}
      </View>
      <Text variant="muted" marginX="sm">
        Symbols shows Tab and these groups; Classic shows the character keys and its own toolbar settings.
      </Text>
    </Stack>
  );
}

function Header({ testID, onDone }: { testID: string; onDone: () => void }) {
  const { page, ink } = useSheetColors();
  const groups = useSymbolBarStore((s) => s.groups);
  const reset = useSymbolBarStore((s) => s.reset);
  const pill: ButtonLook | undefined = page && {
    height: 44,
    minWidth: 76,
    fontSize: 17,
    fontWeight: '500',
    color: page.label,
    style: { backgroundColor: page.pill, borderColor: page.pillBorder, borderWidth: StyleSheet.hairlineWidth },
  };
  return (
    <SheetHeader
      testID={testID}
      style={page && styles.header}
      leading={
        <Button
          label="Reset"
          testID="SymbolBarReset"
          emphasis={nativePage ? 'secondary' : 'outline'}
          shape="pill"
          look={pill}
          disabled={!nativePage && isDefaultGroups(groups)}
          onPress={() => {
            Logger.info('leetcode.symbol_bar.reset_press', {});
            reset();
          }}
        />
      }
      trailing={
        <Button
          label="Done"
          testID="SymbolBarDone"
          emphasis={nativePage ? 'secondary' : 'primary'}
          shape="pill"
          look={pill}
          onPress={() => {
            Logger.info('leetcode.symbol_bar.done_press', {});
            onDone();
          }}
        />
      }
    >
      <PlacedText testID="SymbolBarTitle" style={{ textAlign: 'center', fontWeight: '600', fontSize: SIZES.title, color: ink }}>
        Symbol Bar
      </PlacedText>
    </SheetHeader>
  );
}

/**
 * The recording's Symbol Bar sheet: the switch, the eight groups (each edited in place and reordered by its handle) and Reset and Done. It reads and writes only the symbol bar store; the caller owns whether it is open.
 * The Classic | Symbols control switches back to the classic character-key rail; Symbols is the default.
 */
export function SymbolBarSheet({ open, onOpenChange, onDismiss, showRailStyle = true, testID = 'SymbolBarSheet' }: Props) {
  const { page } = useSheetColors();
  const header = <Header testID={`${testID}Header`} onDone={() => onOpenChange(false)} />;
  const body = (
    <View style={{ gap: SIZES.bodyGap, paddingBottom: 32 }}>
      <ShowSwitch />
      <Groups />
      {showRailStyle ? <RailStyleChoice /> : null}
    </View>
  );
  if (page)
    return (
      <PageSheet open={open} onOpenChange={onOpenChange} onDismiss={onDismiss} testID={testID} contentStyle={{ ...styles.page, backgroundColor: page.page }}>
        {header}
        <ScrollView testID="SymbolBarScroll" keyboardShouldPersistTaps="handled" contentContainerStyle={styles.body}>
          {body}
        </ScrollView>
      </PageSheet>
    );
  return (
    <Sheet open={open} onOpenChange={onOpenChange} snapPoints={[92]} dragsFromContent={false} testID={testID}>
      {header}
      <SheetScroll testID="SymbolBarScroll" tapsReachControls>
        {body}
      </SheetScroll>
    </Sheet>
  );
}

const styles = StyleSheet.create({
  page: { paddingHorizontal: 20, paddingTop: 7 },
  header: { borderBottomWidth: 0, paddingBottom: 0 },
  body: { paddingTop: 48 },
  caption: { fontSize: 13.5, lineHeight: 19 },
  switchRow: { flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between' },
  switchFrame: { height: 28, justifyContent: 'center' },
  divider: { position: 'absolute', bottom: 0, left: 20, right: 20, height: 1 },
});
