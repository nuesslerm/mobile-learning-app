import { useSkinTheme } from '@lib/skin';
import { PlacedText, Sheet, SheetPager, SheetScroll } from '@lib/skin/ui';
import { useState } from 'react';
import { StyleSheet } from 'react-native';

export type ProblemInformation = 'topics' | 'hints';

export function ProblemInformationSheet({ kind, topics, hints, onClose }: {
  kind: ProblemInformation;
  topics: readonly string[];
  hints: readonly string[];
  onClose: () => void;
}) {
  const colors = useSkinTheme().compact;
  const [page, setPage] = useState(0);
  const title = kind === 'topics' ? 'Topics' : `Hint ${page + 1}`;
  return (
    <Sheet open onOpenChange={(open) => { if (!open) onClose(); }} snapPoints={[53]} accessible={false} handleLabel={`Dismiss ${title}`} dragsFromContent={!(kind === 'hints')} testID={`ProblemInfo-${kind}`} appearance={{ backdropOpacity: 0.52, cornerRadius: 30, bottomCornerRadius: 30, surfaceStyle: { backgroundColor: colors.surface }, floating: { horizontalInset: 7, bottomInset: 8 } }}>
      <PlacedText accessibilityRole="header" testID="ProblemInfoTitle" style={[styles.title, { color: colors.foreground }]}>{title}</PlacedText>
      {kind === 'hints' ? (
        <SheetPager page={page} onPageChange={setPage} pages={hints.map((hint, index) => ({
          id: String(index), label: `Hint ${index + 1}`,
          content: <PlacedText testID={`ProblemHint-${index + 1}`} style={[styles.hint, { color: colors.foreground }]}>{hint}</PlacedText>,
        }))} />
      ) : (
        <SheetScroll contentContainerStyle={styles.rows}>
          {topics.map((topic) => <PlacedText key={topic} style={[styles.topic, { color: colors.foreground }]}>{topic}</PlacedText>)}
        </SheetScroll>
      )}
    </Sheet>
  );
}

const styles = StyleSheet.create({
  title: { textAlign: 'center', fontSize: 16, fontWeight: '600', marginTop: 4, marginBottom: 14 },
  rows: { paddingHorizontal: 20, paddingBottom: 36 },
  topic: { fontSize: 15, paddingVertical: 12 },
  hint: { fontSize: 15, lineHeight: 19, paddingHorizontal: 10, paddingTop: 7 },
});
