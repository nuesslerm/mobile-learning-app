import type { KeyboardToolbarButtonProps, KeyboardToolbarRailProps, KeyboardToolbarScrollProps, KeyboardToolbarTargetProps } from '@lib/skin';
import {
  KeyboardToolbarAwareScrollView,
  KeyboardToolbarButton as DesignButton,
  KeyboardToolbarRail as DesignRail,
  KeyboardToolbarTarget as DesignTarget,
} from '@lib/tamagui-design-system';
import type { ComponentProps } from 'react';

import { glyph } from '../controls/icon';

export function KeyboardToolbarRail(props: KeyboardToolbarRailProps) {
  return <DesignRail {...props} />;
}

export function KeyboardToolbarButton({ icon, systemSymbol, ...rest }: KeyboardToolbarButtonProps) {
  // the contract names a platform symbol as text; the design system checks the name itself
  const symbol = systemSymbol as ComponentProps<typeof DesignButton>['systemSymbol'];
  return <DesignButton {...rest} {...(icon ? { icon: glyph(icon) } : {})} {...(symbol ? { systemSymbol: symbol } : {})} />;
}

// The design system's target reads the keyboard and the open sheets itself.
export function KeyboardToolbarTarget({ keyboard: _keyboard, covered: _covered, ...rest }: KeyboardToolbarTargetProps) {
  return <DesignTarget {...rest} />;
}

export function KeyboardToolbarScroll(props: KeyboardToolbarScrollProps) {
  return <KeyboardToolbarAwareScrollView {...props} />;
}
