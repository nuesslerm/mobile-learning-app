import { useSkinTheme, type IconName } from '@lib/skin';
import { Stack } from '@lib/skin/layout';
import { Button, Icon, IconButton, PlacedText, Separator, Text, TextField } from '@lib/skin/ui';
import { Pressable, View } from 'react-native';
import {
  BUILTIN_KEY_IDS,
  CUSTOM_KEY_LABEL_MAX,
  toolbarItemKey,
  type ToolbarItem,
} from '../domain';
import { Logger } from '@lib/logging';
import { useCallback, useRef, useState, type ComponentRef, type ReactNode } from 'react';
// gesture-handler's ScrollView, not react-native's: its ref resolves to a real
// RNScrollView with a working imperative `scrollTo`, which the auto-scroll in
// ReorderableList depends on.
import {
  GestureHandlerRootView,
  ScrollView,
} from 'react-native-gesture-handler';
import { useSharedValue } from 'react-native-reanimated';

import { BUILTIN_KEYS } from './editor/toolbarKeys';
import { useToolbarConfigStore } from '../state/toolbarConfigStore';

import { ReorderableList } from './ReorderableList';

const FILL = { flex: 1 };
const SCROLL_CONTENT = {
  paddingHorizontal: 16,
  paddingTop: 8,
  paddingBottom: 40,
};
const ROW_HEIGHT = 64;

/** Icon or monospace glyph preview of a key, in a fixed-size box. */
function KeyPreview({ icon, label }: { icon?: IconName; label?: string }) {
  const { colors } = useSkinTheme();
  return (
    <View testID="ToolbarKeyPreview" style={{ width: 36, height: 36, alignItems: 'center', justifyContent: 'center', borderRadius: 7, backgroundColor: colors.bgRaised }}>
      {icon ? (
        <Icon name={icon} size={20} />
      ) : (
        <Text variant="code">{label}</Text>
      )}
    </View>
  );
}

function describe(item: ToolbarItem): {
  name: string;
  icon?: IconName;
  label?: string;
} {
  if (item.kind === 'builtin') {
    const def = BUILTIN_KEYS[item.id];
    return { name: def.name, icon: def.icon, label: def.label };
  }
  return { name: `Inserts “${item.insert}”`, label: item.label };
}

function ConfigRow({ item, handle }: { item: ToolbarItem; handle: ReactNode }) {
  const { colors } = useSkinTheme();
  const removeKey = useToolbarConfigStore((s) => s.removeKey);
  const info = describe(item);

  return (
    <View testID="ToolbarConfigRow" style={[{  }, { flexDirection: 'row', height: 56, alignItems: 'center', gap: 7, paddingHorizontal: 13, borderRadius: 9, backgroundColor: colors.bgGroup }]}>
      <IconButton
        icon="circle-minus"
        variant="ghost"
        testID="ToolbarRemove"
        accessibilityLabel={`Remove ${info.name}`}
        tone="danger"
        onPress={() => {
          Logger.info('leetcode.toolbar.remove', {
            itemKey: toolbarItemKey(item),
            kind: item.kind,
          });
          removeKey(toolbarItemKey(item));
        }}
      />
      <KeyPreview icon={info.icon} label={info.label} />
      <Text grow numberOfLines={1} testID="ToolbarConfigRowName">
        {info.name}
      </Text>
      {handle}
    </View>
  );
}

function AddCommandSection() {
  const { colors } = useSkinTheme();
  const items = useToolbarConfigStore((s) => s.items);
  const addBuiltin = useToolbarConfigStore((s) => s.addBuiltin);
  const available = BUILTIN_KEY_IDS.filter(
    (id) => !items.some((it) => it.kind === 'builtin' && it.id === id)
  );

  if (available.length === 0) return null;

  return (
    <Stack marginTop="lg" testID="ToolbarAddSection">
      <PlacedText style={{ fontSize: 13, color: colors.textSecondary, marginBottom: 7, paddingHorizontal: 2 }}>
        Add command
      </PlacedText>
      <View style={[{  }, { backgroundColor: colors.bgGroup, borderRadius: 9, overflow: 'hidden' }]}>
        {available.map((id, index) => {
          const def = BUILTIN_KEYS[id];
          return (
            <Stack key={id}>
              {index > 0 ? <Separator /> : null}
              <Pressable testID="ToolbarAdd" role="button" accessibilityLabel={`Add ${def.name}`} onPress={() => {
                                Logger.info('leetcode.toolbar.add_builtin', { id });
                                addBuiltin(id);
                              }} style={({ pressed }) => ({ flexDirection: 'row', alignItems: 'center', gap: 13, paddingHorizontal: 13, paddingVertical: 10, backgroundColor: pressed ? colors.translucentFill : undefined, cursor: 'pointer' })}>
                <Icon name="plus" size={20} tone="accent" />
                <KeyPreview icon={def.icon} label={def.label} />
                <Text grow>{def.name}</Text>
              </Pressable>
            </Stack>
          );
        })}
      </View>
    </Stack>
  );
}

