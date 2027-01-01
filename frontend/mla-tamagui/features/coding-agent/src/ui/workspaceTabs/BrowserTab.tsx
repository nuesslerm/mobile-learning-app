import { type WorkspaceTabInputHandle } from '@lib/skin';
import { Button, Chip } from '@lib/skin/ui';
import { FullscreenControl } from './FullscreenControl';
import { useCallback, useMemo, useRef, useState, useSyncExternalStore, type ComponentRef } from 'react';
import { Platform, View } from 'react-native';
import { browserAddress } from '../../domain/workspaceTabs/browserAddress';
import { BrowserViewport } from './BrowserViewport';
import { usePageContextStore } from '../../state/pageContextStore';
import { summarizePageElement } from '../../domain/workspaceTabs/pageContext';
import { createBrowserConnectionStore } from '../../domain/workspaceTabs/browserConnectionStore';
import { useCodingAgent } from '../../state/useCases';
import { TabControl, useTabColors } from './TabControls';
import type { Pairing } from '../../domain/mobile';
import { TabIcon, TabText as Text, TabInput as TextInput } from './tabParts';
import type {
  WorkspaceLayout,
  WorkspaceTab,
} from '../../domain/workspaceTabs/tabs';

const initialViewport = { width: 390, height: 680 };

function browserSize(viewport: typeof initialViewport, mobile: boolean) {
  const scale = mobile ? 1 : 1280 / Math.max(viewport.width, 1);
  return {
    width: Math.round(viewport.width * scale),
    height: Math.min(4096, Math.round(viewport.height * scale)),
    mobile,
  };
}

