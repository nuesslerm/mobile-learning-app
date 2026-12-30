import { dockBottomPadding, useSkinTheme } from '@lib/skin';
import { FloatingBar, FloatingSurface, Icon, MarqueeLabel, PlacedText, TabDock } from '@lib/skin/ui';
import type { useRouteNavigation } from '../useRouteAction';
import type { ReactNode } from 'react';
import { Image, Linking, Pressable, StyleSheet, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import { libraryArtwork } from './libraryArtwork';
import { useLibrary } from '../../state/library/useLibrary';
import { useLeetCodePorts } from '../../state/ports';
import { routeOpened, usePrefetchProblem } from './prefetch';

const tabs = [
  { label: 'Library', icon: 'book-open' },
  { label: 'Discuss', icon: 'message-square' },
  { label: 'Calendar', icon: 'calendar-days' },
  { label: 'You', icon: 'user' },
  { label: 'Search', icon: 'search' },
] as const;

export function LibraryDock({ pushRoute, onLibrary, onSearch }: { pushRoute: ReturnType<typeof useRouteNavigation>['pushRoute']; onLibrary: () => void; onSearch: () => void }) {
  const colors = useSkinTheme().compact;
  const { bottom } = useSafeAreaInsets();
  const { libraryContent } = useLeetCodePorts();
  const { lastOpened } = useLibrary();
  const resume = libraryContent.rows.find((row) => row.id === lastOpened);
  usePrefetchProblem(resume?.id);
  const dockBottom = dockBottomPadding(bottom);
  const discuss = <Icon name="message-square" size={16} color={colors.foreground} />;
  const glyphs: Record<string, ReactNode> = {
    You: <Image source={libraryArtwork.profile} style={styles.profile} />,
    Discuss: <View style={styles.discussion}>{discuss}<View style={[styles.bubble, { backgroundColor: colors.surface }]}>{discuss}</View></View>,
  };
  const items = tabs.map(({ label, icon }) => ({
    id: label, label, icon, testID: `AlgorithmsTab-${label}`, disabled: label === 'Calendar', glyph: glyphs[label],
  }));
  return <>
          {resume && <FloatingBar style={styles.bar} bottom={dockBottom + 74}>
            <Pressable accessibilityRole="button" accessibilityLabel={`Resume ${resume.title}`} testID="AlgorithmsResume" onPress={() => { routeOpened('description', resume.id); pushRoute(`/leetcode/${resume.id}/problem`); }} style={{ flex: 1 }}>
              <FloatingSurface style={styles.resume} tone="overlay">
                <Image source={libraryArtwork.resume} style={styles.resumeIcon} />
                <View style={{ flex: 1 }}>
                  <MarqueeLabel pauseMs={3200} label={`${resume.number}. ${resume.title}`} textStyle={{ color: colors.foreground, fontSize: 16, fontWeight: '600' }} />
                  <PlacedText style={{ color: colors.muted, fontSize: 13 }}>Algorithms</PlacedText>
                </View>
                <Icon name="play" size={16} color={colors.foreground} filled />
              </FloatingSurface>
            </Pressable>
          </FloatingBar>}
          <TabDock testID="AlgorithmsTabBar" bottom={dockBottom} value="Library" items={items} onSelect={(id) => {
            if (id === 'Search') onSearch();
            else if (id === 'Discuss') void Linking.openURL('https://leetcode.com/discuss/');
            else if (id === 'You') pushRoute('/settings');
            else onLibrary();
          }} />
  </>;
}

const styles = StyleSheet.create({
  bar: { left: 21, right: 21 },
  profile: { width: 25, height: 25, borderRadius: 13 },
  discussion: { width: 25, height: 23, paddingTop: 1 },
  bubble: { position: 'absolute', left: 8, top: 5, borderRadius: 4 },
  resumeIcon: { height: 31, width: 31, borderRadius: 6 },
  resume: { minHeight: 48, borderRadius: 24, flexDirection: 'row', alignItems: 'center', gap: 10, paddingLeft: 14, paddingRight: 20 },
});
