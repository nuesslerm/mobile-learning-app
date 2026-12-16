import { GlassView, isGlassEffectAPIAvailable, isLiquidGlassAvailable } from 'expo-glass-effect';
import { Link } from 'expo-router';
import { type ComponentProps, type ReactNode } from 'react';
import { Platform, StyleSheet, View } from 'react-native';

const swiftUI =
  Platform.OS === 'ios'
    ? // eslint-disable-next-line @typescript-eslint/no-require-imports -- SwiftUI image API exists only on iOS
      (require('@expo/ui/swift-ui') as typeof import('@expo/ui/swift-ui'))
    : null;

export function renderShowcaseApprovalSymbol(symbol: string, size: number, color: string): ReactNode {
  if (!swiftUI) return undefined;
  return (
    <View style={styles.symbol}>
      <swiftUI.Host matchContents>
        <swiftUI.Image systemName={symbol as ComponentProps<typeof swiftUI.Image>['systemName']} size={size} color={color} />
      </swiftUI.Host>
      {symbol === 'shield' ? (
        <View style={styles.shieldFace}>
          <View style={styles.shieldMarks}>
            <View style={styles.shieldDot} />
            <View style={styles.shieldDot} />
          </View>
          <View style={styles.shieldDash} />
        </View>
      ) : null}
    </View>
  );
}

export function renderShowcaseExternalLink(href: string, label: string): ReactNode {
  return (
    <Link href={href as never} target="_blank" style={styles.link}>
      {label}
    </Link>
  );
}

export function wrapShowcasePickerGlass(button: ReactNode): ReactNode {
  const glass = Platform.OS === 'ios' && isLiquidGlassAvailable() && isGlassEffectAPIAvailable();
  if (!glass) return button;
  return (
    <GlassView style={styles.picker} glassEffectStyle="regular" isInteractive>
      {button}
    </GlassView>
  );
}

const styles = StyleSheet.create({
  picker: { borderRadius: 26 },
  link: { color: '#379AFF', fontSize: 15, lineHeight: 19 },
  symbol: { alignItems: 'center', justifyContent: 'center' },
  shieldFace: { position: 'absolute', top: 6, alignItems: 'center', gap: 2 },
  shieldMarks: { flexDirection: 'row', gap: 3 },
  shieldDot: { width: 2, height: 2, backgroundColor: '#F9F9FB' },
  shieldDash: { width: 4, height: 1, backgroundColor: '#F9F9FB' },
});
