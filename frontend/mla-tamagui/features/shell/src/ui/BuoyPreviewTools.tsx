import { FloatingDevTools } from '@buoy-gg/core';
import { LicenseManager, useProAccess } from '@buoy-gg/license';
import {
  AccountSetupButton,
  BuoyNeedsPlanCard,
  BuoySignInCard,
  NightButton,
  NightFootnote,
  useSignInState,
} from '@buoy-gg/shared-ui';
import { ReportingBoundary } from '@lib/app-platform';
import { Logger } from '@lib/logging';
import { useOpenSheetStore } from '@lib/navigation';
import { ALL_SKINS, DESIGN_LABELS, switchAppSkin, useSkinSelection, type SkinId } from '@lib/skin';
import { debugStores } from '@lib/skin/ui';
import { useMemo, useRef, useState, useSyncExternalStore, type ComponentProps } from 'react';
import { PanResponder, Pressable, StyleSheet, View, useWindowDimensions } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import { LAB_SKINS } from './skin/labSkins';

function BuoySkinPicker() {
  const activeSkin = useSkinSelection();
  const switching = useRef(false);
  const [status, setStatus] = useState<'ready' | 'switching' | 'failed'>('ready');

  async function selectSkin(next: SkinId) {
    if (switching.current || next === activeSkin) return;
    switching.current = true;
    setStatus('switching');
    try {
      await switchAppSkin(next);
      setStatus('ready');
    } catch (error) {
      Logger.withError(error).warn('shell.buoy_skin.switch_failed', { skin: next });
      setStatus('failed');
    } finally {
      switching.current = false;
    }
  }

  return (
    <View style={styles.skinPicker}>
      {ALL_SKINS.map((id) => (
        <NightButton
          key={id}
          testID={`buoy-skin-${id}`}
          label={id === activeSkin ? `${DESIGN_LABELS[id]} (current)` : DESIGN_LABELS[id]}
          disabled={id === activeSkin || status === 'switching'}
          fullWidth
          onPress={() => void selectSkin(id)}
        />
      ))}
      {status === 'failed' && <NightFootnote tone="danger">Couldn’t switch skins. Try again.</NightFootnote>}
    </View>
  );
}

const apps: ComponentProps<typeof FloatingDevTools>['apps'] = LAB_SKINS ? [{
  id: 'mla-skin',
  name: 'Skin',
  icon: 'SKIN',
  component: BuoySkinPicker,
  modal: { subtitle: 'Preview a skin on the current page.' },
  singleton: true,
}] : undefined;

const stores = { ...debugStores, sheets: useOpenSheetStore };
// What Buoy Desktop may do in a preview build: it measures (renders, frames), and to do so it taps and changes the route.
const BUOY_DESKTOP = {
  enableInRelease: true,
  socketURL: 'http://localhost:42831',
  releaseActions: ['highlight-updates', 'route-events', 'perf-monitor'],
};
const clamp = (n: number, limit: number) => Math.max(0, Math.min(n, limit));

function BuoyAccountControl() {
  const [open, setOpen] = useState(false);
  const needsPlan = useSignInState() === 'active';
  const screen = useWindowDimensions();
  const inset = useSafeAreaInsets();
  const [size, measure] = useState({ width: 0, height: 0 });
  const [position, move] = useState<{ x: number; y: number }>();
  const maxX = Math.max(0, screen.width - inset.left - inset.right - size.width);
  const maxY = Math.max(0, screen.height - inset.top - inset.bottom - size.height);
  const x = clamp(position?.x ?? maxX - 16, maxX);
  const y = clamp(position?.y ?? maxY - 8, maxY);
  const start = useRef({ x, y });
  const current = useRef({ x, y, maxX, maxY });
  current.current = { x, y, maxX, maxY };
  const pan = useMemo(() => PanResponder.create({
    onMoveShouldSetPanResponderCapture: (_, g) => Math.hypot(g.dx, g.dy) > 5,
    onPanResponderGrant: () => { start.current = current.current; },
    onPanResponderMove: (_, g) => move({
      x: clamp(start.current.x + g.dx, current.current.maxX),
      y: clamp(start.current.y + g.dy, current.current.maxY),
    }),
    onPanResponderTerminationRequest: () => false,
  }), []);
  return (
    <View style={StyleSheet.absoluteFill} pointerEvents="box-none">
      <View
        {...pan.panHandlers}
        onLayout={({ nativeEvent: { layout } }) => measure({ width: layout.width, height: layout.height })}
        style={{ position: 'absolute', right: inset.right, bottom: inset.bottom, transform: [{ translateX: x - maxX }, { translateY: y - maxY }] }}
      >
        <AccountSetupButton expanded={open} needsPlan={needsPlan} onPress={() => setOpen(true)} />
      </View>
      {open && (
        <View accessibilityViewIsModal style={styles.scrim}>
          <Pressable style={StyleSheet.absoluteFill} accessibilityLabel="Dismiss Buoy" onPress={() => setOpen(false)} />
          {needsPlan
            ? <BuoyNeedsPlanCard onClose={() => setOpen(false)} />
            : <BuoySignInCard onClose={() => setOpen(false)} />}
        </View>
      )}
    </View>
  );
}

export class BuoyLicenceError extends Error {
  constructor(
    message: string,
    readonly kind: 'transport' | 'verdict' | null,
  ) {
    super(message);
    this.name = 'BuoyLicenceError';
  }
}

function licenceFailure(): string | null {
  const { error, errorKind } = LicenseManager.getState();
  return error ? `${errorKind ?? 'unknown'}: ${error}` : null;
}

const subscribeLicence = (onChange: () => void) => LicenseManager.subscribe(onChange);

/**
 * Buoy keeps a failed licence check in its own state and retries, and throws nothing: without this the app shows a
 * "Sign in" pill and nothing is logged. Rendering the failure as a throw hands it to the boundary around this watcher.
 */
function LicenceWatch({ failure }: { failure: string | null }) {
  if (failure) throw new BuoyLicenceError(failure, LicenseManager.getState().errorKind);
  return null;
}

export function BuoyPreviewTools() {
  const { isLicensed } = useProAccess();
  const accountOnly = !__DEV__ && !isLicensed;
  const failure = useSyncExternalStore(subscribeLicence, licenceFailure, licenceFailure);
  return (
    <>
      {/* A failed licence is reported and the watcher is dropped; a different failure recovers it and is reported again. */}
      <ReportingBoundary name="buoy.licence" resetKey={failure}>
        <LicenceWatch failure={failure} />
      </ReportingBoundary>
      <FloatingDevTools
        apps={apps}
        licenseKey={process.env.EXPO_PUBLIC_BUOY_KEY || undefined}
        signIn={!__DEV__}
        headless={accountOnly}
        zustandStores={stores}
        // A licensed preview build reaches Buoy Desktop on its own machine, so renders can be measured on a release bundle in a
        // simulator. The address is named: left to Buoy, it is the host the bundle came from, which for an update is Expo's.
        externalSync={BUOY_DESKTOP}
      />
      {accountOnly && <BuoyAccountControl />}
    </>
  );
}

const styles = StyleSheet.create({
  skinPicker: { gap: 8, padding: 16 },
  scrim: { ...StyleSheet.absoluteFill, justifyContent: 'center', alignItems: 'center', padding: 20, backgroundColor: 'rgba(0,0,0,0.65)' },
});
