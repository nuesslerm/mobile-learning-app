import { useSkinTheme } from '@lib/skin';
import { CompactHeader, CompactIconButton, DenseActionRow, PlacedInput, PlacedText, SearchPill, Sheet, SheetScroll, Switch } from '@lib/skin/ui';
import { Logger } from '@lib/logging';
import { useState } from 'react';
import { Image, Keyboard, StyleSheet, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import type { SavedProblemList } from '../../domain/library/library';
import { useLibrary } from '../../state/library/useLibrary';
import { useLeetCodePorts } from '../../state/ports';

export function SavedListSheets({ problemId, onClose }: { problemId: string; onClose: () => void }) {
  const { lists, actions } = useLibrary();
  const [query, setQuery] = useState('');
  const [creating, setCreating] = useState(false);
  const [saveFailed, setSaveFailed] = useState(false);
  const colors = useSkinTheme().compact;
  const { bottom } = useSafeAreaInsets();
  return (
    <>
      <Sheet open onOpenChange={(open) => { if (!open && !creating) onClose(); }} snapPoints={[95, 47]} accessible={false} testID="AlgorithmsAddToList" appearance={{ cornerRadius: 30, backdropOpacity: 0.42, surfaceStyle: { backgroundColor: colors.surface } }}>
        <CompactHeader title="Add to List" closeIcon="x" closeLabel="Close Add to List" onClose={onClose} />
        <SheetScroll tapsReachControls contentContainerStyle={styles.listContent}>
          <DenseActionRow label="New List" testID="AlgorithmsNewList" onPress={() => setCreating(true)}>
            <View style={styles.listLabel}>
              <View style={[styles.cover, { backgroundColor: colors.raised }]}><PlacedText style={{ color: colors.foreground, fontSize: 28 }}>+</PlacedText></View>
              <PlacedText style={{ color: colors.foreground, fontSize: 16 }}>New List</PlacedText>
            </View>
          </DenseActionRow>
          <PlacedText style={[styles.section, { color: colors.foreground }]}>My Lists</PlacedText>
          {lists.filter((list) => list.name.toLowerCase().includes(query.trim().toLowerCase())).map((list) => {
            const member = list.problemIds.includes(problemId);
            return (
              <DenseActionRow key={list.id} label={member ? `${list.name}, already in the list` : list.name} testID={`AlgorithmsSavedList-${list.id}`}
                onPress={() => { if (!member) void actions.save(list.id, problemId).then((saved) => { if (saved) onClose(); else setSaveFailed(true); }); }}>
                <View style={styles.listLabel}>
                  {list.coverUri ? <Image source={{ uri: list.coverUri }} style={styles.cover} /> :
                    <View style={[styles.cover, { backgroundColor: '#f2f2f7' }]}><PlacedText style={{ fontSize: 23 }}>{list.id === 'favorite' ? '⭐' : '🗒️'}</PlacedText></View>}
                  <View style={{ flex: 1, gap: 3 }}>
                    <PlacedText numberOfLines={1} style={{ color: colors.foreground, fontSize: 16 }}>{list.name}</PlacedText>
                    {member && <PlacedText style={{ color: colors.muted, fontSize: 13 }}>Already in the list</PlacedText>}
                  </View>
                </View>
              </DenseActionRow>
            );
          })}
        </SheetScroll>
        <View style={{ paddingHorizontal: 16, paddingBottom: Math.max(bottom, 12) }}>
          {saveFailed && <PlacedText style={{ color: colors.red }}>Couldn’t add the problem. Try again.</PlacedText>}
          <SearchPill value={query} onChangeText={setQuery} onSubmit={Keyboard.dismiss} testID="AlgorithmsSavedListSearch" />
        </View>
      </Sheet>
      {creating && <NewListSheet onClose={() => setCreating(false)} create={(values) => actions.create(values)} />}
    </>
  );
}

function NewListSheet({ onClose, create }: { onClose: () => void; create: (values: Omit<SavedProblemList, 'id' | 'problemIds'>) => Promise<boolean> }) {
  const { libraryCover } = useLeetCodePorts();
  const colors = useSkinTheme().compact;
  const formSurface = colors.background === '#000' ? '#111113' : colors.surface;
  const [name, setName] = useState('');
  const [description, setDescription] = useState('');
  const [isPrivate, setPrivate] = useState(false);
  const [coverUri, setCover] = useState<string>();
  const [saving, setSaving] = useState(false);
  const [coverError, setCoverError] = useState(false);
  const [saveError, setSaveError] = useState(false);
  const chooseCover = async () => {
    try {
      setCoverError(false);
      const uri = await libraryCover.pick();
      if (uri) setCover(uri);
    } catch (error) {
      Logger.withError(error).error('leetcode.library.cover_failed');
      setCoverError(true);
    }
  };
  const submit = () => {
    if (!name.trim() || saving) return;
    setSaving(true);
    setSaveError(false);
    void create({ name: name.trim(), description: description.trim(), private: isPrivate, coverUri }).then((saved) => {
      if (saved) onClose();
      else { setSaving(false); setSaveError(true); }
    });
  };
  return (
    <Sheet open onOpenChange={(open) => { if (!open) onClose(); }} snapPoints={[95]} accessible={false} testID="AlgorithmsCreateList" appearance={{ cornerRadius: 30, handleStyle: { opacity: 0 }, backdropOpacity: 0.5, surfaceStyle: { backgroundColor: formSurface }, glass: { overlay: formSurface } }}>
      <CompactHeader title="New List" closeIcon="x" closeLabel="Close New List" onClose={onClose}
        trailing={<CompactIconButton icon="check" label="Create list" testID="AlgorithmsConfirmNewList" onPress={submit} disabled={!name.trim() || saving} />} />
      <SheetScroll contentContainerStyle={styles.form} tapsReachControls>
        <View style={[styles.largeCover, { backgroundColor: colors.background === '#000' ? '#303034' : colors.raised }]}>
          {coverUri && <Image source={{ uri: coverUri }} style={StyleSheet.absoluteFill} />}
          <CompactIconButton icon="camera" label="Choose list cover" emphasis onPress={() => { void chooseCover(); }} />
        </View>
        {saveError && <PlacedText style={{ color: colors.red }}>Couldn’t create the list. Try again.</PlacedText>}
        {coverError && <PlacedText style={{ color: colors.red }}>Couldn’t open the image picker.</PlacedText>}
        <PlacedInput accessibilityLabel="List name" placeholder="Enter a list name" placeholderTextColor={colors.muted}
          testID="AlgorithmsListName" value={name} onChangeText={setName} style={[styles.input, { textAlign: 'center', color: colors.foreground, borderColor: colors.line }]} />
        <PlacedInput accessibilityLabel="List description" placeholder="Describe your list" placeholderTextColor={colors.muted}
          value={description} onChangeText={setDescription} style={[styles.input, { color: colors.foreground, borderColor: colors.line }]} />
        <View style={styles.privacy}>
          <PlacedText style={{ color: colors.foreground, fontSize: 15 }}>Set as Private</PlacedText>
          <Switch accessibilityLabel="Set as Private" value={isPrivate} onValueChange={setPrivate} />
        </View>
      </SheetScroll>
    </Sheet>
  );
}

const styles = StyleSheet.create({
  listContent: { paddingHorizontal: 16, paddingBottom: 16 },
  listLabel: { flexDirection: 'row', alignItems: 'center', gap: 12 },
  cover: { width: 46, height: 46, borderRadius: 7, justifyContent: 'center', alignItems: 'center' },
  section: { fontSize: 16, fontWeight: '600', marginTop: 14, marginBottom: 4 },
  form: { paddingHorizontal: 16, gap: 10 },
  largeCover: { width: 164, height: 164, alignSelf: 'center', alignItems: 'center', justifyContent: 'center', borderRadius: 4, marginBottom: 28, overflow: 'hidden' },
  input: { borderBottomWidth: StyleSheet.hairlineWidth, minHeight: 42, fontSize: 15 },
  privacy: { flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between' },
});
