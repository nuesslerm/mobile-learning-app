import { Logger } from '@lib/logging';
import { useSkin, useSkinTheme } from '@lib/skin';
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
  const skin = useSkin();
  const badge = progressBadge(progress);

  return (
    <skin.ListItem
      testID="TamilLessonRow"
      variant="grouped"
      showChevron
      onPress={() => {
        Logger.info('tamil.course.open_lesson', {
          lessonId: lesson.id,
          mastered: progress.mastered,
          total: progress.total,
        });
        router.push(`/tamil/${lesson.id}`);
      }}
    >
      <skin.Row align="center" gap="md">
        <skin.Text variant="heading" testID="TamilLessonRowGlyph">
          {lesson.title.slice(0, 1)}
        </skin.Text>
        <skin.Stack grow gap="xs">
          <skin.Text numberOfLines={1} testID="TamilLessonRowTitle">
            {lesson.title}
          </skin.Text>
          <skin.Text variant="muted" numberOfLines={1} testID="TamilLessonRowSubtitle">
            {lesson.subtitle}
          </skin.Text>
        </skin.Stack>
        <skin.Badge label={badge.label} tone={badge.tone} testID="TamilLessonRowBadge" />
      </skin.Row>
      <skin.Row align="center" gap="md" marginTop="xs">
        <skin.Stack grow>
          <MasteryBar ratio={progress.ratio} testID="TamilLessonRowBar" />
        </skin.Stack>
        <skin.Text variant="small" tone="muted" testID="TamilLessonRowCount">
          {progress.mastered}/{progress.total}
        </skin.Text>
      </skin.Row>
    </skin.ListItem>
  );
}

function HeroChip({ children, testID }: { children: React.ReactNode; testID: string }) {
  const skin = useSkin();
  return (
    <skin.Stack paddingX={10} paddingY="xs" radius="pill" surface="onAccent" testID={testID}>
      <skin.Text variant="small" tone="onAccent" testID={`${testID}Text`}>
        {children}
      </skin.Text>
    </skin.Stack>
  );
}

export function TamilCourseScreen(): React.ReactElement {
  const skin = useSkin();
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

  const menuButton = (testID: string) => <skin.IconButton icon="menu" variant="ghost" onPress={openDrawer} accessibilityLabel="Open menu" testID={testID} />;

  // The hero is green in both skins: the colour is the course's, not a surface of the skin's scale.
  const expanded = (
    <View style={{ backgroundColor: colors.statusGreen, paddingHorizontal: 18, paddingBottom: 24, paddingTop: insets.top + 12 }} testID="TamilCourseHero">
      {menuButton('TamilCourseMenuButton')}
      <skin.Row align="center" gap="sm" marginTop="sm">
        <HeroChip testID="TamilCourseHeroCount">{totalCharacters} LETTERS</HeroChip>
        <HeroChip testID="TamilCourseHeroMastered">{overall.mastered} MASTERED</HeroChip>
      </skin.Row>
      <skin.Text variant="title" tone="onAccent" marginTop="md" testID="TamilCourseHeroTitle">
        தமிழ் எழுத்து
      </skin.Text>
      <skin.Text tone="onAccent" dimmed marginTop="xs" testID="TamilCourseHeroSubtitle">
        Trace every letter until your hand knows it. ✍️
      </skin.Text>
    </View>
  );

  const compact = (
    <View
      style={{ flexDirection: 'row', alignItems: 'center', gap: 7, backgroundColor: colors.statusGreen, paddingHorizontal: 18, paddingBottom: 13, paddingTop: insets.top + 6 }}
      testID="TamilCourseCompactBar"
    >
      {menuButton('TamilCourseMenuButtonCompact')}
      <skin.Text variant="large" tone="onAccent" grow numberOfLines={1} testID="TamilCourseCompactTitle">
        தமிழ் எழுத்து
      </skin.Text>
      <HeroChip testID="TamilCourseCompactCount">
        {overall.mastered}/{totalCharacters}
      </HeroChip>
    </View>
  );

  return (
    <skin.Stack grow surface="base" testID="TamilCourseScreen">
      <skin.CollapsingHeader expanded={expanded} compact={compact} bottomPadding={24} testID="TamilCourseHeader" scrollViewTestID="TamilCourseScroll">
        <skin.Stack marginX="lg" marginTop="md" gap="sm" testID="TamilCourseOverall">
          <skin.Row align="center" justify="between">
            <skin.Text variant="strong" testID="TamilCourseOverallLabel">
              Course progress
            </skin.Text>
            <skin.Text variant="muted" testID="TamilCourseOverallValue">
              {Math.round(overall.ratio * 100)}%
            </skin.Text>
          </skin.Row>
          <MasteryBar ratio={overall.ratio} testID="TamilCourseOverallBar" />
          <skin.Button
            label="Write it large · letters and words"
            size="regular"
            testID="TamilCourseTracks"
            onPress={() => {
              Logger.info('tamil.tracks.list_open', {});
              router.push('/tamil/tracks');
            }}
          />
          <skin.Button
            label="Write from memory"
            size="regular"
            emphasis="primary"
            testID="TamilCourseReview"
            onPress={() => {
              Logger.info('tamil.review.open', { scope: 'course' });
              router.push('/tamil/review');
            }}
          />
        </skin.Stack>

        {groups.map((group) => (
          <Fragment key={group.section}>
            <skin.Text variant="heading" marginTop="xl" marginBottom="sm" marginX="lg" testID="TamilCourseSectionTitle">
              {group.title}
            </skin.Text>
            <skin.InsetGroup testID="TamilCourseLessons">
              {group.lessons.map((lesson) => (
                <LessonRow key={lesson.id} lesson={lesson} progress={lessonProgress(lesson.characterIds, mastery)} />
              ))}
            </skin.InsetGroup>
          </Fragment>
        ))}
      </skin.CollapsingHeader>
    </skin.Stack>
  );
}
