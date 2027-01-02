import { QueryClient, focusManager } from '@tanstack/react-query';
import { AppState, Platform } from 'react-native';

// A phone has no window focus: a query that refetches on focus hears the app come back to the foreground instead.
if (Platform.OS !== 'web') {
  focusManager.setEventListener((setFocused) => {
    const subscription = AppState.addEventListener('change', (state) => setFocused(state === 'active'));
    return () => subscription.remove();
  });
}

export function createCodingAgentQueryClient() {
  return new QueryClient({ defaultOptions: { queries: { retry: false } } });
}
