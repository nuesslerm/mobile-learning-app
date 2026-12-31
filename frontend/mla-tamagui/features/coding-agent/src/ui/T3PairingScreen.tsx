import { useOnUnmount } from '@lib/effects';
import { useCallback, useRef, useState } from 'react';
import { Linking, StyleSheet, View } from 'react-native';
import { useKeyboardFrame } from '@lib/keyboard';
import { CameraView } from 'expo-camera';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { type PairingScreenProps } from '@lib/skin';
import { PairingScreen } from '@lib/skin/ui';
import { usePairingCamera } from '../state/usePairingCamera';
import { useCodingAgentPorts } from '../state/ports';
import { parseT3PairingInvite } from '../domain/t3PairingInvite';

interface Props {
  onBack(): void;
  onPair(endpoint: string, code: string, signal: AbortSignal): Promise<void>;
}

export function T3PairingScreen({ onBack, onPair }: Props) {
  const { pairingCamera, pastePairingLink } = useCodingAgentPorts();
  const { permission, request } = usePairingCamera(pairingCamera);

  const [pasteVisible, setPasteVisible] = useState(false);
  const [status, setStatus] =
    useState<PairingScreenProps['status']>('scanning');
  const [error, setError] = useState('');
  const [retryWithPaste, setRetryWithPaste] = useState(false);
  const active = useRef<AbortController | null>(null);
  const keyboard = useKeyboardFrame();
  const { top, bottom } = useSafeAreaInsets();
  const abortPairing = useCallback(() => {
    active.current?.abort();
    active.current = null;
  }, []);
  useOnUnmount(abortPairing);

  async function submit(value: string, method: 'paste' | 'scan') {
    if (active.current) return;
    setPasteVisible(false);
    setRetryWithPaste(method === 'paste');
    const invite = parseT3PairingInvite(value);
    if (!invite) {
      setError(
        'Not a valid pairing code — copy it from your computer and paste again'
      );
      setStatus('error');
      return;
    }
    const attempt = new AbortController();
    active.current = attempt;
    setStatus('connecting');
    const timeout = setTimeout(() => attempt.abort(), 25_000);
    try {
      await onPair(invite.endpoint, invite.code, attempt.signal);
    } catch (cause) {
      if (active.current !== attempt) return;
      setError(
        attempt.signal.aborted
          ? 'The connection timed out. Check that the desktop is online and try again.'
          : cause instanceof Error
            ? cause.message
            : 'Pairing failed.'
      );
      setStatus('error');
    } finally {
      clearTimeout(timeout);
      if (active.current === attempt) active.current = null;
    }
  }
  return (
    <View collapsable={false} style={styles.screen}>
      <PairingScreen
        permission={
          !permission
            ? 'loading'
            : permission.granted
              ? 'granted'
              : permission.canAskAgain === false
                ? 'denied'
                : 'prompt'
        }
        status={status}
        error={error}
        retryWithPaste={retryWithPaste}
        topInset={top}
        bottomInset={bottom} keyboardInset={keyboard.height}
        pasteVisible={pasteVisible}
        camera={
          permission?.granted && !pasteVisible && status === 'scanning' ? (
            <CameraView
              facing="back"
              style={StyleSheet.absoluteFill}
              barcodeScannerSettings={{ barcodeTypes: ['qr'] }}
              onBarcodeScanned={({ data }) => void submit(data, 'scan')}
            />
          ) : undefined
        }
        onBack={() => { abortPairing(); onBack(); }}
        onCamera={() => {
          const action =
            permission?.canAskAgain === false
              ? Linking.openSettings()
              : request();
          void action.catch(() => {
            setError(
              'Camera access is unavailable. Paste the pairing code instead.'
            );
            setRetryWithPaste(false);
            setStatus('error');
          });
        }}
        onPaste={() => {
          setStatus('scanning');
          if (pastePairingLink) {
            void pastePairingLink().then((text) => submit(text, 'paste')).catch((cause) => {
              setError(cause instanceof Error ? cause.message : 'Could not paste the pairing link.');
              setRetryWithPaste(true);
              setStatus('error');
            });
            return;
          }
          setPasteVisible(true);
        }}
        onCancel={() => setPasteVisible(false)}
        onRetry={() => setStatus('scanning')}
        onSubmit={(value) => void submit(value, 'paste')}
      />
    </View>
  );
}

const styles = StyleSheet.create({ screen: { flex: 1 } });
