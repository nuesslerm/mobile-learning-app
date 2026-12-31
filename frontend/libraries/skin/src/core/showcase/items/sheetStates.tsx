import type { ContentDialogProps } from '../../../ports/Overlays';
import type { OptionSheetProps } from '../../../ports/Skin';
import { useSkin } from '../../SkinContext';
import { useSkinTheme } from '../../SkinThemeContext';
import { pageItem } from '../stateItem';
import { OVERLAY, useOpened } from './overlayStates';

const noop = () => undefined;

function BottomSheetOpen() {
  const skin = useSkin();
  const { colors } = useSkinTheme();
  const [open, setOpen] = useOpened();
  return (
    <skin.BottomSheet
      visible={open}
      onClose={() => setOpen(false)}
      label="Dismiss discard changes"
      // A skin without a sheet surface of its own takes it from the caller, as the app's callers give it.
      style={{ backgroundColor: colors.sheetSurface, borderTopLeftRadius: 22, borderTopRightRadius: 22, padding: 16, paddingBottom: 32 }}
    >
      {(dismiss) => (
        <skin.Stack gap="md" testID={OVERLAY}>
          <skin.Text variant="heading">Discard changes?</skin.Text>
          <skin.Text variant="muted">Replace the phone draft with the latest desktop file?</skin.Text>
          <skin.Button label="Discard" tone="danger" emphasis="primary" onPress={() => dismiss()} testID={`${OVERLAY}-Discard`} />
          <skin.Button label="Keep editing" emphasis="outline" onPress={() => dismiss()} testID={`${OVERLAY}-Keep`} />
        </skin.Stack>
      )}
    </skin.BottomSheet>
  );
}

export const BottomSheetItem = pageItem({ id: 'bottom-sheet', group: 'overlays', title: 'BottomSheet' }, [{ id: 'open', Component: BottomSheetOpen }]);

function PageSheetOpen() {
  const skin = useSkin();
  const [open, setOpen] = useOpened();
  if (!open) return null;
  return (
    <skin.PageSheet open onOpenChange={setOpen} testID={OVERLAY}>
      <skin.SheetHeader onClose={() => setOpen(false)} testID={`${OVERLAY}Header`}>
        <skin.Text variant="heading">Symbol bar</skin.Text>
      </skin.SheetHeader>
      <skin.Stack gap="sm" paddingX="sm" paddingY="md">
        <skin.Text>Choose the symbols the keyboard bar offers while you write code.</skin.Text>
        <skin.Text variant="muted">Swipe down to put the sheet away.</skin.Text>
      </skin.Stack>
    </skin.PageSheet>
  );
}

export const PageSheetItem = pageItem({ id: 'page-sheet', group: 'overlays', title: 'PageSheet' }, [{ id: 'open', Component: PageSheetOpen }]);

const EXPORT: ContentDialogProps['actions'] = [
  { label: 'Copy', emphasis: 'outline', onPress: noop, testID: `${OVERLAY}-Copy` },
  { label: 'Share', emphasis: 'secondary', onPress: noop, testID: `${OVERLAY}-Share` },
];

const LINES = ['Two Sum', 'Valid Anagram', 'Merge Intervals', 'Group Anagrams', 'Top K Frequent Elements', 'Product of Array Except Self', 'Longest Consecutive Sequence', 'Valid Sudoku'];

function contentDialogState(dialog: Pick<ContentDialogProps, 'subtitle' | 'actions' | 'maxContentHeight'>, lines: readonly string[]) {
  return function ContentDialogState() {
    const skin = useSkin();
    const [open, setOpen] = useOpened();
    return (
      <skin.ContentDialog {...dialog} open={open} onOpenChange={setOpen} title="Solved this week" testID={OVERLAY}>
        <skin.Stack gap="sm">
          {lines.map((line) => (
            <skin.Text key={line}>{line}</skin.Text>
          ))}
        </skin.Stack>
      </skin.ContentDialog>
    );
  };
}

export const ContentDialogItem = pageItem({ id: 'content-dialog', group: 'overlays', title: 'ContentDialog' }, [
  { id: 'default', Component: contentDialogState({}, LINES.slice(0, 3)) },
  { id: 'with-subtitle-and-actions', Component: contentDialogState({ subtitle: '3 problems', actions: EXPORT }, LINES.slice(0, 3)) },
  { id: 'scrolling', Component: contentDialogState({ subtitle: '8 problems', maxContentHeight: 120 }, LINES) },
]);

const FONTS: OptionSheetProps['options'] = [
  { id: 'system', label: 'System', subtitle: 'The font of this phone' },
  { id: 'serif', label: 'Serif', subtitle: 'For long answers' },
  { id: 'mono', label: 'Monospace' },
];

function optionSheetState(selected?: string) {
  return function OptionSheetState() {
    const skin = useSkin();
    const [open, setOpen] = useOpened();
    if (!open) return null;
    return (
      <skin.OptionSheet
        title="Chat font"
        dismissLabel="Dismiss Chat font"
        bottomInset={16}
        options={FONTS.map((font) => ({ ...font, selected: font.id === selected }))}
        onSelect={noop}
        onClose={() => setOpen(false)}
        testID={OVERLAY}
      />
    );
  };
}

export const OptionSheetItem = pageItem({ id: 'option-sheet', group: 'overlays', title: 'OptionSheet' }, [
  { id: 'one-selected', Component: optionSheetState('system') },
  { id: 'none-selected', Component: optionSheetState() },
]);
