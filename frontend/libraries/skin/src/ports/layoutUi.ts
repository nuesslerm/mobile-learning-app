import type { ComponentType } from 'react';

import type { LayoutProps, TextProps } from './Layout';

/** A box as a screen writes it with a static import: `fill` takes the room its parent has left, `distribute` places what it holds along its line. */
export type BoxProps = Omit<LayoutProps, 'grow' | 'justify'> & { fill?: boolean; distribute?: LayoutProps['justify'] };

// Apart from the other entries: the Tamagui skin's are styled() components its compiler evaluates at build time.
// The bundler resolves this module to the skin the build was made for (EXPO_PUBLIC_SKIN): these lines only give the names their types.
export declare const Row: ComponentType<BoxProps>;
export declare const Stack: ComponentType<BoxProps>;
export declare const Text: ComponentType<TextProps>;
