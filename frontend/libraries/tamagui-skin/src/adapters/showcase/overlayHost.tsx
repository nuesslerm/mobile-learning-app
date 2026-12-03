import { PortalHost, PortalItem } from '@lib/tamagui-design-system/primitives';
import type { ReactNode } from 'react';

const hostName = 'showcase-overlays';

export function Overlay({ id, children }: { id: string; children: ReactNode }) {
  return <PortalItem hostName={hostName} name={id}>{children}</PortalItem>;
}

export function OverlayHost() {
  return <PortalHost name={hostName} />;
}
