import { useSkinTheme } from '@lib/skin';
import { CompactHeader, CompactIconButton, CompactTabs, FloatingBar, Icon, PlacedText } from '@lib/skin/ui';
import { backOrReplace, useRouteNavigation } from '../useRouteAction';
import { Link, router, useFocusEffect } from 'expo-router';
import { useCallback, useMemo, useState, useSyncExternalStore } from 'react';
import { Platform, Pressable, ScrollView, StyleSheet, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import type { Blind75Problem } from '../../domain/models';
import { useLibrary } from '../../state/library/useLibrary';
import { useLeetCodePorts } from '../../state/ports';
import { NeetCodeLesson } from './NeetCodeLesson';
import { problemUrl, shareProblem } from './libraryShare';
import { ProblemInformationSheet, type ProblemInformation } from './ProblemInformationSheets';

const subscribeNever = () => () => undefined;

const tabs = [
  { id: 'description', label: 'Description' },
  { id: 'lesson', label: 'NeetCode lesson' },
] as const;

export function ProblemDetailScreen({ id }: { id: string }) {
  const { leave, pushRoute } = useRouteNavigation();
  const colors = useSkinTheme().compact;
  const { top, bottom } = useSafeAreaInsets();
  const { libraryContent } = useLeetCodePorts();
  // The export holds one template page for every id: hydrate as that page, then look the problem up.
  const hydrated = useSyncExternalStore(subscribeNever, () => true, () => false);
  const problem = hydrated ? libraryContent.problem(id) : undefined;
  const { lists, actions } = useLibrary();
  const favorited = lists.some((list) => list.id === 'favorite' && list.problemIds.includes(id));
  const [tab, setTab] = useState<(typeof tabs)[number]['id']>('description');
  const [information, setInformation] = useState<ProblemInformation>();
  const [scrolled, setScrolled] = useState(false);
  const title = problem ? `${problem.leetcodeId}. ${problem.title}` : 'Problem';
  const study = hydrated ? libraryContent.studyPlan.find((entry) => entry.id === id) : undefined;
  const lesson = useMemo(() => tab === 'lesson' ? libraryContent.lesson(id) : undefined, [id, libraryContent, tab]);
  const hasProblem = Boolean(problem);
  useFocusEffect(useCallback(() => {
    if (hasProblem) void actions.openProblem(id);
  }, [actions, hasProblem, id]));
  const editorRoute = useMemo(() => ({ pathname: '/leetcode/[id]' as const, params: { id, lang: 'javascript' } }), [id]);
  useFocusEffect(useCallback(() => {
    if (Platform.OS !== 'ios' || !hasProblem) return;
    const work = requestIdleCallback(() => router.prefetch(editorRoute));
    return () => cancelIdleCallback(work);
  }, [editorRoute, hasProblem]));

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
          <Description problem={problem} onInformation={setInformation} />
          <View style={[styles.sources, { borderColor: colors.line }]}>
            <Link href={problemUrl(id)} style={{ color: colors.green }}>Problem on LeetCode ↗</Link>
            <Link testID="ProblemCommunitySolutions" href={`${problemUrl(id)}solutions/`} style={{ color: colors.green }}>Community solutions on LeetCode ↗</Link>
            <Link href={`${problemUrl(id)}submissions/`} style={{ color: colors.green }}>My submissions on LeetCode ↗</Link>
          </View>
        </> : <PlacedText style={{ color: colors.muted }}>This problem is unavailable in the local collection.</PlacedText>}
      </ScrollView>
      {problem && <FloatingBar bottom={bottom + 7} style={{ justifyContent: 'flex-end' }}>
        <CompactIconButton icon="play" label="Open editor" testID="ProblemOpenEditor" emphasis filled
          onPress={() => pushRoute(editorRoute)} />
      </FloatingBar>}
    </>}
    {information && problem && <ProblemInformationSheet kind={information} topics={problem.topics} hints={problem.hints} onClose={() => setInformation(undefined)} />}
  </View>;
}

function Description({ problem, onInformation }: { problem: Blind75Problem; onInformation: (value: ProblemInformation) => void }) {
  const colors = useSkinTheme().compact;
  const difficultyColor = problem.difficulty === 'easy' ? colors.green : problem.difficulty === 'medium' ? colors.gold : colors.red;
  const examples = problem.examples.split(/(```[\s\S]*?```)/).filter((part) => part.trim());
  return <>
    <View style={styles.chips}>
      <PlacedText style={[styles.chip, { color: difficultyColor, backgroundColor: `${difficultyColor}23` }]}>{problem.difficulty[0].toUpperCase() + problem.difficulty.slice(1)}</PlacedText>
      {([['topics', 'Topics', 'tag', problem.topics], ['hints', 'Hints', 'lightbulb', problem.hints]] as const).map(([kind, label, icon, entries]) => entries.length > 0 &&
        <Pressable key={kind} accessibilityRole="button" testID={`ProblemInfoOpen-${kind}`} onPress={() => onInformation(kind)}
          style={[styles.chipButton, { backgroundColor: colors.surface }]}>
          <Icon name={icon} size={12} color={colors.foreground} /><PlacedText style={{ color: colors.foreground, fontSize: 12 }}>{label}</PlacedText>
        </Pressable>)}
    </View>
    <PlacedText style={[styles.paragraph, { color: colors.foreground }]}>{problem.description}</PlacedText>
    {examples.map((part, index) => part.startsWith('```') ?
      <PlacedText key={index} selectable style={[styles.code, { color: colors.foreground, borderColor: colors.raised }]}>{part.slice(3, -3).trim()}</PlacedText> :
      <PlacedText key={index} style={[styles.exampleTitle, { color: colors.foreground }]}>{part.trim().replaceAll('**', '')}</PlacedText>)}
    {!!problem.constraints && <>
      <PlacedText style={[styles.exampleTitle, { color: colors.foreground }]}>Constraints</PlacedText>
      <PlacedText style={[styles.paragraph, { color: colors.foreground }]}>{problem.constraints.replace(/^- /gm, '•  ')}</PlacedText>
    </>}
  </>;
}

const styles = StyleSheet.create({
  lessonLink: { marginBottom: 12, padding: 12, borderRadius: 12, flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', gap: 8, flexWrap: 'wrap' },
  headerActions: { flexDirection: 'row', gap: 2 },
  content: { paddingHorizontal: 18, paddingTop: 14 },
  title: { fontSize: 22, fontWeight: '600', marginBottom: 12 },
  chips: { flexDirection: 'row', alignItems: 'center', gap: 6, flexWrap: 'wrap' },
  chip: { fontSize: 12, borderRadius: 12, overflow: 'hidden', paddingHorizontal: 8, paddingVertical: 4 },
  chipButton: { flexDirection: 'row', alignItems: 'center', gap: 4, borderRadius: 12, paddingHorizontal: 8, minHeight: 23 },
  paragraph: { fontSize: 16, lineHeight: 21, marginTop: 14 },
  exampleTitle: { fontSize: 15, fontWeight: '700', marginTop: 22, marginBottom: 8 },
  code: { fontFamily: 'monospace', fontSize: 13, lineHeight: 18, paddingLeft: 11, borderLeftWidth: 2 },
  sources: { gap: 16, marginTop: 24, paddingTop: 16, borderTopWidth: StyleSheet.hairlineWidth },
});
