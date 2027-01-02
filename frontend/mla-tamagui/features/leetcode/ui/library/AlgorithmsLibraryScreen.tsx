import { dockScrollPaddingBottom, useSkinTheme } from '@lib/skin';
import { useKeyboardFrame } from '@lib/keyboard';
import { Button, CollectionHero, CompactHeader, CompactIconButton, DenseActionRow, Icon, MenuPanel, PlacedText, SearchPill } from '@lib/skin/ui';
import { useRouteNavigation } from '../useRouteAction';
import { router, useNavigation, type Href } from 'expo-router';
import { useCallback, useMemo, useRef, useState, type ComponentRef } from 'react';
import { FlatList, Image, Keyboard, StyleSheet, View, type TextInput } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import { filterLibrary, type LibraryRow } from '../../domain/library/library';
import { useLeetCode } from '../../state/useCases';
import { collectionRows } from '../../domain/library/collections';
import { routeOpened, usePrefetchProblem } from './prefetch';
import { LibraryDock } from './LibraryDock';
import { libraryArtwork } from './libraryArtwork';
import { useLibrary } from '../../state/library/useLibrary';
import { shareProblem } from './libraryShare';
import { SavedListSheets } from './SavedListSheets';

const difficultyText = { easy: 'Easy', medium: 'Med.', hard: 'Hard' } as const;
const difficultyChoices = [['all', 'All'], ['easy', 'Easy'], ['medium', 'Medium'], ['hard', 'Hard']] as const;
const collectionArtwork = new Map([
  ['All Topics', libraryArtwork.allTopics],
  ['Depth-First Search', libraryArtwork.depthFirst],
  ['Dynamic Programming', libraryArtwork.dynamicProgramming],
]);

export function AlgorithmsLibraryScreen({ collection, focusSearch = false }: { collection: string; focusSearch?: boolean }) {
  const { leave, pushRoute } = useRouteNavigation();
  const colors = useSkinTheme().compact;
  const navigation = useNavigation();
  const { top, bottom } = useSafeAreaInsets();
  const { libraryContent } = useLeetCode();
  const [query, setQuery] = useState('');
  const [searching, setSearching] = useState(false);
  const keyboard = useKeyboardFrame();
  const [saving, setSaving] = useState<LibraryRow>();
  const searchRef = useRef<ComponentRef<typeof TextInput>>(null);
  const rows = useMemo(() => collectionRows(libraryContent, collection), [libraryContent, collection]);
  const [difficulty, setDifficulty] = useState<(typeof difficultyChoices)[number][0]>('all');
  const filtered = useMemo(() => filterLibrary(rows, query).filter((row) => difficulty === 'all' || row.difficulty === difficulty), [rows, query, difficulty]);
  usePrefetchProblem(query ? undefined : filtered[0]?.id);
  const { actions, savedCollections } = useLibrary();
  const saved = savedCollections?.includes(collection);
  const artwork = collectionArtwork.get(collection);
  const isTopic = collection === 'Depth-First Search' || collection === 'Dynamic Programming';
  const isAlgorithms = collection === 'Algorithms';
  const accent = isAlgorithms ? colors.gold : collection === 'Dynamic Programming' ? colors.green : '#ac84f3';
  const dismissKeyboard = () => {
    Keyboard.dismiss();
  };
  const openProblem = (id: string) => {
    dismissKeyboard();
    routeOpened('description', id);
    pushRoute(`/leetcode/${id}/problem`);
  };
  const bindSearchInput = useCallback((input: ComponentRef<typeof TextInput> | null) => {
    searchRef.current = input;
    if (focusSearch) input?.focus();
  }, [focusSearch]);
  const cancelSearch = () => {
    dismissKeyboard();
    setQuery('');
    setSearching(false);
  };
  const back = () => {
    if (router.canGoBack()) leave(() => router.back());
    else navigation.getParent()?.dispatch({ type: 'OPEN_DRAWER' });
  };

  return (
    <View testID="AlgorithmsLibrary" style={[styles.screen, { backgroundColor: colors.background, paddingTop: artwork ? Math.max(0, top - 12) : top }]}>
      {!searching && <CompactHeader onClose={back} closeIcon="chevron-left" trailing={
        <View style={styles.headerActions}>
        {isTopic && <CompactIconButton label={saved ? 'Unsave collection' : 'Save collection'} icon="star" filled={saved} onPress={() => { void actions.toggleCollection(collection); }} />}
        <MenuPanel icon="ellipsis" size={42} glassTrigger accessibilityLabel="Library actions" testID="AlgorithmsLibraryMenu"
          panelWidth={220} items={[
            { label: 'LeetCode settings', icon: 'sliders-horizontal', testID: 'AlgorithmsLeetCodeSettings', onPress: () => pushRoute('/leetcode/settings' as Href) },
            { label: 'Settings', icon: 'user', testID: 'AlgorithmsSettings', onPress: () => pushRoute('/settings') },
          ]} />
        </View>
      } />}
      <View style={styles.search}>
        <SearchPill inputRef={bindSearchInput} value={query} onChangeText={setQuery} onFocus={() => setSearching(true)} onSubmit={dismissKeyboard} onCancel={searching ? cancelSearch : undefined} testID="AlgorithmsSearch" />
      </View>
      <FlatList data={filtered} keyExtractor={(row) => row.id} initialNumToRender={9} windowSize={5}
        keyboardShouldPersistTaps="handled" keyboardDismissMode="on-drag" showsVerticalScrollIndicator={false}
        contentContainerStyle={[styles.content, { paddingBottom: dockScrollPaddingBottom(bottom) }]}
        renderItem={({ item }) => <LibraryProblemRow row={item} topic={collection === 'NeetCode 150' ? libraryContent.studyPlan.find((entry) => entry.id === item.id)?.group : undefined} onOpen={() => openProblem(item.id)} onSave={() => { dismissKeyboard(); setSaving(item); }} />}
        ListEmptyComponent={<PlacedText style={[styles.empty, { color: colors.muted }]}>No problems match your search.</PlacedText>}
        ListHeaderComponent={<>
        <CollectionHero compact={searching} title={collection}
          artwork={artwork ? <Image source={artwork} style={{ width: 80, height: 80, borderRadius: 10 }} /> : <Icon name="network" color={accent} size={43} />}
          meta={[collection === 'NeetCode 150' ? 'NeetCode' : 'LeetCode', `${rows.length} ${rows.length === 1 ? 'problem' : 'problems'}`]}
          action={{ label: 'Practice', testID: 'AlgorithmsPractice', disabled: !filtered.length, onPress: () => openProblem(filtered[0].id) }}>
          {!!query.trim() && <PlacedText style={[styles.searchCount, { color: colors.muted }]}>{filtered.length} {filtered.length === 1 ? 'match' : 'matches'}</PlacedText>}
        </CollectionHero>
        <View testID="AlgorithmsDifficulty" style={styles.difficulties}>
          {difficultyChoices.map(([value, label]) => (
            <Button key={value} label={label} shape="pill" selected={difficulty === value} testID={`AlgorithmsDifficulty-${value}`} onPress={() => setDifficulty(value)} />
          ))}
        </View>
        </>} />
      {!keyboard.visible && <LibraryDock pushRoute={pushRoute} onSearch={() => searchRef.current?.focus()} onLibrary={() => leave(() => router.dismissTo('/'))} />}
      {saving && <SavedListSheets problemId={saving.id} onClose={() => setSaving(undefined)} />}
    </View>
  );
}

