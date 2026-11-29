import { Logger } from '@lib/logging';
import { useSkinTheme } from '@lib/skin';
import { Row, Stack } from '@lib/skin/layout';
import { Badge, Button, Card, CardContent, IconButton, PlacedText, ScreenHeader, Text } from '@lib/skin/ui';
import { router } from 'expo-router';
import { useCallback, useEffect, useMemo, useState } from 'react';
import { ScrollView, StyleSheet, View } from 'react-native';

import { TamilCourse } from '../domain/course';
import {
  MASTERY_MASTERED,
  isMastered,
  lessonProgress,
  nextCharacterIndex,
  type PracticeOutcome,
} from '../domain/mastery';
import { getStrokeGuide } from '../domain/strokeGuide';
import {
  assessStroke,
  type StrokeAssessment,
} from '../domain/strokeValidation';
import {
  FIT_MESSAGES,
  describeFit,
  type CanvasSize,
  type Stroke,
} from '../domain/strokes';
import { useTamilProgressStore } from '../state/tamilProgressStore';

import { MasteryBar } from './MasteryBar';
import { TracingCanvas } from './TracingCanvas';

export type TamilLessonScreenProps = {
  lessonId: string;
};

function MasteryDots({ level }: { level: number }) {
  const { colors } = useSkinTheme();
  return (
    <Row gap="xs" align="center" testID="TamilPracticeMasteryDots">
      {Array.from({ length: MASTERY_MASTERED }, (_, i) => (
        <View key={i} testID={`TamilPracticeMasteryDot${i}`} style={[styles.dot, { backgroundColor: i < level ? colors.statusGreen : colors.translucentFill }]} />
      ))}
    </Row>
  );
}

