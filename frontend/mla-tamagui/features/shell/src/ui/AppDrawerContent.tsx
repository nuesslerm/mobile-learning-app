import { SkinThemeBoundary, useSkinTheme, type IconName } from '@lib/skin';
import { Stack } from '@lib/skin/layout';
import { GlassFill, Icon, PlacedText, Text } from '@lib/skin/ui';
import {
  DrawerContentScrollView,
  useDrawerProgress,
  useDrawerStatus,
} from 'expo-router/drawer';
import { router, usePathname, type Href } from 'expo-router';
import { memo, useCallback, useRef } from 'react';
import { AccessibilityInfo, findNodeHandle, Keyboard, Platform, Pressable, StyleSheet, View } from 'react-native';
import Animated, { useAnimatedStyle } from 'react-native-reanimated';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import { useResolvedScheme } from './NativeChromeBridge';

export const DESTINATIONS = [
  { label: 'LeetCode Library', href: '/', icon: 'code', testID: 'DrawerItemHome' },
  {
    label: 'Design system',
    href: '/showcase',
    icon: 'palette',
    testID: 'DrawerItemShowcase',
  },
  {
    label: 'DS golden tests',
    href: '/ds-golden-tests',
    icon: 'image',
    testID: 'DrawerItemDsGoldenTests',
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

export function AppDrawerContent({ navigation }: { navigation: { closeDrawer(): void } }) {
  const pathname = usePathname();
  const open = useDrawerStatus() === 'open';
  const progress = useDrawerProgress();

  const dark = useResolvedScheme() === 'dark';
  const surfaceStyle = useAnimatedStyle(() => {
    const shade = Math.floor(14 + 4 * progress.value + 0.05);
    return { backgroundColor: `rgb(${shade}, ${shade}, ${shade})` };
  });
  const returningFromSettings = useRef(false);
  const focusFrame = useRef<number | undefined>(undefined);
  const viewingSettings = pathname === '/settings' || pathname.startsWith('/settings/');

  const dismissKeyboard = useCallback((drawer: React.ComponentRef<typeof View> | null) => {
    if (drawer) Keyboard.dismiss();
  }, []);
  const focusAccountOnReturn = useCallback((button: React.ComponentRef<typeof Pressable> | null) => {
    if (focusFrame.current !== undefined) cancelAnimationFrame(focusFrame.current);
    focusFrame.current = undefined;
    if (!button || !returningFromSettings.current) return;
    focusFrame.current = requestAnimationFrame(() => {
      focusFrame.current = undefined;
      returningFromSettings.current = false;
      if (Platform.OS === 'web') {
        (button as unknown as HTMLElement).focus();
        return;
      }
      const node = findNodeHandle(button);
      if (node != null) AccessibilityInfo.setAccessibilityFocus(node);
    });
  }, []);

  const goTo = useCallback((href: string, alreadyThere: boolean) => {
    navigation.closeDrawer();
    if (alreadyThere) return;
    if (href === '/settings') router.push({ pathname: '/settings', params: { entry: 'sidebar' } });
    else router.replace(href as Href);
  }, [navigation]);
  const codingAgentActive = pathname === '/coding-agent';
  const openCodingAgent = useCallback(() => goTo('/coding-agent', codingAgentActive), [codingAgentActive, goTo]);
  const openAccount = useCallback(() => {
    returningFromSettings.current = true;
    router.push('/settings');
  }, []);

  return (
    <SkinThemeBoundary>
      <View ref={open ? dismissKeyboard : undefined} style={styles.fill} testID="AppDrawer" aria-hidden={!open}>
        <View pointerEvents="none" style={StyleSheet.absoluteFill}>
          <Stack fill surface="base" />
        </View>
        {dark && Platform.OS === 'ios' && (
          <Animated.View pointerEvents="none" style={[StyleSheet.absoluteFill, surfaceStyle]} />
        )}
        <DrawerContentScrollView style={styles.scroll}>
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
                alreadyThere={pathname === href}
                onSelect={goTo}
              />
            ))}
          </Stack>
        </DrawerContentScrollView>
        <DrawerFooter
          dark={dark}
          open={open}
          accountButton={open && !viewingSettings ? focusAccountOnReturn : null}
          onAccount={openAccount}
          onCodingAgent={openCodingAgent}
        />
      </View>
    </SkinThemeBoundary>
  );
}

const DrawerRow = memo(function DrawerRow({ href, icon, label, testID, open, selected, alreadyThere, onSelect }: { href: string; icon: IconName; label: string; testID: string; open: boolean; selected: boolean; alreadyThere: boolean; onSelect: (href: string, alreadyThere: boolean) => void }) {
  const { colors } = useSkinTheme();
  const selection = Platform.OS === 'web' ? { 'aria-current': selected ? ('page' as const) : undefined } : { 'aria-selected': selected };
  return (
    <Pressable
      {...selection}
      role="button"
      tabIndex={open ? 0 : -1}
      testID={testID}
      onPress={() => onSelect(href, alreadyThere)}
      style={(state) => {
        const hovered = 'hovered' in state && state.hovered === true;
        return [styles.row, { backgroundColor: state.pressed ? colors.fillStrong : selected || hovered ? colors.bgRaised : 'transparent' }];
      }}
    >
      <Icon name={icon} size={19} color={colors.textPrimary} />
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
  const footerBottom = Platform.OS === 'android' ? Math.max(28, bottom + 12) : Math.max(28, bottom - 5);
  return (
    <View testID="AppDrawerFooter" style={[styles.footer, { paddingBottom: footerBottom }]}>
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
