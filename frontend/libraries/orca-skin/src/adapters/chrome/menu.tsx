import { OrcaNavigatorHeader } from '../composites/native-header/OrcaNavigatorHeader';
import type { HeaderGroupItem, MenuConfirmNode, MenuNode, MenuPanelProps, ScreenHeaderSpec } from '@lib/skin';
import { useState } from 'react';
import { ActivityIndicator, Pressable, ScrollView, StyleSheet, Text, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import { homeSpacing } from '../appearance';
import { BottomSheet } from '../BottomSheet';
import { useChatPalette } from '../chatPalette';
import { Icon } from '../controls/Icon';

type Level = { title?: string; items: MenuNode[] };

/** Orca shows a menu as a sheet of rows: a submenu replaces the list, a confirmation asks in its place. */
export function MenuPanel(props: MenuPanelProps) {
  const colors = useChatPalette();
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
          {item.title ? <Text style={[styles.heading, { color: colors.textSecondary }]}>{item.title}</Text> : null}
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
      <Pressable key={item.testID} testID={item.testID} accessibilityRole="menuitem" accessibilityState={{ disabled }} aria-checked={checked} disabled={disabled} onPress={press} style={[styles.row, { opacity: disabled ? 0.4 : 1 }]}>
        {item.icon ? <Icon name={item.icon} size={18} tone={destructive ? 'danger' : 'default'} /> : null}
        <View style={styles.rowText}>
          <Text style={[styles.label, { color: destructive ? colors.statusRed : colors.textPrimary }]}>{item.label}</Text>
          {(item.kind === undefined || item.kind === 'action') && item.detail ? <Text style={[styles.detail, { color: colors.textSecondary }]}>{item.detail}</Text> : null}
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
      <Pressable testID={props.testID} accessibilityRole="button" accessibilityLabel={props.accessibilityLabel} aria-expanded={levels !== null} hitSlop={8} onPress={() => setLevels([{ items: props.items }])} style={[props.trigger ? undefined : { width: props.size, height: props.size }, styles.trigger, props.triggerStyle]}>
        {props.trigger ?? <Icon name={props.icon} size={20} />}
      </Pressable>
      {level ? (
        <BottomSheet onClose={close} onBack={levels.length > 1 || confirm ? () => (confirm ? setConfirm(null) : setLevels(levels.slice(0, -1))) : undefined} style={[styles.sheet, { backgroundColor: colors.sheetSurface }]}>
          {(dismiss) =>
            confirm ? (
              <View testID={`${confirm.testID}Card`} style={styles.confirm}>
                <Text style={[styles.label, { color: colors.textPrimary }]}>{confirm.title}</Text>
                <Text style={[styles.detail, { color: colors.textSecondary }]}>{confirm.message}</Text>
                <Pressable testID={`${confirm.testID}Confirm`} accessibilityRole="button" onPress={() => dismiss(() => { close(); confirm.onConfirm(); })} style={styles.row}>
                  <Text style={[styles.label, { color: colors.statusRed }]}>{confirm.confirmLabel}</Text>
                </Pressable>
              </View>
            ) : (
              <ScrollView accessibilityRole="menu" testID={`${props.testID}Content`}>
                {level.title ? <Text style={[styles.heading, { color: colors.textSecondary }]}>{level.title}</Text> : null}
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
  const colors = useChatPalette();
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
        <MenuPanel {...status.menu} icon={status.icon} testID={status.testID} size={32}
          trigger={<View style={styles.group}><Icon name={status.icon} size={18} /><Text style={{ color: colors.textSecondary }}>{status.label}</Text></View>} />
      ) : status ? (
        <Text testID={status.testID} style={{ color: colors.textSecondary }}>{status.label}</Text>
      ) : null}
      <View style={styles.rowText}>
        {spec.nativeTitle !== 'hidden' ? <>
        <Text accessibilityRole="header" numberOfLines={1} testID={`${spec.testID}Title`} style={[styles.title, { color: colors.textPrimary }]}>
          {spec.title}
        </Text>
        {spec.subtitle ? (
          <Text numberOfLines={1} testID={`${spec.testID}Subtitle`} style={[styles.detail, { color: colors.textSecondary }]}>
            {spec.subtitle}
          </Text>
        ) : null}
        </> : null}
      </View>
      {spec.busy ? <ActivityIndicator accessibilityLabel="Working" testID={`${spec.testID}-Busy`} /> : null}
      {groups.map((group, index) => (
        <View key={index} testID={`${spec.testID}Group${index}`} style={styles.group}>
          {group.map((item) =>
            'items' in item ? (
              <MenuPanel key={item.testID} testID={item.testID} accessibilityLabel={item.accessibilityLabel} icon={item.icon} items={item.items} size={32} trigger={item.label ? <Text style={{ color: colors.textPrimary }}>{item.label}</Text> : undefined} />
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
  if (placement === 'navigator') return <OrcaNavigatorHeader render={() => <HeaderBar {...spec} />} />;
  return <HeaderBar {...spec} />;
}

const styles = StyleSheet.create({
  trigger: { alignItems: 'center', justifyContent: 'center' },
  group: { flexDirection: 'row', alignItems: 'center', gap: homeSpacing.md },
  sheet: { borderTopLeftRadius: 22, borderTopRightRadius: 22, paddingTop: homeSpacing.md, paddingBottom: homeSpacing.lg, maxHeight: '80%' },
  section: { borderTopWidth: StyleSheet.hairlineWidth, paddingTop: homeSpacing.sm },
  heading: { fontSize: 13, paddingHorizontal: homeSpacing.lg, paddingVertical: homeSpacing.sm },
  row: { minHeight: 44, flexDirection: 'row', alignItems: 'center', gap: homeSpacing.md, paddingHorizontal: homeSpacing.lg },
  rowText: { flex: 1, minWidth: 0 },
  label: { fontSize: 16 },
  detail: { fontSize: 13 },
  title: { fontSize: 17, fontWeight: '600' },
  confirm: { gap: homeSpacing.sm, padding: homeSpacing.lg },
  bar: { flexDirection: 'row', alignItems: 'center', gap: homeSpacing.md, paddingHorizontal: homeSpacing.lg, paddingBottom: homeSpacing.sm, borderBottomWidth: StyleSheet.hairlineWidth },
});
