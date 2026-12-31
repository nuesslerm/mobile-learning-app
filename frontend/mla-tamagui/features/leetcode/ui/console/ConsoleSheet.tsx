import { Text } from '@lib/skin/layout';
import { Button, SegmentedControl, Sheet, SheetScroll } from '@lib/skin/ui';
import React from 'react';
import { Keyboard, Platform, Pressable, StyleSheet, View, useWindowDimensions, type TextInput } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { FullWindowOverlay } from 'react-native-screens';

import { captionsOf } from '../../domain/console/caseFields';
import { ANDROID_CONSOLE_SNAP_PERCENT, CONSOLE_SNAP_PERCENT, FLOATING_CONSOLE_SNAP_PERCENT } from '../../domain/console/layout';
import type { Blind75Problem } from '../../domain/models';
import type { ConsoleState, ConsoleTab } from '../../state/console/useConsole';
import { CaseChips } from './CaseChips';
import { CaseFields } from './CaseFields';

const SNAP_POINTS = [Platform.OS === 'android' ? ANDROID_CONSOLE_SNAP_PERCENT : CONSOLE_SNAP_PERCENT];
const FLOATING_SNAP_POINTS = [FLOATING_CONSOLE_SNAP_PERCENT];
const FLOATING_CONTENT = { gap: 4, paddingHorizontal: 16, paddingTop: 0, paddingBottom: 38 };
const FLOATING_EDIT_CONTENT = { ...FLOATING_CONTENT, gap: 0 };
const CONSOLE_HANDLE = { width: 60, height: 4, backgroundColor: 'rgba(175,175,185,0.47)', transform: [{ translateY: -4 }] } as const;
const CASE_CARD = '#1d1c1f';
const CONSOLE_TAB_TRACK = { backgroundColor: '#222227', transform: [{ translateY: -4 }] };
const CONSOLE_TAB_THUMB = { backgroundColor: '#595860', borderRadius: 16 };
const TABS = [
  { value: 'testcase', label: 'Testcase' },
  { value: 'result', label: 'Run Result' },
];

type Props = {
  problem: Blind75Problem;
  console: ConsoleState;
  colorScheme: 'light' | 'dark';
  fieldError: { name: string; message: string } | null;
  result: React.ReactNode;
  footer: React.ReactNode;
  onSheetClosed: () => void;
  onSheetHidden?: () => void;
  editorHeightBelowNativeHeader?: number;
  nativeHeaderBottom?: number;
};

const floating = Platform.OS === 'ios';
const FLOATING_APPEARANCE = { backdrop: 'dim', backdropOpacity: 0, cornerRadius: 38, bottomCornerRadius: 46, handleStyle: CONSOLE_HANDLE, floating: { horizontalInset: 8, bottomInset: 8 } } as const;

function consoleAppearance(colorScheme: 'light' | 'dark', editing: boolean): React.ComponentProps<typeof Sheet>['appearance'] {
  if (!floating) return { backdrop: 'none', backdropOpacity: 0 };
  const darkGlass = colorScheme === 'dark';
  return {
    ...FLOATING_APPEARANCE,
    surfaceStyle: editing ? FLOATING_EDIT_CONTENT : FLOATING_CONTENT,
    glass: { scheme: colorScheme, tint: darkGlass ? 'rgba(10, 10, 10, 0.17)' : undefined, overlay: darkGlass ? 'rgba(0,0,0,0.40)' : undefined },
  };
}

/** The native header stands above the sheet's own backdrop, so a tap on it is caught in a window of its own. */
function HeaderBackdrop({ top, height, onPress }: { top: number; height: number; onPress: () => void }) {
  return (
    <FullWindowOverlay unstable_accessibilityContainerViewIsModal={false}>
      <Pressable
        testID="ConsoleNativeHeaderBackdrop"
        accessibilityRole="button"
        accessibilityLabel="Dismiss console"
        onPress={onPress}
        style={{ position: 'absolute', top, left: 0, right: 0, height }}
      />
    </FullWindowOverlay>
  );
}

type TestcasePanelProps = Pick<Props, 'problem' | 'fieldError'> & {
  state: ConsoleState;
  darkGlass: boolean;
  editing: boolean;
  setEditing: (editing: boolean) => void;
};

