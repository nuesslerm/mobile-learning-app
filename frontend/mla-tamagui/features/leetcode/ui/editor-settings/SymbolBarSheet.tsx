import { Logger } from '@lib/logging';
import { useSkinTheme, type ButtonLook } from '@lib/skin';
import { Stack } from '@lib/skin/layout';
import { Button, PageSheet, PlacedInput, PlacedText, Sheet, SheetHeader, SheetScroll, Switch, Text } from '@lib/skin/ui';
import { useCallback, type ReactNode } from 'react';
import { Platform, ScrollView, StyleSheet, View, useColorScheme } from 'react-native';

import {
  groupLabel,
  isDefaultGroups,
  moveBetween,
  type SymbolGroup,
} from '../../domain/editor-settings/symbolGroups';
import {
  RAIL_STYLES,
  useSymbolBarStore,
} from '../../state/editor/symbolBarStore';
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

/**
 * The recording's Symbol Bar sheet: the switch, the eight groups (each edited in place and reordered by its handle) and Reset and Done. It reads and writes only the symbol bar store; the caller owns whether it is open.
 * The Classic | Symbols control switches back to the classic character-key rail; Symbols is the default.
 */
export function SymbolBarSheet({ open, onOpenChange, onDismiss, showRailStyle = true, testID = 'SymbolBarSheet' }: Props) {
  const { colors } = useSkinTheme();
  const scheme = useColorScheme();
  const page = nativePage ? pageColors[scheme === 'dark' ? 'dark' : 'light'] : undefined;
  const ink = page?.label ?? colors.textPrimary;
  const shown = useSymbolBarStore((s) => s.shown);
  const groups = useSymbolBarStore((s) => s.groups);
  const railStyle = useSymbolBarStore((s) => s.railStyle);
  const setShown = useSymbolBarStore((s) => s.setShown);
  const setRailStyle = useSymbolBarStore((s) => s.setRailStyle);
  const move = useSymbolBarStore((s) => s.move);
  const reset = useSymbolBarStore((s) => s.reset);

  const onReorder = useCallback(
    (next: SymbolGroup[]) => {
      const moved = moveBetween(groups, next);
      if (moved) move(moved.from, moved.to);
    },
    [groups, move]
  );
  const keyOf = useCallback((group: SymbolGroup) => group.id, []);
  const indexOf = (group: SymbolGroup) => groups.findIndex((candidate) => candidate.id === group.id);

  const headerPill: ButtonLook | undefined = page && {
    height: 44,
    minWidth: 76,
    fontSize: 17,
    fontWeight: '500',
    color: page.label,
    style: { backgroundColor: page.pill, borderColor: page.pillBorder, borderWidth: StyleSheet.hairlineWidth },
  };
  const group = { borderRadius: page ? 28 : 10, backgroundColor: page?.group ?? colors.bgRaised };
  const caption = page ? [styles.caption, { color: page.caption, paddingHorizontal: 21 }] : { fontSize: 13, color: colors.textSecondary, paddingHorizontal: 7 };
  const body = (
    <View style={{ gap: page ? 26 : 18, paddingBottom: 32 }}>
      <View style={{ gap: page ? 8 : 7 }}>
        <View style={[group, { flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', paddingHorizontal: page ? 21 : 18, paddingVertical: page ? 0 : 13, height: page ? 56 : undefined }]}>
          <PlacedText style={{ color: ink, fontSize: page ? 18 : 16 }}>Show Symbol Bar</PlacedText>
          <View style={page && styles.switchFrame}>
            <Switch testID="SymbolBarSwitch" accessibilityLabel="Show Symbol Bar" value={shown} onValueChange={setShown} onColor={page ? '#24cc46' : undefined} />
          </View>
        </View>
        <PlacedText testID="SymbolBarSwitchCaption" style={caption}>
          Shown above the keyboard while editing code.
        </PlacedText>
      </View>

      <View style={{ gap: page ? 8 : 7 }}>
        <View testID="SymbolBarGroups" style={[group, { overflow: page ? 'visible' : 'hidden' }]}>
          <ReorderableList
            data={groups.slice()}
            keyExtractor={keyOf}
            rowHeight={ROW_HEIGHT}
            activation="immediate"
            handleIcon="menu"
            handleIconColor={page?.handle}
            handleSystemSymbol={page ? 'line.3.horizontal' : undefined}
            liftedRowStyle={page && LIFTED_ROW[scheme === 'dark' ? 'dark' : 'light']}
            onReorder={onReorder}
            renderItem={(item, handle) => <GroupRow group={item} index={indexOf(item)} last={item.id === groups.at(-1)?.id} page={page} handle={handle} />}
          />
        </View>
        <PlacedText testID="SymbolBarGroupsCaption" style={caption}>
          Each group holds up to 4 characters. Leave a group empty to hide it. Drag the handle to reorder.
        </PlacedText>
      </View>

      {showRailStyle ? (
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
      ) : null}
    </View>
  );
  const content = (
    <>
      <SheetHeader
        testID={`${testID}Header`}
        style={page && styles.header}
        leading={
          <Button
            label="Reset"
            testID="SymbolBarReset"
            emphasis={nativePage ? 'secondary' : 'outline'}
            shape="pill"
            look={headerPill}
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
            look={headerPill}
            onPress={() => {
              Logger.info('leetcode.symbol_bar.done_press', {});
              onOpenChange(false);
            }}
          />
        }
      >
        <PlacedText testID="SymbolBarTitle" style={{ textAlign: 'center', fontWeight: '600', fontSize: page ? 17 : 20, color: ink }}>
          Symbol Bar
        </PlacedText>
      </SheetHeader>

      {nativePage ? (
        <ScrollView testID="SymbolBarScroll" keyboardShouldPersistTaps="handled" contentContainerStyle={page && styles.body}>
          {body}
        </ScrollView>
      ) : (
        <SheetScroll testID="SymbolBarScroll" tapsReachControls>
          {body}
        </SheetScroll>
      )}
    </>
  );

  return nativePage ? (
    <PageSheet open={open} onOpenChange={onOpenChange} onDismiss={onDismiss} testID={testID} contentStyle={page && { ...styles.page, backgroundColor: page.page }}>
      {content}
    </PageSheet>
  ) : (
    <Sheet open={open} onOpenChange={onOpenChange} snapPoints={[92]} dragsFromContent={false} testID={testID}>
      {content}
    </Sheet>
  );
}

const styles = StyleSheet.create({
  page: { paddingHorizontal: 20, paddingTop: 7 },
  header: { borderBottomWidth: 0, paddingBottom: 0 },
  body: { paddingTop: 48 },
  caption: { fontSize: 13.5, lineHeight: 19 },
  switchFrame: { height: 28, justifyContent: 'center' },
  divider: { position: 'absolute', bottom: 0, left: 20, right: 20, height: 1 },
});
