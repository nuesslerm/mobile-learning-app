import { useSkinTheme } from '@lib/skin';
import { Icon, PlacedText } from '@lib/skin/ui';
import { useState } from 'react';
import { Pressable, StyleSheet, View } from 'react-native';

import type { Blind75Problem } from '../../domain/models';
import { ProblemInformationSheet, type ProblemInformation } from './ProblemInformationSheets';

export function ProblemDescription({ problem }: { problem: Blind75Problem }) {
  const colors = useSkinTheme().compact;
  const [information, setInformation] = useState<ProblemInformation>();
  const difficultyColor = problem.difficulty === 'easy' ? colors.green : problem.difficulty === 'medium' ? colors.gold : colors.red;
  const examples = problem.examples.split(/(```[\s\S]*?```)/).filter((part) => part.trim());
  return <>
    <View style={styles.chips}>
      <PlacedText style={[styles.chip, { color: difficultyColor, backgroundColor: `${difficultyColor}23` }]}>{problem.difficulty[0].toUpperCase() + problem.difficulty.slice(1)}</PlacedText>
      {([['topics', 'Topics', 'tag', problem.topics], ['hints', 'Hints', 'lightbulb', problem.hints]] as const).map(([kind, label, icon, entries]) => entries.length > 0 &&
        <Pressable key={kind} accessibilityRole="button" testID={`ProblemInfoOpen-${kind}`} onPress={() => setInformation(kind)}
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
    {information && <ProblemInformationSheet kind={information} topics={problem.topics} hints={problem.hints} onClose={() => setInformation(undefined)} />}
  </>;
}

const styles = StyleSheet.create({
  chips: { flexDirection: 'row', alignItems: 'center', gap: 6, flexWrap: 'wrap' },
  chip: { fontSize: 12, borderRadius: 12, overflow: 'hidden', paddingHorizontal: 8, paddingVertical: 4 },
  chipButton: { flexDirection: 'row', alignItems: 'center', gap: 4, borderRadius: 12, paddingHorizontal: 8, minHeight: 23 },
  paragraph: { fontSize: 16, lineHeight: 21, marginTop: 14 },
  exampleTitle: { fontSize: 15, fontWeight: '700', marginTop: 22, marginBottom: 8 },
  code: { fontFamily: 'monospace', fontSize: 13, lineHeight: 18, paddingLeft: 11, borderLeftWidth: 2 },
});
