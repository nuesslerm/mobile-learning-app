import { createContext, useContext } from 'react';
import { Platform } from 'react-native';

import { useNativeHeaderStore } from './nativeHeaderStore';

import { nativeHeaderActive, type HeaderEnv } from '../core/headerEnv';

/** Whether the screens below render as screens of a native stack; a container with its own navigation (the agent dock) sets it false. */
export const InNativeStack = createContext(true);

/** What decides between the system header and the app's own header: the platform, the setting and the screen's own opt-in. */
export function useHeaderEnv(optedIn: boolean): HeaderEnv {
  const nativeHeaders = useNativeHeaderStore((state) => state.enabled);
  // a native bar is a stack screen's option: with no stack to draw it, the opt-in falls back to the app's own header
  const inStack = useContext(InNativeStack);
  return { platform: Platform.OS, nativeHeaders, optedIn: optedIn && inStack };
}

/** Whether the system header is the one in play, whichever screen asks: the root follows it for the navigator's theme and the OS chrome. */
export function useNativeHeaderPath(): boolean {
  return nativeHeaderActive(useHeaderEnv(true));
}
