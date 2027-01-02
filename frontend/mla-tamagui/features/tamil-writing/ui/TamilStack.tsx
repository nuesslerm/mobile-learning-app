import { Stack } from 'expo-router';

import { useTamilWriting } from '../state/useCases';

export function TamilStack() {
  const run = useTamilWriting();
  // a recording belongs to the screen that started it: any push, pop or swipe back ends it
  return <Stack screenOptions={{ headerShown: false }} screenListeners={{ state: () => run({ kind: 'StopRecording' }) }} />;
}
