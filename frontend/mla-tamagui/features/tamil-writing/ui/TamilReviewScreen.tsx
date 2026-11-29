import { Logger } from '@lib/logging';
import { useSkinTheme } from '@lib/skin';
import { Row, Stack } from '@lib/skin/layout';
import { Badge, Button, Card, CardContent, IconButton, PlacedText, ScreenHeader, Text } from '@lib/skin/ui';
import { router } from 'expo-router';
import { useCallback, useEffect, useMemo, useState } from 'react';
import { ScrollView, StyleSheet } from 'react-native';

import { TamilCourse } from '../domain/course';
import type { TamilCharacter } from '../domain/characters';
import {
  answer,
  counts,
  createDeck,
  currentCard,
  type ReviewDeck,
} from '../domain/reviewDeck';
import { getStrokeGuide } from '../domain/strokeGuide';
import { FIT_MESSAGES, describeFit, type CanvasSize, type Stroke } from '../domain/strokes';
import { useTamilProgressStore } from '../state/tamilProgressStore';

import { MasteryBar } from './MasteryBar';
import { TracingCanvas } from './TracingCanvas';

export type TamilReviewScreenProps = {
  /** Restrict the deck to one lesson. Omitted, it draws on the whole course. */
  lessonId?: string;
};

/**
 * Write the letter from its name, then say whether you got it.
 *
 * The prompt is the transliteration and the sound, never the letter: a card
 * that shows what you are meant to recall is not a card. The printed letter is
 * one tap away for when it will not come, and revealing it is not held against
 * the learner -- the pile they put it in is.
 *
 * Marking is the learner's own. Nothing here can tell a passable அ from a good
 * one, and pretending otherwise would teach the wrong thing; what the app does
 * is keep the two piles honest, and bring the missed letters round again
 * sooner than the rest.
 */
