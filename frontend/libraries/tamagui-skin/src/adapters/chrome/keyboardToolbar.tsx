import type { KeyboardToolbarButtonProps, KeyboardToolbarRailProps } from '@lib/skin';
import { KeyboardToolbarButton as DesignButton, KeyboardToolbarRail as DesignRail } from '@lib/tamagui-design-system';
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