function CreateCustomSection() {
  const { colors } = useSkinTheme();
  const addCustom = useToolbarConfigStore((s) => s.addCustom);
  const [label, setLabel] = useState('');
  const [insert, setInsert] = useState('');

  const canAdd = label.trim().length > 0 && insert.length > 0;

  return (
    <Stack marginTop="lg" testID="ToolbarCustomSection">
      <PlacedText style={{ fontSize: 13, color: colors.textSecondary, marginBottom: 7, paddingHorizontal: 2 }}>
        Create custom key
      </PlacedText>
      <Stack surface="group" radius="md" gap="md" padding="md">
        <TextField
          label="Key label (shown on the bar)"
          value={label}
          onChangeText={setLabel}
          placeholder="e.g. →"
          maxLength={CUSTOM_KEY_LABEL_MAX}
          testID="ToolbarLabelInput"
        />
        <TextField
          label="Text to insert"
          value={insert}
          onChangeText={setInsert}
          placeholder="e.g. self."
          testID="ToolbarInsertInput"
        />
        <Button label="Add custom key" size="regular"
          testID="ToolbarAddCustom"
          disabled={!canAdd}
          onPress={() => {
            if (!canAdd) return;
            addCustom({ label: label.trim(), insert });
            setLabel('');
            setInsert('');
          }} />
      </Stack>
    </Stack>
  );
}

export function ToolbarConfigScreen(): React.ReactElement {
  const { colors } = useSkinTheme();
  const items = useToolbarConfigStore((s) => s.items);
  const setItems = useToolbarConfigStore((s) => s.setItems);
  const resetToDefault = useToolbarConfigStore((s) => s.resetToDefault);

  const scrollViewRef = useRef<ComponentRef<typeof ScrollView>>(null);
  const scrollOffset = useSharedValue(0);

  const scrollToY = useCallback((y: number) => {
    scrollViewRef.current?.scrollTo({ y, animated: false });
  }, []);

  const handleScroll = useCallback(
    (y: number) => {
      scrollOffset.value = y;
    },
    [scrollOffset]
  );

  return (
    <GestureHandlerRootView style={FILL}>
      <Stack fill surface="base" testID="ToolbarConfigScreen">
        <ScrollView
          ref={scrollViewRef}
          testID="ToolbarScroll"
          onScroll={(e) => {
            handleScroll(e.nativeEvent.contentOffset.y);
          }}
          scrollEventThrottle={16}
          contentContainerStyle={SCROLL_CONTENT}
          keyboardShouldPersistTaps="handled"
        >
          <PlacedText style={{ fontSize: 13, color: colors.textSecondary, marginBottom: 7, paddingHorizontal: 2 }}>
            Long-press the handle to drag · tap − to remove
          </PlacedText>

          <ReorderableList
            data={items}
            keyExtractor={toolbarItemKey}
            rowHeight={ROW_HEIGHT}
            onReorder={setItems}
            scrollOffset={scrollOffset}
            scrollToY={scrollToY}
            renderItem={(item, handle) => (
              <ConfigRow item={item} handle={handle} />
            )}
          />

          <AddCommandSection />
          <CreateCustomSection />

          <Stack marginTop="lg">
            <Button
              label="Reset to default"
              emphasis="plain"
              tone="danger"
              size="regular"
              testID="ToolbarReset"
            onPress={() => {
              Logger.info('leetcode.toolbar.reset', {});
              resetToDefault();
            }}
            />
          </Stack>
        </ScrollView>
      </Stack>
    </GestureHandlerRootView>
  );
}
