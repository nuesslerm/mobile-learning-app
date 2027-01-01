import { BottomSheet } from '../layout/bottomSheet';
import type { SessionTabsSheetProps } from '@lib/skin';
import Check from 'lucide-react-native/dist/esm/icons/check.mjs';
import SquareTerminal from 'lucide-react-native/dist/esm/icons/square-terminal.mjs';
import X from 'lucide-react-native/dist/esm/icons/x.mjs';
import { Pressable, ScrollView, StyleSheet, Text, View } from 'react-native';
import { homePalettes, useOrcaScheme } from './compat';

export function SessionTabsSheet(props: SessionTabsSheetProps) {
  const scheme = useOrcaScheme();
  const colors = homePalettes[scheme];
  const title =
    props.sessions.length === 1 ? '1 tab' : props.sessions.length + ' tabs';
  return (
    props.visible && (
      <BottomSheet
        testID={props.testID}
        onClose={props.onClose}
        style={[
          styles.sheet,
          {
            backgroundColor: scheme === 'light' ? '#f5f5f5' : colors.bgPanel,
            paddingBottom: Math.max(16, props.bottomInset) + 16,
          },
        ]}
      >
        {(dismiss) => (
          <>
            <View
              style={[styles.handle, { backgroundColor: colors.textMuted }]}
            />
            <View style={styles.header}>
              <Text
                accessibilityRole="header"
                style={[styles.title, { color: colors.textPrimary }]}
              >
                {title}
              </Text>
              <Text
                numberOfLines={1}
                style={{ fontSize: 12, color: colors.textMuted }}
              >
                {props.workspace}
              </Text>
            </View>
            <ScrollView
              bounces={false}
              style={[styles.group, { backgroundColor: colors.bgGroup }]}
            >
              {props.sessions.map((tab, index) => (
                <View key={tab.id}>
                  {index > 0 && (
                    <View
                      style={[
                        styles.separator,
                        { backgroundColor: colors.borderSubtle },
                      ]}
                    />
                  )}
                  <View style={{flexDirection:"row", alignItems:"center"}}>
                  <Pressable
                    accessibilityRole="button"
                    accessibilityState={{ selected: tab.id === props.activeId }}
                    accessibilityLabel={tab.title}
                    onPress={() => dismiss(() => props.onSelect(tab.id))}
                    style={[styles.row,{flex:1}]}
                  >
                    <View
                      style={[
                        styles.icon,
                        { backgroundColor: colors.bgRaised },
                      ]}
                    >
                      <SquareTerminal size={17} color={colors.textSecondary} />
                    </View>
                    <Text
                      numberOfLines={1}
                      style={[styles.name, { color: colors.textPrimary }]}
                    >
                      {tab.title}
                    </Text>
                    {tab.id === props.activeId && (
                      <Check size={17} color={colors.accentBlue} />
                    )}
                  </Pressable>
                  {props.closeableIds?.includes(tab.id) && <Pressable accessibilityRole="button" accessibilityLabel={'Close ' + tab.title}
                    style={{padding:12}} onPress={() => props.onCloseTab?.(tab.id)}><X size={16} color={colors.textSecondary}/></Pressable>}
                  </View>
                </View>
              ))}
            </ScrollView>
            {props.error && (
              <Pressable
                accessibilityRole="button"
                onPress={props.onRetry}
                style={styles.retry}
              >
                <Text style={{ color: colors.textSecondary }}>
                  {props.error}
                </Text>
                <Text style={{ color: colors.accentBlue }}>Try again</Text>
              </Pressable>
            )}
          </>
        )}
      </BottomSheet>
    )
  );
}

const styles = StyleSheet.create({
  sheet: {
    maxHeight: '88%',
    borderTopLeftRadius: 24,
    borderTopRightRadius: 24,
    borderCurve: 'continuous',
    paddingHorizontal: 12,
    paddingTop: 8,
  },
  handle: {
    width: 36,
    height: 5,
    alignSelf: 'center',
    borderRadius: 99,
    opacity: 0.5,
    marginBottom: 12,
  },
  header: { height: 52, alignItems: 'center', justifyContent: 'center' },
  title: { fontSize: 16, fontWeight: '600' },
  group: { flexGrow: 0, borderRadius: 16, overflow: 'hidden' },
  row: {
    minHeight: 52,
    paddingHorizontal: 16,
    flexDirection: 'row',
    alignItems: 'center',
    gap: 12,
  },
  icon: {
    width: 34,
    height: 34,
    borderRadius: 10,
    alignItems: 'center',
    justifyContent: 'center',
  },
  name: { flex: 1, minWidth: 0, fontSize: 15, fontWeight: '600' },
  separator: { height: StyleSheet.hairlineWidth, marginLeft: 62 },
  retry: { padding: 12, alignItems: 'center' },
});
