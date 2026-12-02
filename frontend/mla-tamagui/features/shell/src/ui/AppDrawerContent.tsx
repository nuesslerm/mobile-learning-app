import { SkinThemeBoundary, useSkinTheme, type IconName } from '@lib/skin';
import { Stack } from '@lib/skin/layout';
import { GlassFill, Icon, PlacedText, Text } from '@lib/skin/ui';
import {
  DrawerContentScrollView,
  useDrawerProgress,
  useDrawerStatus,
  type DrawerContentComponentProps,
} from 'expo-router/drawer';
import { router, usePathname } from 'expo-router';
import { memo, useCallback, useEffect, useRef } from 'react';
import { AccessibilityInfo, findNodeHandle, Keyboard, Platform, Pressable, StyleSheet, View } from 'react-native';
import Animated, { useAnimatedStyle } from 'react-native-reanimated';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import { useResolvedScheme } from './NativeChromeBridge';

const DESTINATIONS = [
  { label: 'LeetCode Library', href: '/', icon: 'code', testID: 'DrawerItemHome' },
  {
    label: 'Design system',
    href: '/showcase',
    icon: 'palette',
    testID: 'DrawerItemShowcase',
  },
  {
    label: 'Coding agent',
    href: '/coding-agent',
    icon: 'bot',
    testID: 'DrawerItemCodingAgent',
  },
  {
    label: 'Tamil',
    href: '/tamil',
    icon: 'pen-line',
    testID: 'DrawerItemTamil',
  },
  {
    label: 'Settings',
    href: '/settings',
    icon: 'settings',
    testID: 'DrawerItemSettings',
  },
  {
    label: 'Dashboards',
    href: '/dashboards',
    icon: 'cpu',
    testID: 'DrawerItemDashboards',
  },
] as const satisfies readonly { label: string; href: string; icon: IconName; testID: string }[];

export function AppDrawerContent(props: DrawerContentComponentProps) {
  const pathname = usePathname();
  const open = useDrawerStatus() === 'open';
  const progress = useDrawerProgress();

  const dark = useResolvedScheme() === 'dark';
  const surfaceStyle = useAnimatedStyle(() => {
    const shade = Math.floor(14 + 4 * progress.value + 0.05);
    return { backgroundColor: `rgb(${shade}, ${shade}, ${shade})` };
  });
  const accountButton = useRef<React.ComponentRef<typeof Pressable>>(null);
  const returningFromSettings = useRef(false);
  const viewingSettings = pathname === '/settings' || pathname.startsWith('/settings/');

  useEffect(() => {
    if (open) Keyboard.dismiss();
  }, [open]);

  useEffect(() => {
    if (viewingSettings || !open || !returningFromSettings.current) return undefined;
    returningFromSettings.current = false;
    const frame = requestAnimationFrame(() => {
      const button = accountButton.current;
      if (Platform.OS === 'web') {
        (button as unknown as HTMLElement | null)?.focus();
        return;
      }
      const node = findNodeHandle(button);
      if (node != null) AccessibilityInfo.setAccessibilityFocus(node);
    });
    return () => cancelAnimationFrame(frame);
  }, [open, viewingSettings]);

  // The rows and the footer are memoised, and each navigation renders this component again: what a handler reads from the
  // latest render goes through a ref, so the handler is the same function and the rows that did not change are not drawn again.
  const latest = useRef({ pathname, navigation: props.navigation });
  useEffect(() => {
    latest.current = { pathname, navigation: props.navigation };
  });
  const goTo = useCallback((href: string) => {
    latest.current.navigation.closeDrawer();
    if (latest.current.pathname !== href) router.push(href);
  }, []);
  const openCodingAgent = useCallback(() => goTo('/coding-agent'), [goTo]);
  const openAccount = useCallback(() => {
    returningFromSettings.current = true;
    router.push('/settings');
  }, []);

  return (
    <SkinThemeBoundary>
      <View style={styles.fill} testID="AppDrawer" aria-hidden={!open}>
        <View pointerEvents="none" style={StyleSheet.absoluteFill}>
          <Stack fill surface="base" />
        </View>
        {dark && Platform.OS === 'ios' && (
          <Animated.View pointerEvents="none" style={[StyleSheet.absoluteFill, surfaceStyle]} />
        )}
        <DrawerContentScrollView {...props} style={styles.scroll}>
          <Stack paddingX="md" paddingTop="md" paddingBottom="xl">
            <Text variant="heading" testID="AppDrawerTitle">
              Learning workspace
            </Text>
          </Stack>
          <Stack gap="xs">
            {DESTINATIONS.map(({ href, icon, label, testID }) => (
              <DrawerRow
                key={href}
                href={href}
                icon={icon}
                label={label}
                testID={testID}
                open={open}
                selected={pathname === href || (href !== '/' && pathname.startsWith(`${href}/`))}
                onSelect={goTo}
              />
            ))}
          </Stack>
        </DrawerContentScrollView>
        <DrawerFooter
          dark={dark}
          open={open}
          accountButton={accountButton}
          onAccount={openAccount}
          onCodingAgent={openCodingAgent}
        />
      </View>
    </SkinThemeBoundary>
  );
}

