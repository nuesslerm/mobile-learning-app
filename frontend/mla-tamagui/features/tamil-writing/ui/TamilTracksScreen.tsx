import { Logger } from '@lib/logging';
import { Row, Stack } from '@lib/skin/layout';
import { Badge, InsetGroup, ListItem, ScreenHeader, Text } from '@lib/skin/ui';
import { router } from 'expo-router';
import { useMemo } from 'react';
import { ScrollView, StyleSheet } from 'react-native';

import { isMastered } from '../domain/mastery';
import { TRACKS, type Track } from '../domain/tracks';
import { useTamilProgressStore } from '../state/tamilProgressStore';

import { MasteryBar } from './MasteryBar';

/**
 * The track list: what there is to write, and how far along each is.
 *
 * Letters and words sit side by side because that is how a learner moves --
 * a few vowels, then a word made of them, then back. Progress is read off the
 * same mastery ladder the lessons feed, so writing அ large here and tracing it
 * there count towards the same thing.
 */
export function TamilTracksScreen() {
  const mastery = useTamilProgressStore((state) => state.characters);

  const progress = useMemo(() => {
    const out = new Map<string, { done: number; total: number }>();
    for (const track of TRACKS) {
      let done = 0;
      for (const subject of track.subjects) {
        const ids = subject.characterIds;
        if (ids.length > 0 && ids.every((id) => isMastered(mastery[id]?.mastery ?? 0))) {
          done += 1;
        }
      }
      out.set(track.id, { done, total: track.subjects.length });
    }
    return out;
  }, [mastery]);

  const groups: { kind: Track['kind']; title: string; tracks: Track[] }[] = [
    { kind: 'letters', title: 'எழுத்துக்கள் · Letters', tracks: TRACKS.filter((t) => t.kind === 'letters') },
    { kind: 'words', title: 'சொற்கள் · Words', tracks: TRACKS.filter((t) => t.kind === 'words') },
  ];

  return (
    <Stack fill surface="base" testID="TamilTracksScreen">
      <ScreenHeader glass title="Write it large" subtitle="Pick a track" onBack={() => router.back()} testID="TamilTracksHeader" />
      <ScrollView style={styles.fill} testID="TamilTracksScroll">
        {groups.map((group) => (
          <Stack key={group.kind} marginTop="lg">
            <Text variant="heading" marginX="lg" marginBottom="sm" testID="TamilTracksSectionTitle">
              {group.title}
            </Text>
            <InsetGroup testID={`TamilTracks-${group.kind}`}>
              {group.tracks.map((track) => {
                const p = progress.get(track.id) ?? { done: 0, total: track.subjects.length };
                return (
                  <ListItem
                    key={track.id}
                    testID="TamilTrackRow"
                    variant="grouped"
                    showChevron
                    onPress={() => {
                      Logger.info('tamil.tracks.open', { trackId: track.id });
                      router.push(`/tamil/tracks/${track.id}`);
                    }}
                  >
                    <Row align="center" gap="md" fill>
                      <Stack fill gap={2}>
                        <Text variant="strong" testID="TamilTrackRowTitle">
                          {track.title}
                        </Text>
                        <Text variant="small" tone="muted" testID="TamilTrackRowSubtitle">
                          {track.subtitle}
                        </Text>
                        <MasteryBar ratio={p.total ? p.done / p.total : 0} testID="TamilTrackRowBar" />
                      </Stack>
                      <Badge label={`${p.done}/${p.total}`} tone={p.done === p.total ? 'success' : 'outline'} testID="TamilTrackRowCount" />
                    </Row>
                  </ListItem>
                );
              })}
            </InsetGroup>
          </Stack>
        ))}
      </ScrollView>
    </Stack>
  );
}

const styles = StyleSheet.create({ fill: { flex: 1 } });