export function TamilReviewScreen({ lessonId }: TamilReviewScreenProps = {}) {
  const { colors } = useSkinTheme();
  const masteryMap = useTamilProgressStore((state) => state.masteryMap);
  const recordAttempt = useTamilProgressStore((state) => state.recordAttempt);

  const characters = useMemo<readonly TamilCharacter[]>(() => {
    if (!lessonId) return TamilCourse.getAllCharacters();
    return TamilCourse.getLessonCharacters(lessonId);
  }, [lessonId]);

  const byId = useMemo(() => {
    const map = new Map<string, TamilCharacter>();
    for (const character of characters) map.set(character.id, character);
    return map;
  }, [characters]);

  const [deck, setDeck] = useState<ReviewDeck>(() =>
    createDeck(
      characters.map((character) => character.id),
      masteryMap()
    )
  );
  const [strokes, setStrokes] = useState<readonly Stroke[]>([]);
  const [canvasSize, setCanvasSize] = useState<CanvasSize>({ width: 0, height: 0 });
  const [revealed, setRevealed] = useState(false);

  const cardId = currentCard(deck);
  const character = cardId ? byId.get(cardId) : undefined;
  const guide = character ? getStrokeGuide(character.id) : undefined;
  const tally = counts(deck);

  const fit = describeFit(strokes, canvasSize);

  const clear = useCallback(() => {
    setStrokes([]);
  }, []);

  const mark = useCallback(
    (outcome: 'got-it' | 'again') => {
      if (!character) return;
      Logger.info('tamil.review.mark', { characterId: character.id, outcome });
      recordAttempt(character.id, outcome);
      setDeck((current) => answer(current, outcome));
      setStrokes([]);
      setRevealed(false);
    },
    [character, recordAttempt]
  );

  // Answered cards are re-queued, never dropped: the deck is empty only for a lesson id with no letters.
  const empty = !character;
  useEffect(() => {
    if (empty) Logger.info('tamil.review.empty', { lessonId: lessonId ?? null });
  }, [empty, lessonId]);

  if (!character) {
    return (
      <Stack fill surface="base" testID="TamilReviewEmpty">
        <ScreenHeader
          glass
          title="Nothing to review"
          onBack={() => router.back()}
          testID="TamilReviewEmptyHeader"
        />
        <Stack padding="lg">
          <Text variant="muted" testID="TamilReviewEmptyText">
            This deck has no letters in it.
          </Text>
        </Stack>
      </Stack>
    );
  }

  const reviewed = tally.known + tally.learning;

  return (
    <Stack fill surface="base" testID="TamilReviewScreen">
      <ScreenHeader
        glass
        title="Write from memory"
        subtitle={lessonId ? 'This lesson' : 'Every letter'}
        onBack={() => router.back()}
        testID="TamilReviewHeader"
      />

      <ScrollView style={styles.fill} testID="TamilReviewScroll">
        <Stack paddingX="lg" paddingTop="md" paddingBottom={32} gap="md">
          <Row align="center" distribute="between" gap="sm">
            <Badge label={`${tally.known} GOT IT`} tone="success" testID="TamilReviewKnownCount" />
            <Badge label={`${tally.learning} AGAIN`} tone="warning" testID="TamilReviewLearningCount" />
            <Badge label={`${tally.unseen} TO GO`} tone="outline" testID="TamilReviewRemainingCount" />
          </Row>

          <MasteryBar
            ratio={characters.length > 0 ? reviewed / characters.length : 0}
            testID="TamilReviewBar"
          />

          <Card testID="TamilReviewPromptCard">
            <CardContent>
              <Stack gap="xs">
                <Text variant="muted">Write this letter</Text>
                <Text variant="title" testID="TamilReviewPrompt">
                  {character.transliteration}
                </Text>
                <Text variant="small" testID="TamilReviewSound">
                  {character.sound}
                </Text>
                {character.example ? (
                  <Text variant="small" testID="TamilReviewExample">
                    {revealed
                      ? `${character.example.word} · ${character.example.transliteration} · ${character.example.meaning}`
                      : `as in ${character.example.transliteration} — ${character.example.meaning}`}
                  </Text>
                ) : null}
              </Stack>
            </CardContent>
          </Card>

          <TracingCanvas
            glyph={character.glyph}
            strokes={strokes}
            onStroke={(stroke) => setStrokes((current) => [...current, stroke])}
            onSizeChange={setCanvasSize}
            showGuide={revealed}
            {...(revealed && guide ? { outline: guide.contours } : {})}
            testID="TamilReviewCanvas"
          />

          <Row align="center" distribute="between" gap="sm">
            <Text variant="muted" grow testID="TamilReviewFeedback">
              {strokes.length > 0 ? FIT_MESSAGES[fit] : 'Write it with your finger.'}
            </Text>
            <Row gap="sm">
              <IconButton
                icon="eye"
                variant={revealed ? 'secondary' : 'outline'}
                accessibilityLabel={revealed ? 'Hide the letter' : 'Show the letter'}
                testID="TamilReviewReveal"
                onPress={() => setRevealed((visible) => !visible)}
              />
              <IconButton
                icon="trash-2"
                variant="outline"
                accessibilityLabel="Clear the pad"
                testID="TamilReviewClear"
                onPress={clear}
              />
              <IconButton
                icon="rotate-ccw"
                variant="outline"
                accessibilityLabel="Undo last stroke"
                testID="TamilReviewUndo"
                onPress={() => setStrokes((current) => current.slice(0, -1))}
              />
            </Row>
          </Row>

          {revealed ? (
            <Card testID="TamilReviewAnswerCard">
              <CardContent>
                <Row align="center" gap="md">
                  <PlacedText style={[styles.glyph, { color: colors.textPrimary }]} testID="TamilReviewAnswerGlyph">{character.glyph}</PlacedText>
                  <Stack fill gap="xs">
                    <Text variant="heading" testID="TamilReviewAnswerName">
                      {character.tamilName}
                    </Text>
                    <Text variant="muted" testID="TamilReviewAnswerHint">
                      {character.strokeHint}
                    </Text>
                  </Stack>
                </Row>
              </CardContent>
            </Card>
          ) : null}

          <Row gap="md">
            <Stack fill>
              <Button label="Not yet" size="regular" testID="TamilReviewAgain" onPress={() => mark('again')} />
            </Stack>
            <Stack fill>
              <Button label="Got it" size="regular" emphasis="primary" testID="TamilReviewGotIt" onPress={() => mark('got-it')} />
            </Stack>
          </Row>

          <Text variant="muted" testID="TamilReviewAnsweredCount">
            {tally.answered} answered · missed letters come back sooner
          </Text>
        </Stack>
      </ScrollView>
    </Stack>
  );
}

const styles = StyleSheet.create({
  fill: { flex: 1 },
  glyph: { fontSize: 56, lineHeight: 72 },
});
