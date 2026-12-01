import { createContext } from 'react';
import type { GestureResponderEvent } from 'react-native';

// A native modal can deliver a menu press outside the navigator's responder tree: the navigator's touch boundary hands its capture to a menu here.
export const MenuTouchCaptureContext = createContext<((event: GestureResponderEvent) => boolean) | undefined>(undefined);
