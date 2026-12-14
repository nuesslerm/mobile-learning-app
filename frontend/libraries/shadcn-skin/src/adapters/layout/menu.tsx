import type { HeaderGroupItem, MenuConfirmNode, MenuNode, MenuPanelProps, ScreenHeaderSpec } from '@lib/skin';
import { useState } from 'react';
import { ActivityIndicator, Pressable, ScrollView, StyleSheet, Text, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import { shadcnPalettes, useShadcnScheme } from '../theme/palette';
import { BottomSheet } from './bottomSheet';
import { NavigatorHeader } from './chrome';
import { Icon } from './layout';

type Level = { title?: string; items: MenuNode[] };

function useColors() {
  return shadcnPalettes[useShadcnScheme()];
}

/** A menu as a sheet of rows: a submenu replaces the list, a confirmation asks in its place. */
export function MenuPanel(props: MenuPanelProps) {
  const colors = useColors();
  const [levels, setLevels] = useState<Level[] | null>(null);
  const [confirm, setConfirm] = useState<MenuConfirmNode | null>(null);
  const close = () => {
    setLevels(null);
    setConfirm(null);
  };
  const level = levels?.[levels.length - 1];

  const row = (item: MenuNode, dismiss: (after?: () => void) => void) => {
    if (item.kind === 'section')
      return (
        <View key={item.testID} testID={item.testID} style={[styles.section, { borderTopColor: colors.borderSubtle }]}>
          {item.title ? <Text style={[styles.heading, { color: colors.textMuted }]}>{item.title}</Text> : null}
          {item.items.map((child) => row(child, dismiss))}
        </View>
      );
    const disabled = item.kind === undefined || item.kind === 'action' ? !!item.disabled : false;
    const destructive = item.kind !== 'confirm' && !!item.destructive;
    const press = () => {
      if (item.kind === 'submenu') return setLevels((open) => [...(open ?? []), { title: item.label, items: item.items }]);
      if (item.kind === 'confirm') return setConfirm(item);
      if (item.keepOpen) return item.onPress();
      dismiss(() => {
        close();
        item.onPress();
      });
    };
    const checked = (item.kind === undefined || item.kind === 'action') && item.checked;
    return (
      <Pressable key={item.testID} testID={item.testID} accessibilityRole="menuitem" accessibilityState={{ disabled }} aria-checked={checked} disabled={disabled} onPress={press} style={({ pressed }) => [styles.row, pressed && { backgroundColor: colors.translucentFill }]}>
        {item.icon ? <Icon name={item.icon} size={18} tone={destructive ? 'danger' : 'default'} /> : null}
        <View style={styles.rowText}>
          <Text style={[styles.label, { color: destructive ? colors.dangerText : colors.textPrimary }]}>{item.label}</Text>
          {(item.kind === undefined || item.kind === 'action') && item.detail ? <Text style={[styles.detail, { color: colors.textMuted }]}>{item.detail}</Text> : null}
        </View>
        {checked ? (
          <View testID={`${item.testID}Check`}>
            <Icon name="check" size={18} tone="accent" />
          </View>
        ) : null}
        {item.kind === 'submenu' ? <Icon name="chevron-right" size={18} tone="muted" /> : null}
      </Pressable>
    );
  };

  return (
    <>
      <Pressable testID={props.testID} accessibilityRole="button" accessibilityLabel={props.accessibilityLabel} aria-expanded={levels !== null} hitSlop={8} onPress={() => setLevels([{ items: props.items }])} style={[styles.trigger, { minWidth: props.size, minHeight: props.size }, props.triggerStyle]}>
        {props.trigger ?? <Icon name={props.icon} size={20} />}
      </Pressable>
      {level ? (
        <BottomSheet
          onClose={close}
          onBack={levels.length > 1 || confirm ? () => (confirm ? setConfirm(null) : setLevels(levels.slice(0, -1))) : undefined}
          style={[styles.sheet, { backgroundColor: colors.sheetSurface }]}
        >
          {(dismiss) =>
            confirm ? (
              <View testID={`${confirm.testID}Card`} style={styles.confirm}>
                <Text style={[styles.label, { color: colors.textPrimary }]}>{confirm.title}</Text>
                <Text style={[styles.detail, { color: colors.textMuted }]}>{confirm.message}</Text>
                <Pressable
                  testID={`${confirm.testID}Confirm`}
                  accessibilityRole="button"
                  onPress={() =>
                    dismiss(() => {
                      close();
                      confirm.onConfirm();
                    })
                  }
                  style={styles.row}
                >
                  <Text style={[styles.label, { color: colors.dangerText }]}>{confirm.confirmLabel}</Text>
                </Pressable>
              </View>
            ) : (
              <ScrollView accessibilityRole="menu" testID={`${props.testID}Content`}>
                {level.title ? <Text style={[styles.heading, { color: colors.textMuted }]}>{level.title}</Text> : null}
                {level.items.map((item) => row(item, dismiss))}
              </ScrollView>
            )
          }
        </BottomSheet>
      ) : null}
    </>
  );
}

function HeaderBar(spec: ScreenHeaderSpec) {
  const colors = useColors();
  const insets = useSafeAreaInsets();
  const status = spec.leadingStatus;
  const groups: HeaderGroupItem[][] = spec.groups ?? [[...(spec.actions ?? []), ...(spec.menu ? [spec.menu] : [])]];
  return (
    <View testID={spec.testID} style={[styles.bar, { paddingTop: insets.top, backgroundColor: colors.bgBase, borderBottomColor: colors.borderSubtle }]}>
      {spec.onBack ? (
        <Pressable accessibilityRole="button" accessibilityLabel={spec.backAccessibilityLabel ?? 'Back'} onPress={spec.onBack} hitSlop={8} testID={`${spec.testID}Back`}>
          <Icon name="chevron-left" size={22} />
        </Pressable>
      ) : null}
      {status?.menu ? (
        <MenuPanel
          {...status.menu}
          icon={status.icon}
          testID={status.testID}
          size={32}
          trigger={
            <View style={styles.group}>
              <Icon name={status.icon} size={18} />
              <Text style={{ color: colors.textMuted }}>{status.label}</Text>
            </View>
          }
        />
      ) : status ? (
        <Text testID={status.testID} style={{ color: colors.textMuted }}>
          {status.label}
        </Text>
      ) : null}
      <View style={styles.rowText}>
        {spec.nativeTitle !== 'hidden' ? (
          <>
            <Text accessibilityRole="header" numberOfLines={1} testID={`${spec.testID}Title`} style={[styles.title, { color: colors.textPrimary }]}>
              {spec.title}
            </Text>
            {spec.subtitle ? (
              <Text numberOfLines={1} testID={`${spec.testID}Subtitle`} style={[styles.detail, { color: colors.textMuted }]}>
                {spec.subtitle}
              </Text>
            ) : null}
          </>
        ) : null}
      </View>
      {spec.busy ? <ActivityIndicator accessibilityLabel="Working" testID={`${spec.testID}-Busy`} /> : null}
      {groups.map((group, index) => (
        <View key={index} testID={`${spec.testID}Group${index}`} style={styles.group}>
          {group.map((item) =>
            'items' in item ? (
              <MenuPanel
                key={item.testID}
                testID={item.testID}
                accessibilityLabel={item.accessibilityLabel}
                icon={item.icon}
                items={item.items}
                size={32}
                trigger={item.label ? <Text style={{ color: colors.accentStrong, fontSize: 15 }}>{item.label}</Text> : undefined}
              />
            ) : (
              <Pressable key={item.testID} testID={item.testID} accessibilityRole="button" accessibilityLabel={item.accessibilityLabel} onPress={item.onPress} hitSlop={8} style={styles.trigger}>
                <Icon name={item.icon} size={20} />
              </Pressable>
            )
          )}
        </View>
      ))}
    </View>
  );
}

export function MenuScreenHeader({ placement, ...spec }: ScreenHeaderSpec) {
  if (placement === 'navigator') return <NavigatorHeader render={() => <HeaderBar {...spec} />} />;
  return <HeaderBar {...spec} />;
}

const styles = StyleSheet.create({
  trigger: { alignItems: 'center', justifyContent: 'center' },
  group: { flexDirection: 'row', alignItems: 'center', gap: 12 },
  sheet: { borderTopLeftRadius: 14, borderTopRightRadius: 14, paddingTop: 12, paddingBottom: 16, maxHeight: '80%' },
  section: { borderTopWidth: StyleSheet.hairlineWidth, paddingTop: 8 },
  heading: { fontSize: 13, paddingHorizontal: 16, paddingVertical: 8 },
  row: { minHeight: 44, flexDirection: 'row', alignItems: 'center', gap: 12, paddingHorizontal: 16 },
  rowText: { flex: 1, minWidth: 0 },
  label: { fontSize: 16 },
  detail: { fontSize: 13 },
  title: { fontSize: 17, fontWeight: '600' },
  confirm: { gap: 8, padding: 16 },
  bar: { flexDirection: 'row', alignItems: 'center', gap: 12, paddingHorizontal: 16, paddingBottom: 8, borderBottomWidth: StyleSheet.hairlineWidth },
});
