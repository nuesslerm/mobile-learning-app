import { Stack } from 'expo-router';

import { useTamilWritingPorts } from '../state/ports';

export function TamilStack() {
  const { audio } = useTamilWritingPorts();
  // a recording belongs to the screen that started it: any push, pop or swipe back ends it
  return <Stack screenOptions={{ headerShown: false }} screenListeners={{ state: () => audio.stop() }} />;
}