export function TamilLessonScreen({
  lessonId,
}: TamilLessonScreenProps): React.ReactElement {
  const { colors } = useSkinTheme();
  const lesson = useMemo(() => TamilCourse.getLesson(lessonId), [lessonId]);
  const characters = useMemo(
    () => TamilCourse.getLessonCharacters(lessonId),
    [lessonId]
  );

  const recordAttempt = useTamilProgressStore((s) => s.recordAttempt);
  const resetLesson = useTamilProgressStore((s) => s.resetLesson);
  const progressByCharacter = useTamilProgressStore((s) => s.characters);

  const [index, setIndex] = useState(0);
  const [strokes, setStrokes] = useState<Stroke[]>([]);
  const [strokeIndex, setStrokeIndex] = useState(0);
  const [assessment, setAssessment] = useState<StrokeAssessment | null>(null);
  const [scores, setScores] = useState<number[]>([]);
  const [canvasSize, setCanvasSize] = useState<CanvasSize>({
    width: 0,
    height: 0,
  });
  const [showGlyph, setShowGlyph] = useState(true);

  const character = characters[index];
  const mastery = character
    ? (progressByCharacter[character.id]?.mastery ?? 0)
    : 0;

  // Letters with authored stroke data are written stroke by stroke and marked;
  // the rest fall back to free tracing rather than being scored against a
  // shape nobody authored.
  const guide = useMemo(
    () => (character ? getStrokeGuide(character.id) : undefined),
    [character]
  );
  const activeStroke = guide?.strokes[strokeIndex];
  const done = guide ? strokeIndex >= guide.strokes.length : false;

  const fit = useMemo(
    () => describeFit(strokes, canvasSize),
    [strokes, canvasSize]
  );

  // The bar between the arrows tracks the lesson's mastery, not the current
  // position -- "Letter n of m" above already says where you are.
  const lessonRatio = useMemo(() => {
    const mastered = Object.fromEntries(
      characters.map((c) => [c.id, progressByCharacter[c.id]?.mastery ?? 0])
    );
    return lessonProgress(
      characters.map((c) => c.id),
      mastered
    ).ratio;
  }, [characters, progressByCharacter]);

  const resetPad = useCallback(() => {
    setStrokes([]);
    setStrokeIndex(0);
    setAssessment(null);
    setScores([]);
  }, []);

  const goTo = useCallback(
    (nextIndex: number) => {
      setIndex(nextIndex);
      resetPad();
    },
    [resetPad]
  );

  const handleStroke = useCallback(
    (stroke: Stroke) => {
      if (!guide) {
        setStrokes((current) => [...current, stroke]);
        return;
      }
      const reference = guide.strokes[strokeIndex];
      if (!reference) return;

      const result = assessStroke(stroke, reference, canvasSize);
      setAssessment(result);
      Logger.info('tamil.practice.stroke', {
        characterId: character?.id ?? null,
        strokeIndex,
        ok: result.ok,
        reason: result.reason ?? null,
        score: Math.round(result.score * 100),
      });
      // A refused stroke leaves no ink: the pad should always show the letter
      // as it has actually been written so far.
      if (!result.ok) return;

      setStrokes((current) => [...current, stroke]);
      setScores((current) => [...current, result.score]);
      setStrokeIndex((current) => current + 1);
    },
    [canvasSize, character, guide, strokeIndex]
  );

  const grade = useCallback(
    (outcome: PracticeOutcome) => {
      if (!character) return;
      recordAttempt(character.id, outcome);

      const masteryMap = Object.fromEntries(
        Object.entries(useTamilProgressStore.getState().characters).map(
          ([id, progress]) => [id, progress.mastery] as const
        )
      );
      const ids = characters.map((c) => c.id);
      goTo(nextCharacterIndex(ids, masteryMap, index));
    },
    [character, characters, goTo, index, recordAttempt]
  );

  const undo = useCallback(() => {
    setStrokes((current) => current.slice(0, -1));
    setAssessment(null);
    if (guide) {
      setStrokeIndex((current) => Math.max(0, current - 1));
      setScores((current) => current.slice(0, -1));
    }
  }, [guide]);

  const missing = !lesson || !character;
  useEffect(() => {
    if (missing) Logger.info('tamil.lesson.not_found', { lessonId });
  }, [missing, lessonId]);

  if (!lesson || !character) {
    return (
      <Stack fill surface="base" testID="TamilLessonMissing">
        <ScreenHeader
          glass
          title="Lesson not found"
          onBack={() => router.back()}
          testID="TamilLessonMissingHeader"
        />
        <Stack padding="lg">
          <Text variant="muted" testID="TamilLessonMissingText">
            No lesson with that id.
          </Text>
        </Stack>
      </Stack>
    );
  }

  const averageScore =
    scores.length > 0
      ? Math.round((scores.reduce((a, b) => a + b, 0) / scores.length) * 100)
      : 0;

  const feedback = assessment?.message ?? (guide ? null : FIT_MESSAGES[fit]);

  return (
    <Stack fill surface="base" testID="TamilLessonScreen">
      <ScreenHeader
        glass
        title={lesson.title}
        subtitle={lesson.subtitle}
        onBack={() => router.back()}
        actions={[
          {
            icon: 'rotate-ccw',
            sfSymbol: 'arrow.counterclockwise',
            accessibilityLabel: 'Reset this lesson',
            testID: 'TamilLessonReset',
            onPress: () => {
              Logger.info('tamil.lesson.reset', { lessonId });
              resetLesson(lesson.characterIds);
              goTo(0);
            },
          },
        ]}
        testID="TamilLessonHeader"
      />

      <ScrollView style={styles.fill} testID="TamilLessonScroll">
        <Stack paddingX="lg" paddingTop="md" paddingBottom={32} gap="md">
          <Row align="center" distribute="between">
            <Text variant="muted" testID="TamilPracticePosition">
              Letter {index + 1} of {characters.length}
            </Text>
            <Row align="center" gap="sm">
              <MasteryDots level={mastery} />
              {isMastered(mastery) ? (
                <Badge label="MASTERED" tone="success" testID="TamilPracticeMasteredBadge" />
              ) : null}
            </Row>
          </Row>

          <Row align="center" gap="md">
            <IconButton
              icon="chevron-left"
              variant="ghost"
              accessibilityLabel="Previous letter"
              testID="TamilPracticePrevious"
              onPress={() =>
                goTo((index - 1 + characters.length) % characters.length)
              }
            />
            <Stack fill>
              <MasteryBar ratio={lessonRatio} testID="TamilPracticeLessonBar" />
            </Stack>
            <IconButton
              icon="chevron-right"
              variant="ghost"
              accessibilityLabel="Next letter"
              testID="TamilPracticeNext"
              onPress={() => goTo((index + 1) % characters.length)}
            />
          </Row>

          <Card testID="TamilPracticeCharacterCard">
            <CardContent>
              <Row align="center" gap="lg">
                <PlacedText style={[styles.glyph, { color: colors.textPrimary }]} testID="TamilPracticeGlyph">{character.glyph}</PlacedText>
                <Stack fill gap="xs">
                  <Text variant="heading" testID="TamilPracticeTransliteration">
                    {character.transliteration}
                  </Text>
                  <Text variant="muted" testID="TamilPracticeTamilName">
                    {character.tamilName}
                  </Text>
                  <Text variant="small" testID="TamilPracticeSound">
                    {character.sound}
                  </Text>
                </Stack>
              </Row>
              <Text variant="muted" testID="TamilPracticeStrokeHint">
                {character.strokeHint}
              </Text>
              {character.example ? (
                <Text variant="small" testID="TamilPracticeExample">
                  {character.example.word} · {character.example.transliteration} ·{' '}
                  {character.example.meaning}
                </Text>
              ) : null}
            </CardContent>
          </Card>

          {guide ? (
            <Card
              tone={done ? 'accent' : 'default'}
              testID="TamilPracticeStrokeCoach"
            >
              <Row align="center" distribute="between" gap="md">
                <Text variant="strong" testID="TamilPracticeStrokeStep">
                  {done
                    ? `All ${guide.strokes.length} stroke${guide.strokes.length === 1 ? '' : 's'} written`
                    : `Stroke ${strokeIndex + 1} of ${guide.strokes.length}`}
                </Text>
                {done ? (
                  <Badge label={`${averageScore}% ON THE LINE`} tone="success" testID="TamilPracticeStrokeScore" />
                ) : null}
              </Row>
              <Text variant="muted" testID="TamilPracticeStrokeGuideHint">
                {done
                  ? 'Press Got it, or clear the pad to write it again.'
                  : (activeStroke?.hint ?? '')}
              </Text>
            </Card>
          ) : null}

          <TracingCanvas
            glyph={character.glyph}
            strokes={strokes}
            onStroke={handleStroke}
            onSizeChange={setCanvasSize}
            showGuide={showGlyph}
            {...(guide
              ? {
                  completedGuides: guide.strokes.slice(0, strokeIndex),
                  outline: guide.contours,
                }
              : {})}
            {...(activeStroke ? { activeGuide: activeStroke } : {})}
            testID="TamilPracticeCanvas"
          />

          <Row align="center" distribute="between" gap="sm">
            <Text
              variant="muted"
              grow
              tone={assessment && !assessment.ok ? 'danger' : 'muted'}
              testID="TamilPracticeFeedback"
            >
              {feedback ?? ''}
            </Text>
            <Row gap="sm">
              <IconButton
                icon="eye"
                variant={showGlyph ? 'secondary' : 'outline'}
                accessibilityLabel={
                  showGlyph ? 'Hide the printed letter' : 'Show the printed letter'
                }
                testID="TamilPracticeToggleGuide"
                onPress={() => setShowGlyph((visible) => !visible)}
              />
              <IconButton
                icon="rotate-ccw"
                variant="outline"
                accessibilityLabel="Undo last stroke"
                testID="TamilPracticeUndo"
                onPress={undo}
              />
              <IconButton
                icon="trash-2"
                variant="outline"
                accessibilityLabel="Clear the pad"
                testID="TamilPracticeClear"
                onPress={resetPad}
              />
            </Row>
          </Row>

          <Button label="Write it large, with instructions" size="regular" testID="TamilPracticeWriteBig" onPress={() => {
              Logger.info('tamil.write.open', { characterId: character.id });
              router.push(`/tamil/write/${character.id}`);
            }} />

          <Row gap="md">
            <Stack fill>
              <Button label="Practise again" size="regular" testID="TamilPracticeAgain" onPress={() => grade('again')} />
            </Stack>
            <Stack fill>
              <Button label="Got it" size="regular" emphasis="primary" testID="TamilPracticeGotIt" onPress={() => grade('got-it')} />
            </Stack>
          </Row>

          <Text variant="muted" testID="TamilLessonDescription">
            {lesson.description}
          </Text>
        </Stack>
      </ScrollView>
    </Stack>
  );
}

const styles = StyleSheet.create({
  fill: { flex: 1 },
  dot: { width: 8, height: 8, borderRadius: 4 },
  glyph: { fontSize: 56, lineHeight: 72 },
});