function LibraryProblemRow({ row, topic, onOpen, onSave }: { row: LibraryRow; topic?: string; onOpen: () => void; onSave: () => void }) {
  const colors = useSkinTheme().compact;
  const tint = row.difficulty === 'easy' ? colors.green : row.difficulty === 'medium' ? colors.gold : colors.red;
  return (
    <DenseActionRow density="comfortable" label={`${row.number}. ${row.title}`} testID={`AlgorithmsProblem-${row.id}`} onPress={onOpen}
      trailing={
        <MenuPanel icon="ellipsis" size={34} accessibilityLabel={`Actions for ${row.title}`} testID={`AlgorithmsActions-${row.id}`}
          glass placement="overlap" panelWidth={246} panelRadius={30} items={[
            { label: 'Share', icon: 'share', testID: 'AlgorithmsShareProblem', afterDismiss: true, onPress: () => { void shareProblem(row.id, row.title); } },
            { label: 'Add to List', icon: 'star', testID: 'AlgorithmsAddProblemToList', onPress: onSave },
          ]} />
      }>
      <View style={styles.rowLine}>
        <PlacedText style={[styles.difficulty, { color: tint, backgroundColor: `${tint}23` }]}>{difficultyText[row.difficulty]}</PlacedText>
        <PlacedText numberOfLines={1} style={[styles.rowTitle, { color: colors.foreground }]}>{row.number}. {row.title}</PlacedText>
      </View>
      {topic && <PlacedText style={[styles.metadata, { color: colors.muted }]}>{topic}</PlacedText>}
    </DenseActionRow>
  );
}

const styles = StyleSheet.create({
  screen: { flex: 1 },
  headerActions: { flexDirection: 'row', alignItems: 'center', gap: 4 },
  search: { paddingHorizontal: 18, paddingVertical: 4 },
  content: { paddingHorizontal: 18 },
  difficulties: { flexDirection: 'row', flexWrap: 'wrap', gap: 8, paddingBottom: 10 },
  searchCount: { fontSize: 12, paddingTop: 8 },
  rowLine: { flexDirection: 'row', alignItems: 'center', gap: 9 },
  difficulty: { paddingHorizontal: 4, paddingVertical: 1, borderRadius: 3, minWidth: 38, textAlign: 'center', fontSize: 11, fontWeight: '700' },
  rowTitle: { flex: 1, fontSize: 15, fontWeight: '600' },
  metadata: { fontSize: 11, marginRight: 8 },
  empty: { textAlign: 'center', marginTop: 28 },

});
