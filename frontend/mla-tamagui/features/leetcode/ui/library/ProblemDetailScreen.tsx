import { useSkinTheme } from '@lib/skin';
import { CompactHeader, CompactIconButton, CompactTabs, FloatingBar, PlacedText } from '@lib/skin/ui';
import { backOrReplace, useRouteNavigation } from '../useRouteAction';
import { Link, useFocusEffect, type Href } from 'expo-router';
import { useCallback, useMemo, useState, useSyncExternalStore } from 'react';
import { Pressable, ScrollView, StyleSheet, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import { useLibrary } from '../../state/library/useLibrary';
import { useLeetCode } from '../../state/useCases';
import { NeetCodeLesson } from './NeetCodeLesson';
import { problemUrl, shareProblem } from './libraryShare';
import { routeOpened, usePrefetchEditor } from './prefetch';
import { ProblemDescription } from './ProblemDescription';

const subscribeNever = () => () => undefined;

const tabs = [
  { id: 'description', label: 'Description' },
  { id: 'lesson', label: 'NeetCode lesson' },
] as const;

export function ProblemDetailScreen({ id }: { id: string }) {
  const { leave, pushRoute } = useRouteNavigation();
  const colors = useSkinTheme().compact;
  const { top, bottom } = useSafeAreaInsets();
  const { libraryContent } = useLeetCode();
  // The export holds one template page for every id: hydrate as that page, then look the problem up.
  const hydrated = useSyncExternalStore(subscribeNever, () => true, () => false);
  const problem = hydrated ? libraryContent.problem(id) : undefined;
  const { lists, actions } = useLibrary();
  const favorited = lists.some((list) => list.id === 'favorite' && list.problemIds.includes(id));
  const [tab, setTab] = useState<(typeof tabs)[number]['id']>('description');
  const [scrolled, setScrolled] = useState(false);
  const title = problem ? `${problem.leetcodeId}. ${problem.title}` : 'Problem';
  const study = hydrated ? libraryContent.studyPlan.find((entry) => entry.id === id) : undefined;
  const lesson = useMemo(() => tab === 'lesson' ? libraryContent.lesson(id) : undefined, [id, libraryContent, tab]);
  const hasProblem = Boolean(problem);
  useFocusEffect(useCallback(() => {
    if (hasProblem) void actions.openProblem(id);
  }, [actions, hasProblem, id]));
  const editorRoute = { pathname: '/leetcode/[id]', params: { id, lang: 'javascript' } } satisfies Href;
  usePrefetchEditor(hasProblem ? id : undefined);

  return <View testID="AlgorithmsProblemDetail" style={{ flex: 1, backgroundColor: colors.background, paddingTop: top }}>
    <CompactHeader title={scrolled ? title : undefined} closeIcon="chevron-down" closeLabel="Close problem"
      onClose={() => leave(() => backOrReplace('/'))} trailing={problem && <View style={styles.headerActions}>
        <CompactIconButton icon="star" label={favorited ? 'Remove favorite' : 'Add favorite'} testID="ProblemFavorite"
          tone={favorited ? 'warning' : undefined} filled={favorited} onPress={() => { void actions.favorite(id); }} />
        <CompactIconButton icon="share" label="Share problem" testID="ProblemShare" onPress={() => { void shareProblem(id, title); }} />
      </View>} />
    {problem && study && <CompactTabs items={tabs} value={tab} onChange={(next) => { setScrolled(false); setTab(next === 'lesson' ? 'lesson' : 'description'); }} testID="ProblemTab" />}
    {tab === 'lesson' && lesson ? <NeetCodeLesson title={problem?.title ?? title} lesson={lesson} /> : <>
      <ScrollView testID="ProblemDescriptionContent" scrollEventThrottle={32}
        onScroll={({ nativeEvent }) => setScrolled(nativeEvent.contentOffset.y > 45)}
        contentContainerStyle={[styles.content, { paddingBottom: bottom + 89 }]}>
        <PlacedText accessibilityRole="header" style={[styles.title, { color: colors.foreground }]}>{title}</PlacedText>
        {problem ? <>
          {study && <Pressable accessibilityRole="button" testID="ProblemOpenLesson" onPress={() => setTab('lesson')}
            style={[styles.lessonLink, { backgroundColor: colors.surface }]}>
            <PlacedText style={{ color: colors.green, fontWeight: '600' }}>NeetCode 150 · {study.group}</PlacedText>
            <PlacedText style={{ color: colors.foreground }}>View lesson ›</PlacedText>
          </Pressable>}
          <ProblemDescription problem={problem} />
          <View style={[styles.sources, { borderColor: colors.line }]}>
            <Link href={problemUrl(id)} style={{ color: colors.green }}>Problem on LeetCode ↗</Link>
            <Link testID="ProblemCommunitySolutions" href={`${problemUrl(id)}solutions/`} style={{ color: colors.green }}>Community solutions on LeetCode ↗</Link>
            <Link href={`${problemUrl(id)}submissions/`} style={{ color: colors.green }}>My submissions on LeetCode ↗</Link>
          </View>
        </> : <PlacedText style={{ color: colors.muted }}>This problem is unavailable in the local collection.</PlacedText>}
      </ScrollView>
      {problem && <FloatingBar bottom={bottom + 7} style={{ justifyContent: 'flex-end' }}>
        <CompactIconButton icon="play" label="Open editor" testID="ProblemOpenEditor" emphasis filled
          onPress={() => { routeOpened('editor', id); pushRoute(editorRoute); }} />
      </FloatingBar>}
    </>}
  </View>;
}

const styles = StyleSheet.create({
  lessonLink: { marginBottom: 12, padding: 12, borderRadius: 12, flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', gap: 8, flexWrap: 'wrap' },
  headerActions: { flexDirection: 'row', gap: 2 },
  content: { paddingHorizontal: 18, paddingTop: 14 },
  title: { fontSize: 22, fontWeight: '600', marginBottom: 12 },
  sources: { gap: 16, marginTop: 24, paddingTop: 16, borderTopWidth: StyleSheet.hairlineWidth },
});
