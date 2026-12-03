'use strict';
// Callable module object (see lucide stub): the default export is the sheet
// component and the named exports render passthrough Views in jsdom.
const React = require('react');
const RN = require('react-native-web');
const Box = (props) =>
  React.createElement(RN.View, { testID: props.testID }, props.children);
// `data-active-offset-y` mirrors the one prop the design-system Sheet sets only on web, so a flow test can assert each platform branch;
// `data-keyboard-lift` mirrors how far the design-system Sheet lifts its bottom edge for the keyboard (`bottomInset`), which no jsdom layout can show.
// A test plays the sheet's own signals through `globalThis.__flowSheet`: `swipeDown()` is its way down starting, `landed()` its end.
// The end comes at once when the caller closes the sheet, unless the test sets `hold` to look at the way down.
const control = (globalThis.__flowSheet ??= { hold: false, swipeDown() {}, landed() {} });
const Sheet = (props) => {
  const live = React.useRef(props);
  live.current = props;
  const surfaceOwner = React.useRef({});
  const settled = React.useRef(false);
  const api = React.useMemo(() => ({
    close() {
      const current = live.current;
      if (current.index < 0) return;
      if (current.onAnimate) current.onAnimate(current.index, -1);
      else current.onClose?.();
    },
    snapToIndex() {},
  }), []);
  React.useImperativeHandle(props.ref, () => api, [api]);

  const attach = React.useCallback((surface) => {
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
    if (props.index >= 0) settled.current = false;
    else if (!control.hold && !settled.current) control.landed();
  }, [api, props.index]);
  return React.createElement(
    RN.View,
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
    props.handleComponent ? React.createElement(props.handleComponent, {}) : null,
    props.children
  );
};
const named = {
  __esModule: true,
  BottomSheet: Sheet,
  BottomSheetModal: Sheet,
  BottomSheetModalProvider: (p) => p.children ?? null,
  BottomSheetView: Box,
  BottomSheetScrollView: (p) =>
    React.createElement(RN.ScrollView, p, p.children),
  BottomSheetBackdrop: Box,
  BottomSheetHandle: Box,
  BottomSheetFooter: Box,
  BottomSheetTextInput: (p) => React.createElement(RN.TextInput, p),
  BottomSheetFlatList: (p) => React.createElement(RN.FlatList, p),
  useBottomSheet: () => ({
    close() {},
    expand() {},
    collapse() {},
    snapToIndex() {},
    snapToPosition() {},
  }),
  useBottomSheetModal: () => ({ dismiss() {}, dismissAll() {} }),
  useBottomSheetDynamicSnapPoints: () => ({
    animatedSnapPoints: { value: ['CONTENT_HEIGHT'] },
    animatedHandleHeight: { value: 0 },
    animatedContentHeight: { value: 0 },
    handleContentLayout() {},
  }),
};
// Own enumerable properties, not a Proxy: the ESM interop enumerates them to
// build the namespace, so named imports resolve.
module.exports = Object.assign(Sheet, named, { default: Sheet });
