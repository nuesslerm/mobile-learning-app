import { useCodingAgentPorts } from '../../state/ports';
import { type WorkspaceTabInputHandle } from '@lib/skin';
import { Button } from '@lib/skin/ui';
import {
  lazy,
  Suspense,
  useMemo,
  useSyncExternalStore,
  useRef,
  useState,
} from 'react';
import {
  Keyboard,
  Pressable,
  ScrollView,
  View,
} from 'react-native';
import type { Pairing } from '../../domain/mobile';
import type {
  WorkspaceLayout,
  WorkspaceTab,
  WorkspaceTabsPort,
} from '../../domain/workspaceTabs/tabs';
import { Logger } from '@lib/logging';

import { TerminalMedia } from './TerminalMedia';
import { createTerminalConnectionStore, type TerminalSnapshot } from '../../state/workspaceTabs/terminalConnectionStore';
import { TabControl, useTabColors } from './TabControls';
import { TabIcon, TabText as Text, TabInput as TextInput } from './tabParts';

const TerminalScreen = lazy(() => import('./TerminalScreen'));

const initialSize = { cols: 80, rows: 24, fontSize: 13 };

function terminalSize({ width, height }: { width: number; height: number }, fit: boolean) {
  const fontSize = fit ? Math.min(13, width / (80 * 0.61)) : 13;
  return height ? {
    fontSize,
    cols: Math.max(10, Math.floor(width / (fontSize * 0.61))),
    rows: Math.max(2, Math.floor(height / Math.ceil(fontSize * 1.29))),
  } : { ...initialSize, fontSize };
}

