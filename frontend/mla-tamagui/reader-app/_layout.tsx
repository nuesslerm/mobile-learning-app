import { SkinRoot } from '@feature/shell/SkinRoot';
import { RootProvider } from '@lib/skin/ui';
import { Stack } from 'expo-router';
import { GestureHandlerRootView } from 'react-native-gesture-handler';

export default function ReaderLayout() {
  return (
    <GestureHandlerRootView style={{ flex: 1 }}>
      <RootProvider>
        <SkinRoot>
          <Stack screenOptions={{ headerShown: false, orientation: 'landscape' }} />
        </SkinRoot>
      </RootProvider>
    </GestureHandlerRootView>
  );
}
