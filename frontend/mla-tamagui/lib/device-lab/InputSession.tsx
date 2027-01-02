import { DependencyOverridesProvider } from '@lib/app-di';
import { InputError, type DeviceInputs } from '@lib/app-platform';
import { useLifetime } from '@lib/effects';
import { Logger } from '@lib/logging';
import { PlacedText } from '@lib/skin/ui';
import { getLinkingURL } from 'expo-linking';
import { useState, type ReactNode } from 'react';
import { Linking, Platform, StyleSheet, View } from 'react-native';
import { VideoCheck } from './VideoCheck';
import { connectInputs } from './inputs';

async function unavailable(): Promise<never> {
  throw new InputError('Device input session is unavailable.');
}
const blocked: DeviceInputs = { pick: unavailable, paste: unavailable, record: unavailable };
type Session = { inputs?: DeviceInputs; failure?: boolean };

async function join(): Promise<Session> {
  try {
    if (Platform.OS === 'web') {
      const current = new URL(window.location.href);
      const launch = current.href;
      if (current.searchParams.has('wfInput')) {
        current.searchParams.delete('wfInput');
        window.history.replaceState(window.history.state, '', current.href);
      }
      return { inputs: await connectInputs(launch) };
    }
    const url = getLinkingURL() || '';
    const launch = url.includes('wfInput') ? url : (await Linking.getInitialURL()) ?? url;
    return { inputs: await connectInputs(launch) };
  } catch {
    Logger.warn('device_lab.pairing_failed');
    return { inputs: blocked, failure: true };
  }
}
let joining: Promise<Session> | undefined;

export function InputSession({ children }: { children: ReactNode }) {
  const [session, setSession] = useState<Session>();
  useLifetime(() => {
    joining ??= join();
    void joining.then(setSession);
  });
  const hidden = !session || session.failure;
  // Expo Router remounts a layout that never renders its navigator. Keep it mounted behind the pairing screen.
  return (
    <DependencyOverridesProvider overrides={{ deviceInputs: session ?? { inputs: blocked } }}>
      <View style={{ flex: 1 }} pointerEvents={hidden ? 'none' : 'auto'} accessibilityElementsHidden={!!hidden}>
        {children}
      </View>
      {!hidden && session?.inputs && <VideoCheck inputs={session.inputs} />}
      {hidden && (
        <View testID={session ? 'DeviceLabFailed' : 'DeviceLabConnecting'}
          style={[StyleSheet.absoluteFill, { backgroundColor: '#152435', justifyContent: 'center', padding: 32 }]}>
          <PlacedText style={{ color: 'white', fontSize: 18 }}>
            {session ? 'Device input pairing failed. Relaunch with a fresh code.' : 'Connecting device inputs…'}
          </PlacedText>
        </View>
      )}
    </DependencyOverridesProvider>
  );
}
