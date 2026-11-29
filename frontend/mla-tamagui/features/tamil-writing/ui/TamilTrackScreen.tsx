import { Logger } from '@lib/logging';
import { useSkin, useSkinTheme } from '@lib/skin';
import { router } from 'expo-router';
import { useEffect, useMemo } from 'react';
import { Pressable, ScrollView, StyleSheet } from 'react-native';

import { isMastered } from '../domain/mastery';
import { getTrack } from '../domain/tracks';
import { useTamilProgressStore } from '../state/tamilProgressStore';

export type TamilTrackScreenProps = {
  trackId: string;
};

/**
 * One track laid out as tiles: the glyph large, its name under it, a tick when
 * every letter in it is mastered. Tap a tile to write it.
 */
export function TamilTrackScreen({ trackId }: TamilTrackScreenProps) {
  const skin = useSkin();
  const { colors } = useSkinTheme();
  const track = useMemo(() => getTrack(trackId), [trackId]);
  const mastery = useTamilProgressStore((state) => state.characters);

  const missing = !track;
  useEffect(() => {
    if (missing) Logger.info('tamil.track.not_found', { trackId });
  }, [missing, trackId]);

  if (!track) {
    return (
      <skin.Stack grow surface="base" testID="TamilTrackMissing">
        <skin.ScreenHeader glass title="Track not found" onBack={() => router.back()} testID="TamilTrackMissingHeader" />
        <skin.Stack padding="lg">
          <skin.Text variant="muted" testID="TamilTrackMissingText">
            No track with that id.
          </skin.Text>
        </skin.Stack>
      </skin.Stack>
    );
  }

  const isWord = track.kind === 'words';

  return (
    <skin.Stack grow surface="base" testID="TamilTrackScreen">
      <skin.ScreenHeader glass title={track.title} subtitle={track.subtitle} onBack={() => router.back()} testID="TamilTrackHeader" />
      <ScrollView style={styles.fill} testID="TamilTrackScroll">
        <skin.Row wrap paddingX="md" paddingY="md" gap="sm" testID="TamilTrackGrid">
          {track.subjects.map((subject) => {
            const done = subject.characterIds.length > 0 && subject.characterIds.every((id) => isMastered(mastery[id]?.mastery ?? 0));
            return (
              <Pressable
                key={subject.id}
                testID="TamilTrackTile"
                role="button"
                aria-label={`Write ${subject.glyph}`}
                style={isWord ? styles.wordTile : styles.letterTile}
                onPress={() => {
                  Logger.info('tamil.tracks.write', { trackId: track.id, subjectId: subject.id });
                  router.push(`/tamil/write/${subject.id}`);
                }}
              >
                <skin.Stack grow surface={done ? 'done' : 'group'} bordered radius="md" align="center" justify="center" gap="xs" paddingX="sm">
                  <skin.PlacedText
                    numberOfLines={1}
                    style={[isWord ? styles.wordGlyph : styles.letterGlyph, { color: colors.textPrimary }]}
                    testID="TamilTrackTileGlyph"
                  >
                    {subject.glyph}
                  </skin.PlacedText>
                  <skin.Text variant="small" tone="muted" numberOfLines={1} testID="TamilTrackTileLabel">
                    {subject.transliteration}
                  </skin.Text>
                  {done ? <skin.Badge label="✓" tone="success" testID="TamilTrackTileDone" /> : null}
                </skin.Stack>
              </Pressable>
            );
          })}
        </skin.Row>
      </ScrollView>
    </skin.Stack>
  );
}

const styles = StyleSheet.create({
  fill: { flex: 1 },
  letterTile: { width: 76, height: 96 },
  wordTile: { width: 160, height: 96 },
  letterGlyph: { fontSize: 34, lineHeight: 42 },
  wordGlyph: { fontSize: 26, lineHeight: 34 },
});
