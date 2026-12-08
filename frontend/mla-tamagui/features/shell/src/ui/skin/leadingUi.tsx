import type { ComponentProps } from 'react';

import { useDrawerOpener, useLeadingControl } from './useLeadingControl';

type Ui = typeof import('@lib/skin/ui');

/** The three skin components that draw a screen's top-left control, wrapped so the one drawer-or-back rule holds in every build. */
export function withLeading(ui: Pick<Ui, 'ScreenHeader' | 'useScreenHeaderOptions' | 'HomeTabHeader'>) {
  return {
    ScreenHeader(props: ComponentProps<Ui['ScreenHeader']>) {
      return <ui.ScreenHeader {...useLeadingControl(props)} />;
    },
    useScreenHeaderOptions(props: Parameters<Ui['useScreenHeaderOptions']>[0]) {
      return ui.useScreenHeaderOptions(useLeadingControl(props));
    },
    HomeTabHeader(props: ComponentProps<Ui['HomeTabHeader']>) {
      const onMenu = useDrawerOpener();
      return <ui.HomeTabHeader {...props} onMenu={props.onMenu ?? onMenu} />;
    },
  };
}
