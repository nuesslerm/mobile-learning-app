// The default export is the sheet
// component and the named exports render passthrough Views in jsdom.
import type { ComponentType, ReactNode, Ref } from 'react';
import { createElement, useCallback, useImperativeHandle, useMemo, useRef } from 'react';
import { FlatList, ScrollView, TextInput, View } from 'react-native-web';

import type { StubOf } from './types';

type SheetProps = {
  children?: ReactNode; testID?: string; index?: number; bottomInset?: number; backdropComponent?: unknown;
  containerStyle?: { pointerEvents?: string }; activeOffsetY?: unknown; handleComponent?: ComponentType;
  onAnimate?: (from: number, to: number) => void; onClose?: () => void; ref?: Ref<unknown>;
};
interface SheetControl { hold: boolean; swipeDown: () => void; landed: () => void; owner?: object }

const Box = (props: SheetProps) => createElement(View, { testID: props.testID }, props.children);
// `data-active-offset-y` mirrors the one prop the design-system Sheet sets only on web, so a flow test can assert each platform branch;
// `data-keyboard-lift` mirrors how far the design-system Sheet lifts its bottom edge for the keyboard (`bottomInset`), which no jsdom layout can show.
// A test plays the sheet's own signals through `globalThis.__flowSheet`: `swipeDown()` is its way down starting, `landed()` its end.
// The end comes at once when the caller closes the sheet, unless the test sets `hold` to look at the way down.
const flow = globalThis as { __flowSheet?: SheetControl };
const control: SheetControl = (flow.__flowSheet ??= { hold: false, swipeDown() {}, landed() {} });
const Sheet = (props: SheetProps) => {
  const live = useRef(props);
  live.current = props;
  const surfaceOwner = useRef({});
  const settled = useRef(false);
  const api = useMemo(() => ({
    close() {
      const current = live.current;
      if ((current.index ?? 0) < 0) return;
      if (current.onAnimate) current.onAnimate(current.index ?? 0, -1);
      else current.onClose?.();
    },
    snapToIndex() {},
  }), []);
  useImperativeHandle(props.ref, () => api, [api]);

  const attach = useCallback((surface: unknown) => {
    if (!surface) {
      if (control.owner === surfaceOwner.current) {
        control.owner = undefined;
        control.swipeDown = () => undefined;
        control.landed = () => undefined;
      }
      return;
    }
    control.owner = surfaceOwner.current;
    control.swipeDown = api.close;
    control.landed = () => {
      settled.current = true;
      live.current.onClose?.();
    };
    if ((props.index ?? 0) >= 0) settled.current = false;
    else if (!control.hold && !settled.current) control.landed();
  }, [api, props.index]);
  return createElement(
    View,
    {
      ref: attach,
      testID: props.testID,
      dataSet: {
        sheet: 'true',
        keyboardLift: String(props.bottomInset ?? 0),
        backdrop: String(Boolean(props.backdropComponent)),
        ...(props.containerStyle && props.containerStyle.pointerEvents
          ? { containerPointerEvents: props.containerStyle.pointerEvents }
          : {}),
        ...(props.activeOffsetY
          ? { activeOffsetY: JSON.stringify(props.activeOffsetY) }
          : {}),
      },
    },
    props.handleComponent ? createElement(props.handleComponent, {}) : null,
    props.children
  );
};
type Rest = { children?: ReactNode; [name: string]: unknown };
const BottomSheetModalProvider = (p: Rest) => p.children ?? null;
const BottomSheetScrollView = (p: Rest) => createElement(ScrollView, p, p.children);
const BottomSheetTextInput = (p: Rest) => createElement(TextInput, p);
const BottomSheetFlatList = (p: Rest) => createElement(FlatList, p);
const named = {
  BottomSheetModal: Sheet,
  BottomSheetModalProvider,
  BottomSheetView: Box,
  BottomSheetScrollView,
  BottomSheetBackdrop: Box,
  BottomSheetHandle: Box,
  BottomSheetFooter: Box,
  BottomSheetTextInput,
  BottomSheetFlatList,
  useBottomSheet: () => ({
    close() {},
    expand() {},
    collapse() {},
    snapToIndex() {},
    snapToPosition() {},
  }),
  useBottomSheetModal: () => ({ dismiss() {}, dismissAll() {} }),
} satisfies StubOf<typeof import('@gorhom/bottom-sheet')>;

export default Sheet;
export const {
  BottomSheetModal, BottomSheetView, BottomSheetBackdrop, BottomSheetHandle, BottomSheetFooter,
  useBottomSheet, useBottomSheetModal,
} = named;
export { BottomSheetModalProvider, BottomSheetScrollView, BottomSheetTextInput, BottomSheetFlatList };
