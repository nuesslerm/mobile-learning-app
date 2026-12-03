// Ported from `references/orca/mobile/src/home/tabs/MobileHomeTabBar.tsx` at
// `2c0cbbc279b61afe80a954fbf43de4f34ef2c32c` (Orca, MIT, Lovecast Inc.).
import type { LucideIcon } from 'lucide-react-native';
import BotIcon from 'lucide-react-native/dist/esm/icons/bot.mjs';
import CalendarClockIcon from 'lucide-react-native/dist/esm/icons/calendar-clock.mjs';
import GaugeIcon from 'lucide-react-native/dist/esm/icons/gauge.mjs';
import LayoutListIcon from 'lucide-react-native/dist/esm/icons/layout-list.mjs';
import SquareTerminalIcon from 'lucide-react-native/dist/esm/icons/square-terminal.mjs';
import { useState } from 'react';
import { Platform, Pressable, Text, View } from 'react-native';
import Animated, { Easing, Keyframe } from 'react-native-reanimated';
import type { HomeTabBarProps, HomeTabId } from '@lib/skin';

import { homePalettes, homeSpacing, useOrcaScheme } from './appearance';
import { useHomeTabBarStyles } from './homeTabBarStyles';
import { useReducedMotionEnabled } from './useReducedMotion';

/** The Orca home's glyphs. */
const TAB_ICONS: Record<HomeTabId, LucideIcon> = {
  feed: LayoutListIcon,
  bots: BotIcon,
  agents: SquareTerminalIcon,
  usage: GaugeIcon,
  automations: CalendarClockIcon,
};

/** Strong ease-out for things entering or reacting to a touch. */
const HOME_EASE_OUT = Easing.bezier(0.23, 1, 0.32, 1);

/** Android has no 'tabbar' role and crashes on mount; iOS keeps its tab-bar trait. */
function homeTabBarRole(os: typeof Platform.OS): 'tabbar' | 'tablist' {
  return os === 'ios' ? 'tabbar' : 'tablist';
}

export function HomeTabBar(props: HomeTabBarProps) {
  const styles = useHomeTabBarStyles();
  return (
    <View
      style={[styles.bar, { paddingBottom: Math.max(props.bottomInset, homeSpacing.sm) }]}
      accessibilityRole={homeTabBarRole(Platform.OS)}
    >
      {props.tabs.map((tab) => (
        <TabButton
          key={tab.id}
          id={tab.id}
          icon={TAB_ICONS[tab.id]}
          label={tab.label}
          selected={tab.id === props.active}
          badge={tab.badge ?? 0}
          onPress={() => props.onSelect(tab.id)}
        />
      ))}
    </View>
  );
}

function TabButton(props: {
  id: HomeTabId;
  icon: LucideIcon;
  label: string;
  selected: boolean;
  badge: number;
  onPress: () => void;
}) {
  const styles = useHomeTabBarStyles();
  const colors = homePalettes[useOrcaScheme()];
  const [pressed, setPressed] = useState(false);
  const Icon = props.icon;
  const tint = props.selected ? colors.textPrimary : colors.textMuted;
  return (
    <Pressable
      style={styles.tab}
      testID={`HomeTab-${props.id}`}
      accessibilityRole="tab"
      accessibilityLabel={props.badge > 0 ? `${props.label}, ${props.badge}` : props.label}
      accessibilityState={{ selected: props.selected }}
      aria-selected={props.selected}
      onPressIn={() => setPressed(true)}
      onPressOut={() => setPressed(false)}
      onPress={props.onPress}
    >
      {/* Press feedback on the glyph only, so the label never jitters. */}
      <Animated.View
        style={[
          styles.icon,
          {
            transform: [{ scale: pressed ? 0.88 : 1 }],
            transitionProperty: 'transform',
            transitionDuration: pressed ? 90 : 160,
            transitionTimingFunction: 'ease-out',
          },
        ]}
      >
        <Icon size={25} strokeWidth={props.selected ? 2.2 : 1.8} color={tint} />
        {props.badge > 0 ? <TabBadge count={props.badge} /> : null}
      </Animated.View>
      <Text style={[styles.label, { color: tint }]} numberOfLines={1}>
        {props.label}
      </Text>
    </Pressable>
  );
}

const BADGE_APPEAR = new Keyframe({
  0: { opacity: 0, transform: [{ scale: 0.6 }] },
  100: { opacity: 1, transform: [{ scale: 1 }], easing: HOME_EASE_OUT },
}).duration(140);
const BADGE_NUDGE = new Keyframe({
  0: { transform: [{ scale: 1 }] },
  47: { transform: [{ scale: 1.18 }], easing: HOME_EASE_OUT },
  100: { transform: [{ scale: 1 }], easing: HOME_EASE_OUT },
}).duration(300);

/** Pops in when it first appears, and nudges when the count changes so a new ask is noticed: each count is its own element. */
function TabBadge({ count }: { count: number }) {
  const styles = useHomeTabBarStyles();
  const reducedMotion = useReducedMotionEnabled() === true;
  return (
    <Animated.View entering={reducedMotion ? undefined : BADGE_APPEAR} style={styles.badge} pointerEvents="none">
      <Animated.View key={count} entering={reducedMotion ? undefined : BADGE_NUDGE}>
        <Text style={styles.badgeText}>{count > 99 ? '99+' : count}</Text>
      </Animated.View>
    </Animated.View>
  );
}
