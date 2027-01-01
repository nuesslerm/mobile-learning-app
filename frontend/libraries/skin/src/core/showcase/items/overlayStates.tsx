import { useState, useSyncExternalStore } from 'react';
import type { ReactNode } from 'react';
import { View } from 'react-native';

import type { SheetProps } from '../../../ports/Overlays';
import { useSkin } from '../../SkinContext';
import type { ShowcaseState } from '../catalog';
import { pageItem, stateItem } from '../stateItem';
import { ShowcaseSheetRows } from './sheets';

/** What every state that draws on the page names what it opens, so a reader can tell it is up. */
export const OVERLAY = 'ShowcaseOverlay';
const noop = () => undefined;

const never = () => noop;

/** Open once the page is the browser's own: a server render has nowhere to draw what opens outside the page's tree. */
export function useOpened(initial = true): [boolean, (open: boolean) => void] {
  const [open, setOpen] = useState(initial);
  const mounted = useSyncExternalStore(never, () => true, () => false);
  return [open && mounted, setOpen];
}

function alertState(title: string, description: string, confirmLabel: string, destructive: boolean) {
  return function AlertDialogState() {
    const skin = useSkin();
    const [open, setOpen] = useOpened();
    return (
      <skin.AlertDialog
        open={open}
        onOpenChange={setOpen}
        title={title}
        description={description}
        confirmLabel={confirmLabel}
        destructive={destructive}
        onConfirm={() => setOpen(false)}
        testID={OVERLAY}
      />
    );
  };
}

export const ALERT_DIALOG_STATES: readonly ShowcaseState[] = [
  { id: 'default', Component: alertState('Leave the session?', 'Your progress is saved.', 'Leave', false) },
  { id: 'destructive', Component: alertState('Delete everything?', 'This removes every saved session.', 'Delete', true) },
];

function promptState(initialValue?: string) {
  return function PromptDialogState() {
    const skin = useSkin();
    const [open, setOpen] = useOpened();
    return (
      <skin.PromptDialog
        open={open}
        onOpenChange={setOpen}
        title="Rename"
        description="Give the collection a new name."
        initialValue={initialValue}
        placeholder="New name"
        confirmLabel="Save"
        onSubmit={() => setOpen(false)}
        testID={OVERLAY}
      />
    );
  };
}

export const PROMPT_DIALOG_STATES: readonly ShowcaseState[] = [
  { id: 'empty', Component: promptState() },
  { id: 'filled', Component: promptState('Graph problems') },
];

function OpenSheet({ title, children, ...sheet }: Pick<SheetProps, 'snapPoints' | 'appearance' | 'handleLabel'> & { title: string; children: ReactNode }) {
  const skin = useSkin();
  const [open, setOpen] = useOpened();
  return (
    <skin.Sheet open={open} onOpenChange={setOpen} testID={OVERLAY} {...sheet}>
      <skin.SheetHeader onClose={() => setOpen(false)} testID={`${OVERLAY}Header`}>
        <skin.Text variant="heading">{title}</skin.Text>
      </skin.SheetHeader>
      {children}
    </skin.Sheet>
  );
}

function SheetBody({ children }: { children: string }) {
  const skin = useSkin();
  return (
    <skin.Stack paddingX="sm" paddingY="md">
      <skin.Text>{children}</skin.Text>
    </skin.Stack>
  );
}

function SheetTwoHeights() {
  return (
    <OpenSheet title="Two heights" snapPoints={[85, 50]}>
      <SheetBody>Drag the handle to switch between the two heights.</SheetBody>
    </OpenSheet>
  );
}

function SheetCompact() {
  return (
    <OpenSheet title="Compact sheet" snapPoints={[40]} handleLabel="Close the compact sheet">
      <SheetBody>A single height for a short message or a quick action.</SheetBody>
    </OpenSheet>
  );
}

function SheetNoBackdrop() {
  return (
    <OpenSheet title="Interactive background" snapPoints={[35]} appearance={{ backdrop: 'none' }}>
      <SheetBody>The page behind this sheet still takes touches.</SheetBody>
    </OpenSheet>
  );
}

