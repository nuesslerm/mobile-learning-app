import { Logger } from '@lib/logging';
import { useSkinTheme } from '@lib/skin';
import { Row, Stack } from '@lib/skin/layout';
import { Badge, Button, CollapsingHeader, IconButton, InsetGroup, ListItem, Text } from '@lib/skin/ui';
import { router, useNavigation } from 'expo-router';
import { Fragment, useCallback, useMemo } from 'react';
import { View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import { TamilCourse } from '../domain/course';
import { lessonProgress, type LessonProgress } from '../domain/mastery';
import type { TamilLesson } from '../domain/lessons';
import { useTamilProgressStore } from '../state/tamilProgressStore';

import { MasteryBar } from './MasteryBar';


function progressBadge(progress: LessonProgress) {
  if (progress.mastered === progress.total && progress.total > 0) {
    return { tone: 'success' as const, label: 'MASTERED' };
  }
  if (progress.started > 0) {
    return { tone: 'warning' as const, label: 'IN PROGRESS' };
  }
  return { tone: 'outline' as const, label: 'NEW' };
}

function LessonRow({
  lesson,
  progress,
}: {
  lesson: TamilLesson;
  progress: LessonProgress;
}) {
  const badge = progressBadge(progress);

  return (
    <ListItem
      testID="TamilLessonRow"
      variant="grouped"
      showChevron
      onPress={() => {
        Logger.info('tamil.course.open_lesson', {
          lessonId: lesson.id,
          mastered: progress.mastered,
          total: progress.total,
        });
        router.push({
          pathname: '/tamil/write/[subjectId]',
          params: { subjectId: lesson.characterIds[0], lessonId: lesson.id },
        });
      }}
    >
      <Row align="center" gap="md">
        <Text variant="heading" testID="TamilLessonRowGlyph">
          {lesson.title.slice(0, 1)}
        </Text>
        <Stack fill gap="xs">
          <Text numberOfLines={1} testID="TamilLessonRowTitle">
            {lesson.title}
          </Text>
          <Text variant="muted" numberOfLines={1} testID="TamilLessonRowSubtitle">
            {lesson.subtitle}
          </Text>
        </Stack>
        <Badge label={badge.label} tone={badge.tone} testID="TamilLessonRowBadge" />
      </Row>
      <Row align="center" gap="md" marginTop="xs">
        <Stack fill>
          <MasteryBar ratio={progress.ratio} testID="TamilLessonRowBar" />
        </Stack>
        <Text variant="small" tone="muted" testID="TamilLessonRowCount">
          {progress.mastered}/{progress.total}
        </Text>
      </Row>
    </ListItem>
  );
}

function HeroChip({ children, testID }: { children: React.ReactNode; testID: string }) {
  return (
    <Stack paddingX={10} paddingY="xs" radius="pill" surface="onAccent" testID={testID}>
      <Text variant="small" tone="onAccent" testID={`${testID}Text`}>
        {children}
      </Text>
    </Stack>
  );
}

export function TamilCourseScreen(): React.ReactElement {
  const { colors } = useSkinTheme();
  const insets = useSafeAreaInsets();
  const navigation = useNavigation();
  const characters = useTamilProgressStore((s) => s.characters);

  const groups = useMemo(() => TamilCourse.getLessonGroups(), []);
  const totalCharacters = useMemo(
    () => TamilCourse.getAllCharacters().length,
    []
  );

  // The store keeps CharacterProgress; the domain wants plain rungs. Derived
  // here rather than in the store so the selector stays a stable reference.
  const mastery = useMemo(() => {
    const entries = Object.entries(characters).map(
      ([id, progress]) => [id, progress.mastery] as const
    );
    return Object.fromEntries(entries);
  }, [characters]);

  const overall = useMemo(
    () => lessonProgress(TamilCourse.getAllCharacterIds(), mastery),
    [mastery]
  );

  const openDrawer = useCallback(() => {
    navigation.getParent()?.dispatch({ type: 'OPEN_DRAWER' });
  }, [navigation]);

  const menuButton = (testID: string) => <IconButton icon="menu" variant="ghost" onPress={openDrawer} accessibilityLabel="Open menu" testID={testID} />;

  // The hero is green in both skins: the colour is the course's, not a surface of the skin's scale.
  const expanded = (
    <View style={{ backgroundColor: colors.statusGreen, paddingHorizontal: 18, paddingBottom: 24, paddingTop: insets.top + 12 }} testID="TamilCourseHero">
      {menuButton('TamilCourseMenuButton')}
      <Row align="center" gap="sm" marginTop="sm">
        <HeroChip testID="TamilCourseHeroCount">{totalCharacters} LETTERS</HeroChip>
        <HeroChip testID="TamilCourseHeroMastered">{overall.mastered} MASTERED</HeroChip>
      </Row>
      <Text variant="title" tone="onAccent" marginTop="md" testID="TamilCourseHeroTitle">
        தமிழ் எழுத்து
      </Text>
      <Text tone="onAccent" dimmed marginTop="xs" testID="TamilCourseHeroSubtitle">
        Trace every letter until your hand knows it. ✍️
      </Text>
    </View>
  );

  const compact = (
    <View
      style={{ flexDirection: 'row', alignItems: 'center', gap: 7, backgroundColor: colors.statusGreen, paddingHorizontal: 18, paddingBottom: 13, paddingTop: insets.top + 6 }}
      testID="TamilCourseCompactBar"
    >
      {menuButton('TamilCourseMenuButtonCompact')}
      <Text variant="large" tone="onAccent" grow numberOfLines={1} testID="TamilCourseCompactTitle">
        தமிழ் எழுத்து
      </Text>
      <HeroChip testID="TamilCourseCompactCount">
        {overall.mastered}/{totalCharacters}
      </HeroChip>
    </View>
  );

  return (
    <Stack fill surface="base" testID="TamilCourseScreen">
      <CollapsingHeader expanded={expanded} compact={compact} bottomPadding={24} testID="TamilCourseHeader" scrollViewTestID="TamilCourseScroll">
        <Stack marginX="lg" marginTop="md" gap="sm" testID="TamilCourseOverall">
          <Row align="center" distribute="between">
            <Text variant="strong" testID="TamilCourseOverallLabel">
              Course progress
            </Text>
            <Text variant="muted" testID="TamilCourseOverallValue">
              {Math.round(overall.ratio * 100)}%
            </Text>
          </Row>
          <MasteryBar ratio={overall.ratio} testID="TamilCourseOverallBar" />
          <Button
            label="Write it large · letters and words"
            size="regular"
            testID="TamilCourseTracks"
            onPress={() => {
              Logger.info('tamil.tracks.list_open', {});
              router.push('/tamil/tracks');
            }}
          />
          <Button
            label="Write from memory"
            size="regular"
            emphasis="primary"
            testID="TamilCourseReview"
            onPress={() => {
              Logger.info('tamil.review.open', { scope: 'course' });
              router.push('/tamil/review');
            }}
          />
        </Stack>

        {groups.map((group) => (
          <Fragment key={group.section}>
            <Text variant="heading" marginTop="xl" marginBottom="sm" marginX="lg" testID="TamilCourseSectionTitle">
              {group.title}
            </Text>
            <InsetGroup testID="TamilCourseLessons">
              {group.lessons.map((lesson) => (
                <LessonRow key={lesson.id} lesson={lesson} progress={lessonProgress(lesson.characterIds, mastery)} />
              ))}
            </InsetGroup>
          </Fragment>
        ))}
      </CollapsingHeader>
    </Stack>
  );
}
