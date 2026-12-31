import type { IconName } from '@lib/skin';
import { Icon, PlacedText } from '@lib/skin/ui';
import { Image, Pressable, StyleSheet, View } from 'react-native';
import Svg, { Circle, Path } from 'react-native-svg';
import type { Options, Setting } from '../domain/reading';
import codeIcon from './assets/CodeView.png';
import settingsIcon from './assets/Settings.png';
import columnsIcon from './assets/Columns.png';
import clockIcon from './assets/History.png';

const artwork: Partial<Record<IconName, number | string>> = {
  code: codeIcon,
  settings: settingsIcon,
  'book-open': columnsIcon,
  clock: clockIcon,
};

type Control = {
  badge?: number;
  disabled?: boolean;
  id: string;
  label: string;
  icon?: IconName;
  press: () => void;
  active?: boolean;
  menu?: 'code' | 'columns' | 'comments' | 'add';
};

export type QuickMenu = { menu: NonNullable<Control['menu']>; field?: Setting };
export type RailProps = {
  groups: Control[][];
  quick?: QuickMenu;
  show: (quick?: QuickMenu) => void;
  options: Options;
  counts: string[];
  change: (next: Options) => void;
  capture: (next: 'new' | 'fork' | 'continue') => void;
};

export function actionLabel({ badge, label }: Control) {
  return badge ? label + ', ' + badge + ' unread' : label;
}

export function Glyph({ icon, active, disabled, badge }: Control) {
  const source = icon && artwork[icon];
  const size = icon === 'clock' ? 22 : 24;
  return (
    <View pointerEvents="none" style={styles.button}>
      {source ? (
        <Image
          source={typeof source === 'string' ? { uri: source } : source}
          style={{ width: size, height: size }}
        />
      ) : icon === 'network' ? (
        <Svg width={22} height={22} viewBox="0 0 24 24" fill="none" stroke="#84e6d1" strokeWidth={2}>
          <Path d="M5 8v1a3 3 0 003 3h8a3 3 0 003-3V8M12 12v4" />
          <Circle cx={5} cy={5} r={3} />
          <Circle cx={19} cy={5} r={3} />
          <Circle cx={12} cy={19} r={3} />
        </Svg>
      ) : icon ? (
        <Icon
          name={icon}
          color={disabled ? '#657487' : active || icon === 'plus' ? '#84e6d1' : '#f1f5fc'}
          size={21}
        />
      ) : (
        <PlacedText style={styles.symbol}>?</PlacedText>
      )}
      {!!badge && <PlacedText style={styles.badge}>{badge}</PlacedText>}
    </View>
  );
}

export function Action(props: Control) {
  return (
    <Pressable
      testID={props.id}
      accessibilityRole="button"
      accessibilityLabel={actionLabel(props)}
      disabled={props.disabled}
      accessibilityState={{ selected: props.active, disabled: props.disabled }}
      onPress={props.press}
      style={({ pressed }) => [styles.button, pressed && styles.pressed]}
    >
      <Glyph {...props} />
    </Pressable>
  );
}

const styles = StyleSheet.create({
  badge: {
    position: 'absolute',
    right: 0,
    top: 0,
    borderRadius: 10,
    paddingHorizontal: 5,
    color: '#101520',
    backgroundColor: '#84e6d1',
    fontSize: 12,
    overflow: 'hidden',
  },
  button: {
    width: 44,
    height: 44,
    alignItems: 'center',
    justifyContent: 'center',
    borderRadius: 22,
  },
  pressed: { backgroundColor: '#ffffff20' },
  symbol: { color: '#f1f5fc', fontSize: 19, fontWeight: '600' },
});