export const SHEET_STATES: readonly ShowcaseState[] = [
  { id: 'two-heights', Component: SheetTwoHeights },
  { id: 'compact', Component: SheetCompact },
  { id: 'no-backdrop', Component: SheetNoBackdrop },
];

function SheetScrollRows() {
  const skin = useSkin();
  return (
    <OpenSheet title="Scrolling body" snapPoints={[85]}>
      <skin.SheetScroll testID={`${OVERLAY}Body`}>
        <ShowcaseSheetRows testID={OVERLAY} />
      </skin.SheetScroll>
    </OpenSheet>
  );
}

export const SheetScrollItem = pageItem({ id: 'sheet-scroll', group: 'overlays', title: 'SheetScroll' }, [{ id: 'rows', Component: SheetScrollRows }]);

function SheetHeaderTitle() {
  const skin = useSkin();
  return (
    <skin.SheetHeader testID="ShowcaseSheetHeaderTitle">
      <skin.Text variant="heading">Filters</skin.Text>
    </skin.SheetHeader>
  );
}

function SheetHeaderWithClose() {
  const skin = useSkin();
  return (
    <skin.SheetHeader onClose={noop} testID="ShowcaseSheetHeaderWithClose">
      <skin.Text variant="heading">Filters</skin.Text>
    </skin.SheetHeader>
  );
}

function SheetHeaderLeadingAndTrailing() {
  const skin = useSkin();
  return (
    <skin.SheetHeader
      onClose={noop}
      leading={<skin.CompactIconButton label="Back" icon="chevron-left" onPress={noop} />}
      trailing={<skin.CompactIconButton label="Save filters" icon="star" onPress={noop} />}
      testID="ShowcaseSheetHeaderLeadingAndTrailing"
    >
      <skin.Text variant="heading">Filters</skin.Text>
    </skin.SheetHeader>
  );
}

export const SheetHeaderItem = stateItem({ id: 'sheet-header', group: 'overlays', title: 'SheetHeader' }, [
  { id: 'title', Component: SheetHeaderTitle, width: 'fill' },
  { id: 'with-close', Component: SheetHeaderWithClose, width: 'fill' },
  { id: 'leading-and-trailing', Component: SheetHeaderLeadingAndTrailing, width: 'fill' },
]);

const PAGES = ['Arrays', 'Graphs', 'Dynamic programming'];

function pagerState(count: number) {
  return function SheetPagerState() {
    const skin = useSkin();
    const [page, setPage] = useState(0);
    return (
      <View style={{ height: 140 }}>
        <skin.SheetPager
          page={page}
          onPageChange={setPage}
          pages={PAGES.slice(0, count).map((label) => ({
            id: label,
            label,
            content: (
              <skin.Stack paddingX="sm" paddingY="md">
                <skin.Text>{label}</skin.Text>
              </skin.Stack>
            ),
          }))}
        />
      </View>
    );
  };
}

export const SheetPagerItem = stateItem({ id: 'sheet-pager', group: 'overlays', title: 'SheetPager' }, [
  { id: 'first-page', Component: pagerState(3), width: 'fill' },
  { id: 'one-page', Component: pagerState(1), width: 'fill' },
]);

const TABS = [
  { id: 'all', label: 'All' },
  { id: 'saved', label: 'Saved' },
  { id: 'recent', label: 'Recent' },
];

function tabsState(testID: string, value: string, accent?: string) {
  return function CompactTabsState() {
    const skin = useSkin();
    const [selected, setSelected] = useState(value);
    return <skin.CompactTabs items={TABS.map((tab) => ({ ...tab, accent: tab.id === accent }))} value={selected} onChange={setSelected} testID={testID} />;
  };
}

export const CompactTabsItem = stateItem({ id: 'compact-tabs', group: 'navigation', title: 'CompactTabs' }, [
  { id: 'first-selected', Component: tabsState('ShowcaseCompactTabsFirst', 'all'), width: 'fill' },
  { id: 'second-selected', Component: tabsState('ShowcaseCompactTabsSecond', 'saved'), width: 'fill' },
  { id: 'with-accent', Component: tabsState('ShowcaseCompactTabsAccent', 'all', 'recent'), width: 'fill' },
]);
