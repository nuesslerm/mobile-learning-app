import { usePathname } from 'expo-router';

/** The pill belongs to the main screens: it is not drawn over the Settings modal. */
export function usePillVisible(): boolean {
  return !usePathname().startsWith('/settings');
}
