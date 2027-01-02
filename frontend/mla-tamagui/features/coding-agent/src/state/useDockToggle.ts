import { usePathname, useRouter } from 'expo-router';

import { useAgentDock } from './agentDock';

/** Opens or closes the agent layer; from the Settings modal it first dismisses the modal, which would cover the layer. */
export function useDockToggle(open: boolean): () => void {
  const pathname = usePathname();
  const router = useRouter();
  return () => {
    if (!open && pathname.startsWith('/settings') && router.canDismiss()) router.dismissAll();
    useAgentDock.toggle();
  };
}