function TestcasePanel({ problem, state, fieldError, darkGlass, editing, setEditing }: TestcasePanelProps) {
  const captions = React.useMemo(() => captionsOf(problem), [problem]);
  const firstField = React.useRef<React.ElementRef<typeof TextInput>>(null);
  const [focusAdded, setFocusAdded] = React.useState(false);
  const { selected } = state;

  const add = () => {
    if (!state.addCase()) return;
    setFocusAdded(!floating);
  };
  const edit = () => {
    if (floating) {
      if (editing) Keyboard.dismiss();
      setEditing(!editing);
    } else if (selected?.kind === 'bundled') add();
    else firstField.current?.focus();
  };

  return (
    <View role="tabpanel" testID="ConsolePanel-testcase" style={{ gap: floating ? (editing ? 7 : 10) : 13 }}>
      <CaseChips neutral={floating} darkGlass={darkGlass} editing={editing} cases={state.cases} selectedId={selected?.id ?? null} atCap={state.atCap} onSelect={(id) => { setFocusAdded(false); state.select(id); }} onAdd={add} onEdit={edit} onRemove={floating && editing ? state.removeCase : undefined} />
      {selected ? (
        <>
          <CaseFields inset={floating} surfaceColor={darkGlass ? CASE_CARD : undefined} entry={selected} captions={captions} firstField={firstField} focusOnAppear={focusAdded} fieldError={fieldError} onEdit={(name, text) => state.editField(selected.id, name, text)} />
          {selected.kind === 'custom' && !floating ? (
            <Button label="Delete case" testID="ConsoleDeleteCase" icon="trash-2" onPress={() => state.removeCase(selected.id)} />
          ) : null}
        </>
      ) : (
        <Text variant="muted" testID="ConsoleNoCases">
          {state.hasBundled ? 'Add a case or reset to the samples.' : 'This problem has no bundled cases.'}
        </Text>
      )}
    </View>
  );
}

export function ConsoleSheet({ problem, console: state, colorScheme, fieldError, result, footer, onSheetClosed, onSheetHidden, editorHeightBelowNativeHeader, nativeHeaderBottom }: Props) {
  const [editing, setEditing] = React.useState(false);
  const { height: windowHeight } = useWindowDimensions();
  const { top } = useSafeAreaInsets();
  const headerBottom = nativeHeaderBottom ?? (editorHeightBelowNativeHeader ? windowHeight - editorHeightBelowNativeHeader : 0);
  const headerHeight = Math.max(0, headerBottom - top);
  const darkGlass = floating && colorScheme === 'dark';
  if (!state.open && editing) setEditing(false);

  const sheet = (
    <Sheet
      accessible={false}
      open={state.open}
      onOpenChange={(open) => !open && onSheetClosed()}
      onClosed={onSheetHidden}
      snapPoints={floating ? FLOATING_SNAP_POINTS : SNAP_POINTS}
      handleLabel="Close console"
      testID="ConsoleSheet"
      // Nothing behind the floating console is dimmed: over the dark editor a dim only showed on the header, which turned grey
      // the moment the sheet rose. The clear backdrop still closes the sheet on a tap.
      appearance={consoleAppearance(colorScheme, editing)}
    >
      <SegmentedControl variant="thumb" tone={floating ? "neutral" : "accent"} density={floating ? "compact" : "default"} trackStyle={darkGlass ? CONSOLE_TAB_TRACK : undefined} thumbStyle={darkGlass ? CONSOLE_TAB_THUMB : undefined} testID="ConsoleTabs" options={TABS} value={state.tab} onChange={(tab) => state.setTab(tab as ConsoleTab)} />
      <SheetScroll tapsReachControls contentContainerStyle={{ gap: 12, paddingBottom: 12 }} testID="ConsoleBody">
        {state.tab === 'testcase' ? (
          <TestcasePanel problem={problem} state={state} fieldError={fieldError} darkGlass={darkGlass} editing={editing} setEditing={setEditing} />
        ) : (
          <View role="tabpanel" testID="ConsolePanel-result">
            {result}
          </View>
        )}
      </SheetScroll>
      {footer}
    </Sheet>
  );

  return (
    <>
      {nativeHeaderBottom === undefined ? sheet : (
        <View pointerEvents="box-none" style={[StyleSheet.absoluteFill, { top: nativeHeaderBottom }]}>
          {sheet}
        </View>
      )}
      {floating && state.open && headerHeight > 0 ? <HeaderBackdrop top={top} height={headerHeight} onPress={onSheetClosed} /> : null}
    </>
  );
}
