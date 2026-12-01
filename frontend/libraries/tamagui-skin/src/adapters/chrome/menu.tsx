import type { HeaderActionSpec, HeaderGroupItem, HeaderMenuSpec, MenuNode, MenuPanelProps, ScreenHeaderSpec } from '@lib/skin';
import {
  MenuPanel as DesignMenuPanel,
  ScreenHeader as DesignScreenHeader,
  type HeaderMenuSpec as DesignHeaderMenuSpec,
  type MenuNode as DesignMenuNode,
  type ScreenHeaderSpec as DesignScreenHeaderSpec,
  type SfSymbolName,
} from '@lib/tamagui-design-system';

import { glyph } from '../controls/icon';

// The contract names a platform symbol as text; the design system's type lists the names the platform has.
const symbol = (name: string | undefined) => name as SfSymbolName | undefined;

function node(item: MenuNode): DesignMenuNode {
  if (item.kind === 'section') return { ...item, items: item.items.map(node) };
  const drawn = { icon: item.icon ? glyph(item.icon) : undefined, sfSymbol: symbol(item.sfSymbol) };
  if (item.kind === 'submenu') return { ...item, ...drawn, items: item.items.map(node) };
  return { ...item, ...drawn };
}

const menu = (spec: HeaderMenuSpec): DesignHeaderMenuSpec => ({ ...spec, icon: glyph(spec.icon), sfSymbol: symbol(spec.sfSymbol), items: spec.items.map(node) });
const action = (spec: HeaderActionSpec) => ({ ...spec, icon: glyph(spec.icon), sfSymbol: symbol(spec.sfSymbol) });
const groupItem = (item: HeaderGroupItem) => ('items' in item ? menu(item) : action(item));

export function MenuPanel({ icon, items, openPath, ...rest }: MenuPanelProps) {
  return <DesignMenuPanel {...rest} icon={glyph(icon)} items={items.map(node)} {...(openPath ? { openPath: [...openPath] } : {})} />;
}

export function MenuScreenHeader({ glass, placement, ...spec }: ScreenHeaderSpec) {
  const design: DesignScreenHeaderSpec = {
    ...spec,
    leadingStatus: spec.leadingStatus && {
      ...spec.leadingStatus,
      icon: glyph(spec.leadingStatus.icon),
      sfSymbol: symbol(spec.leadingStatus.sfSymbol),
      menu: spec.leadingStatus.menu && { ...spec.leadingStatus.menu, items: spec.leadingStatus.menu.items.map(node) },
    },
    actions: spec.actions?.map(action),
    menu: spec.menu && menu(spec.menu),
    groups: spec.groups?.map((group) => group.map(groupItem)),
  };
  return <DesignScreenHeader {...design} glass={glass} placement={placement} />;
}
