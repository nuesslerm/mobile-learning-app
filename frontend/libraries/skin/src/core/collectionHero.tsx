import { Pressable, StyleSheet, View } from 'react-native';

import type { CollectionHeroProps } from '../ports/Chrome';
import { useSkin } from './SkinContext';
import { useSkinTheme } from './SkinThemeContext';

/** The collection hero every skin starts from, built from the skin's own surface, icon, text and progress bar. */
export function CollectionHero({ artwork, title, meta = [], progress, action, compact, children, testID }: CollectionHeroProps) {
  const { FloatingSurface, Icon, PlacedText, ProgressBar } = useSkin();
  const colors = useSkinTheme().compact;
  return (
    <View testID={testID} style={[styles.hero, compact && styles.compact]}>
      <View style={[styles.artwork, { backgroundColor: colors.surface }]}>{artwork}</View>
      <PlacedText accessibilityRole="header" style={[styles.title, { color: colors.foreground }]}>{title}</PlacedText>
      {meta.map((line, index) => <PlacedText key={`${index}:${line}`} style={[styles.meta, { color: colors.muted }]}>{line}</PlacedText>)}
      {progress && (
        <View style={styles.progress}>
          <ProgressBar ratio={progress.done / Math.max(progress.total, 1)} testID={`${testID ?? 'CollectionHero'}Progress`} />
        </View>
      )}
      {children}
      {action && (
        <Pressable accessibilityRole="button" testID={action.testID} disabled={action.disabled} onPress={action.onPress}>
          <FloatingSurface style={styles.action}>
            <Icon name="play" size={16} color={colors.green} filled />
            <PlacedText style={[styles.actionLabel, { color: colors.green }]}>{action.label}</PlacedText>
          </FloatingSurface>
        </Pressable>
      )}
    </View>
  );
}

const styles = StyleSheet.create({
  hero: { alignItems: 'center', paddingTop: 9, paddingBottom: 14, gap: 4 },
  compact: { paddingTop: 5, paddingBottom: 5, gap: 3 },
  artwork: { width: 80, height: 80, borderRadius: 10, alignItems: 'center', justifyContent: 'center', marginBottom: 7, overflow: 'hidden' },
  title: { fontSize: 23, fontWeight: '600' },
  meta: { fontSize: 13 },
  progress: { width: 160, paddingTop: 4 },
  action: { minWidth: 176, minHeight: 48, borderRadius: 24, marginTop: 10, paddingHorizontal: 32, gap: 6, alignItems: 'center', justifyContent: 'center', flexDirection: 'row' },
  actionLabel: { fontSize: 16, fontWeight: '700' },
});