const DrawerRow = memo(function DrawerRow({ href, icon, label, testID, open, selected, onSelect }: { href: string; icon: IconName; label: string; testID: string; open: boolean; selected: boolean; onSelect: (href: string) => void }) {
  const { colors } = useSkinTheme();
  const selection = Platform.OS === 'web' ? { 'aria-current': selected ? ('page' as const) : undefined } : { 'aria-selected': selected };
  return (
    <Pressable
      {...selection}
      role="button"
      tabIndex={open ? 0 : -1}
      testID={testID}
      onPress={() => onSelect(href)}
      style={(state) => {
        const hovered = 'hovered' in state && state.hovered === true;
        return [styles.row, { backgroundColor: state.pressed ? colors.translucentFill : selected || hovered ? colors.bgRaised : 'transparent' }];
      }}
    >
      <Icon name={icon} size={19} />
      <Text testID={`${testID}Label`}>{label}</Text>
    </Pressable>
  );
});

const DrawerFooter = memo(function DrawerFooter({
  dark,
  open,
  accountButton,
  onAccount,
  onCodingAgent,
}: {
  dark: boolean;
  open: boolean;
  accountButton: React.Ref<React.ComponentRef<typeof Pressable>>;
  onAccount: () => void;
  onCodingAgent: () => void;
}) {
  const { bottom } = useSafeAreaInsets();
  const { colors } = useSkinTheme();
  return (
    <View testID="AppDrawerFooter" style={[styles.footer, { paddingBottom: Math.max(28, bottom - 5) }]}>
      <Pressable
        ref={accountButton}
        testID="AppDrawerAccount"
        accessibilityRole="button"
        accessibilityLabel="Open account settings"
        tabIndex={open ? 0 : -1}
        onPress={onAccount}
        style={[styles.account, { backgroundColor: dark ? '#303036' : '#E7E7EB' }]}
      >
        {Platform.OS === 'ios' && <GlassFill />}
        <View style={[styles.avatar, { backgroundColor: colors.translucentFill }]}>
          <Icon name="user" size={18} />
        </View>
      </Pressable>
      <Pressable
        testID="AppDrawerCodingAgent"
        accessibilityRole="button"
        accessibilityLabel="Open Coding agent"
        tabIndex={open ? 0 : -1}
        onPress={onCodingAgent}
        style={[styles.shortcut, { backgroundColor: dark ? '#FAFAFA' : '#24242A' }]}
      >
        <Icon name="bot" size={16} color={dark ? '#222222' : '#FAFAFA'} />
        <PlacedText numberOfLines={1} style={{ color: dark ? '#222222' : '#FAFAFA', fontSize: 13 }}>
          Coding agent
        </PlacedText>
      </Pressable>
    </View>
  );
});

const styles = StyleSheet.create({
  fill: { flex: 1 },
  scroll: { flex: 1 },
  // 13, 48 and 16 are the design system's space 3, the row's height and its radius 6
  row: { flexDirection: 'row', alignItems: 'center', gap: 13, paddingHorizontal: 13, minHeight: 48, borderRadius: 16, cursor: 'pointer' },
  footer: { flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', paddingHorizontal: 28, paddingTop: 8 },
  avatar: { width: 34, height: 34, borderRadius: 17, alignItems: 'center', justifyContent: 'center' },
  account: { width: 48, height: 48, borderRadius: 24, overflow: 'hidden', alignItems: 'center', justifyContent: 'center' },
  shortcut: { width: 122, height: 48, borderRadius: 24, paddingHorizontal: 7, flexDirection: 'row', alignItems: 'center', justifyContent: 'center', gap: 6 },
});