type Props = {
  pair: Pairing;
  layout: WorkspaceLayout;
  tab: WorkspaceTab;
  color: string;
  fullscreen: boolean;
  toggleFullscreen: () => void;
};
export function BrowserTab({
  pair,
  layout,
  tab,
  color,
  fullscreen,
  toggleFullscreen,
}: Props) {
  const { run } = useCodingAgent();
  const [draftAddress, setDraftAddress] = useState<string | null>(null);
  const [controlsVisible, setControlsVisible] = useState(false);
  const hideControls = useRef<ReturnType<typeof setTimeout> | undefined>(
    undefined
  );
  const showControls = () => {
    clearTimeout(hideControls.current);
    setControlsVisible(true);
    hideControls.current = setTimeout(() => setControlsVisible(false), 3000);
  };
  const bindBrowser = useCallback((view: ComponentRef<typeof View> | null) => {
    if (!view) clearTimeout(hideControls.current);
  }, []);
  const c = useTabColors();
  const [mobile, setMobile] = useState(false);
  const [picking, setPicking] = useState(false);
  const picked = usePageContextStore((state) => state.element);
  const [viewport, setViewport] = useState(initialViewport);
  const keyboard = useRef<WorkspaceTabInputHandle>(null);
  const size = useRef(browserSize(initialViewport, false));
  const scale = mobile ? 1 : 1280 / Math.max(viewport.width, 1);
  const stream = useMemo(() => createBrowserConnectionStore({
    open: (events) => run({ kind: 'OpenBrowser', pair, layout, tab, ...events }),
    onTextFocus: Platform.OS === 'web' ? undefined : (editable) => {
      if (editable) keyboard.current?.focus();
      else keyboard.current?.blur();
    },
    pickImage: Platform.OS === 'web' ? undefined : () => run({ kind: 'PickImage' }),
    onElement: usePageContextStore.getState().selectElement,
  }, () => size.current), [run, pair, layout, tab]);
  const { uri, url, back, forward, error } = useSyncExternalStore(stream.subscribe, stream.snapshot, stream.serverSnapshot);

  function resize(nextViewport: typeof viewport, nextMobile: boolean) {
    size.current = browserSize(nextViewport, nextMobile);
    const { width, height } = size.current;
    stream.current()?.resize(width, height, nextMobile);
  }
  function changeMobile(next: boolean) {
    setMobile(next);
    if (mobile !== next) resize(viewport, next);
  }
  return (
    <View ref={bindBrowser} style={{ flex: 1 }}>
      {!fullscreen && (
        <View
          style={{
            flexDirection: 'row',
            alignItems: 'center',
            gap: 4,
            paddingHorizontal: 8,
            height: 34,
            borderBottomWidth: 1,
            borderColor: c.border,
            backgroundColor: c.bg,
          }}
        >
          <TabControl
            browser="tool"
            label="Back in browser"
            disabled={!back}
            onPress={() => stream.current()?.history(-1)}
          >
            <TabIcon name="chevron-left" size={15} color={color} />
          </TabControl>
          <TabControl
            browser="tool"
            label="Forward in browser"
            disabled={!forward}
            onPress={() => stream.current()?.history(1)}
          >
            <TabIcon name="chevron-right" size={15} color={color} />
          </TabControl>
          <TabControl
            browser="tool"
            label="Reload"
            onPress={() => stream.current()?.reload()}
          >
            <TabIcon name="refresh-cw" size={14} color={color} />
          </TabControl>
          <TextInput
            accessibilityLabel="Browser address"
            selectTextOnFocus
            style={{
              flex: 1,
              color,
              borderWidth: 1,
              borderColor: c.border,
              borderRadius: 12,
              paddingHorizontal: 9,
              paddingVertical: 2,
              fontSize: 14,
            }}
            placeholder="Enter URL"
            value={draftAddress ?? url}
            onChangeText={setDraftAddress}
            autoCapitalize="none"
            autoCorrect={false}
            keyboardType="url"
            returnKeyType="go"
            onFocus={() => setDraftAddress(url)}
            onBlur={() => setDraftAddress(null)}
            onSubmitEditing={(e) => {
              const raw = e.nativeEvent.text.trim();
              if (raw) stream.current()?.navigate(browserAddress(raw));
            }}
          />
          <TabControl
            browser="tool"
            label="Pick an element to add to the message"
            selected={picking}
            onPress={() => setPicking((on) => !on)}
          >
            <TabIcon name="hand" size={14} color={picking ? c.bg : color} />
          </TabControl>
          <TabControl
            browser="tool"
            label="Show web website view"
            selected={!mobile}
            onPress={() => changeMobile(false)}
          >
            <TabIcon name="monitor" size={14} color={!mobile ? c.bg : color} />
          </TabControl>
          <TabControl
            browser="tool"
            label="Show mobile website view"
            selected={mobile}
            onPress={() => changeMobile(true)}
          >
            <TabIcon name="smartphone" size={14} color={mobile ? c.bg : color} />
          </TabControl>
        </View>
      )}
      {picked && (
        <View style={{ flexDirection: 'row', paddingHorizontal: 8, paddingVertical: 4 }}>
          <Chip
            testID="PageContextChip"
            label={`${summarizePageElement(picked)}  ✕`}
            icon="hand"
            size="sm"
            onPress={usePageContextStore.getState().clear}
          />
        </View>
      )}
      <View style={{ flex: 1 }}>
        {Platform.OS !== 'web' && (
          <TextInput
            ref={keyboard}
            accessible={false}
            tabIndex={-1}
            value=""
            autoCorrect={false}
            autoCapitalize="none"
            caretHidden
            style={{ position: 'absolute', width: 1, height: 1, opacity: 0 }}
            onChangeText={(text) => {
              if (text) stream.current()?.text(text);
            }}
            onKeyPress={({ nativeEvent }) => {
              if (nativeEvent.key === 'Backspace')
                stream.current()?.key('Backspace');
            }}
            onSubmitEditing={() => stream.current()?.key('Enter')}
            submitBehavior="submit"
          />
        )}
        <BrowserViewport
          key={String(mobile)}
          onInteraction={showControls}
          uri={uri}
          viewport={viewport}
          onLayout={(next) => { setViewport(next); resize(next, mobile); }}
          click={(x, y, right) => {
            if (picking) {
              stream.current()?.inspect(x * scale, y * scale);
              setPicking(false);
              return;
            }
            stream.current()?.click(
              x * scale,
              y * scale,
              [],
              right ? 'right' : 'left'
            );
          }}
          wheel={(dx, dy) => stream.current()?.wheel(dx * scale, dy * scale)}
        />
        <FullscreenControl
          visible={controlsVisible}
          viewport={viewport}
          fullscreen={fullscreen}
          hold={() => clearTimeout(hideControls.current)}
          release={showControls}
          toggle={() => {
            toggleFullscreen();
            showControls();
          }}
        />
      </View>
      {!!error && (
        <>
          <Text accessibilityRole="alert" style={{ color, padding: 16 }}>
            {error}
          </Text>
          <Button label="Reconnect browser" onPress={() => stream.reconnect()} />
        </>
      )}
    </View>
  );
}
