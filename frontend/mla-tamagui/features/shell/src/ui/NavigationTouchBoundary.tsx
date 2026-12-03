import { MenuTouchCaptureContext } from '@lib/navigation';
import { usePathname } from 'expo-router';
import { useCallback, useState, useSyncExternalStore, type ReactNode } from 'react';
import { Platform, View, type GestureResponderEvent } from 'react-native';
import { GestureHandlerRootView } from 'react-native-gesture-handler';
import { FullWindowOverlay } from 'react-native-screens';

import { createNavigationTouchStore, type NavigationTouchStore } from '../state/navigationTouchStore';

const getServerTouch = () => null;

function SheetTouchOverlay({ store, path }: { store: NavigationTouchStore; path: string }) {
  const touch = useSyncExternalStore(store.subscribe, store.getSnapshot, getServerTouch);
  if (!touch || touch.path === path || !/^\/leetcode\/[^/]+\/(history|description)$/.test(path)) return null;

  // The sheet backdrop has a native tap recognizer that runs before React responder capture.
  return (
    <FullWindowOverlay unstable_accessibilityContainerViewIsModal={false}>
      <View
        accessible={false}
        collapsable={false}
        onStartShouldSetResponder={() => true}
        onResponderGrant={store.extend}
        style={{ position: 'absolute', left: touch.x - 30, top: touch.y - 30, width: 60, height: 60 }}
      />
    </FullWindowOverlay>
  );
}

export function NavigationTouchBoundary({ children }: { children: ReactNode }) {
  const path = usePathname();
  const [store] = useState(createNavigationTouchStore);
  const captureRepeat = useCallback(({ nativeEvent }: GestureResponderEvent) => (
    store.capture(path, nativeEvent.pageX, nativeEvent.pageY)
  ), [path, store]);
  const captureTouch = Platform.OS === 'ios' ? captureRepeat : undefined;

  return (
    <MenuTouchCaptureContext.Provider value={captureTouch}>
      <GestureHandlerRootView style={{ flex: 1 }} onStartShouldSetResponderCapture={captureTouch}>
        {children}
        {captureTouch && <SheetTouchOverlay store={store} path={path} />}
      </GestureHandlerRootView>
    </MenuTouchCaptureContext.Provider>
  );
}