type Props = {
  api: WorkspaceTabsPort;
  pair: Pairing;
  layout: WorkspaceLayout;
  tab: WorkspaceTab;
};
export function TerminalTab({ api, pair, layout, tab }: Props) {
  const { terminalInputs } = useCodingAgentPorts();
  const dimensions = useRef(initialSize);
  const viewport = useRef({ width: 440, height: 0 });
  const [size, setSize] = useState(initialSize);
  const [command, setCommand] = useState('');
  const [fit, setFit] = useState(true);
  const previousFrame = useRef<Pick<TerminalSnapshot, 'output' | 'snapshot'>>({ output: '', snapshot: 0 });
  const stream = useMemo(() => createTerminalConnectionStore(api, pair, layout, tab, () => dimensions.current, previousFrame.current), [api, pair, layout, tab]);
  const currentFrame = useSyncExternalStore(stream.subscribe, stream.snapshot, stream.serverSnapshot);
  const { output, snapshot, ready, error } = currentFrame;
  previousFrame.current = { output, snapshot };
  const c = useTabColors();
  const input = useRef<WorkspaceTabInputHandle>(null);
  const [mediaError, setMediaError] = useState('');
  const [focused, setFocused] = useState(false);
  const pending = useRef('');
  function resize(nextViewport: typeof viewport.current, nextFit: boolean) {
    viewport.current = nextViewport;
    const sized = terminalSize(nextViewport, nextFit);
    dimensions.current = sized;
    setSize(sized);
    stream.current()?.resize(sized.cols, sized.rows);
  }
  function type(value: string) {
    const old = pending.current;
    let prefix = 0;
    while (
      prefix < old.length &&
      prefix < value.length &&
      old[prefix] === value[prefix]
    )
      prefix++;
    const bytes =
      '\x7f'.repeat(Array.from(old.slice(prefix)).length) + value.slice(prefix);
    if (bytes) stream.current()?.write(bytes);
    pending.current = value;
    setCommand(value);
  }
  function submit() {
    if (ready) {
      stream.current()?.write('\r');
      pending.current = '';
      setCommand('');
    }
  }

  return (
    <View style={{ flex: 1, backgroundColor: c.terminal.background }}>
      <View
        style={{ flex: 1 }}
        onLayout={(event) => {
          const { width, height } = event.nativeEvent.layout;
          if (width > 0 && height > 0) resize({ width, height }, fit);
        }}
      >
        <Suspense fallback={null}>
          <TerminalScreen
            output={output}
            snapshot={snapshot}
            cols={size.cols}
            rows={size.rows}
            fontSize={size.fontSize}
            theme={c.terminal}
            dom={{
              useExpoDOMWebView: false,
              scrollEnabled: false,
              style: { flex: 1, backgroundColor: c.terminal.background },
            }}
          />
        </Suspense>
      </View>
      {!!error && (
        <>
          <Text accessibilityRole="alert" style={{ color: 'white' }}>
            {error}
          </Text>
          <Button label="Reconnect" onPress={() => stream.reconnect()} />
        </>
      )}
      <View
        style={{
          backgroundColor: c.bg,
          paddingBottom: 8,
        }}
      >
        <ScrollView
          horizontal
          showsHorizontalScrollIndicator={false}
          keyboardShouldPersistTaps="always"
          style={{ flexGrow: 0, height: 46 }}
          contentContainerStyle={{
            paddingHorizontal: 8,
            gap: 8,
            alignItems: 'center',
          }}
        >
          <TabControl
            terminal
            label="Toggle keyboard"
            onPress={() =>
              focused ? Keyboard.dismiss() : input.current?.focus()
            }
          >
            <TabIcon name="keyboard" size={17} color={c.ink} />
          </TabControl>
          <TabControl
            terminal
            label="Fit terminal to screen"
            onPress={() => { setFit(!fit); resize(viewport.current, !fit); }}
          >
            <TabIcon name="monitor" size={16} color={c.ink} />
          </TabControl>
          <TabControl
            terminal
            label="Paste"
            onPress={() =>
              void (terminalInputs ? terminalInputs.paste() : import('expo-clipboard').then((m) => m.getStringAsync()))
                .then((value) => {
                  setMediaError('');
                  if (value) stream.current()?.write(value);
                })
                .catch((e) => {
                  Logger.withError(e).warn('coding_agent.terminal_paste_failed');
                  setMediaError(e instanceof Error ? e.message : 'Could not paste clipboard text.');
                })
            }
          />
          {Object.entries({
            Esc: '\x1b',
            Tab: '\t',
            Enter: '\r',
            'Shift+Tab': '\x1b[Z',
            'Ctrl-C': '\x03',
            'Ctrl-D': '\x04',
            '↑': '\x1b[A',
            '↓': '\x1b[B',
            '←': '\x1b[D',
            '→': '\x1b[C',
          }).map(([label, bytes]) => (
            <TabControl
              terminal
              key={label}
              label={label}
              disabled={!ready}
              onPress={() => {
                if (label === 'Enter') submit();
                else {
                  stream.current()?.write(bytes);
                  if (label === 'Ctrl-C' || label === 'Ctrl-D') {
                    pending.current = '';
                    setCommand('');
                  }
                }
              }}
            />
          ))}
        </ScrollView>
        {!!mediaError && (
          <Text accessibilityRole="alert" style={{ color: c.ink }}>
            {mediaError}
          </Text>
        )}
        <View
          style={{
            flexDirection: 'row',
            gap: 8,
            alignItems: 'center',
            paddingHorizontal: 12,
            paddingTop: 8,
          }}
        >
          <Pressable
            accessible={false}
            disabled={!ready}
            onPress={() => input.current?.focus()}
            style={{
              flex: 1,
              flexDirection: 'row',
              alignItems: 'center',
              gap: 8,
              borderWidth: focused ? 2 : 1,
              borderColor: focused ? c.focus : c.border,
              borderRadius: 12,
              minHeight: 46,
              paddingHorizontal: 10,
            }}
          >
            <TabIcon name="keyboard" size={16} color={c.muted} />
            <View style={{ flex: 1 }}>
              <Text style={{ fontSize: 10, fontWeight: '600', color: c.muted }}>
                Live input
              </Text>
              <TextInput
                ref={input}
                accessibilityLabel="Terminal input"
                value={command}
                editable={ready}
                autoCapitalize="none"
                autoCorrect={false}
                spellCheck={false}
                keyboardType="ascii-capable"
                style={{
                  outlineStyle: 'solid',
                  outlineWidth: 0,
                  padding: 0,
                  fontSize: 14,
                  fontFamily: 'Menlo',
                  color: c.ink,
                }}
                placeholderTextColor={c.muted}
                placeholder={
                  ready
                    ? 'Tap to show keyboard'
                    : error
                      ? 'Terminal disconnected'
                      : 'Connecting…'
                }
                onFocus={() => setFocused(true)}
                onBlur={() => setFocused(false)}
                onChangeText={type}
                onSubmitEditing={submit}
                blurOnSubmit={false}
                submitBehavior="submit"
              />
            </View>
          </Pressable>
          <TerminalMedia
            inputs={terminalInputs}
            pair={pair}
            checkout={layout.checkout}
            api={api}
            editable={ready}
            insert={(value) => {
              setMediaError('');
              type(pending.current + value);
            }}
            notify={setMediaError}
          />
        </View>
      </View>
    </View>
  );
}
