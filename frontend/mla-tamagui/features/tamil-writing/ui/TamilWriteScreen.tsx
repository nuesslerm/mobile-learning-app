import { Logger } from '@lib/logging';
import { useSkinTheme } from '@lib/skin';
import { CompactIconButton, FloatingSurface, PlacedText, ProgressBar, ScreenHeader } from '@lib/skin/ui';
import { router } from 'expo-router';
import { useRef, useState, useSyncExternalStore, type ReactNode } from 'react';
import { Pressable, StyleSheet, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import { TamilCourse } from '../domain/course';
import { characterPosition } from '../domain/handwriting/catalog';
import { getStrokeGuide, type ReferenceStroke, type StrokeGuide } from '../domain/strokeGuide';
import { assessStroke } from '../domain/strokeValidation';
import type { CanvasSize, Stroke } from '../domain/strokes';
import { getWritingSubject, subjectPosition } from '../domain/tracks';
import { useStrokeDemo } from '../state/useStrokeDemo';
import { useTamilProgressStore } from '../state/tamilProgressStore';
import { TracingCanvas } from './TracingCanvas';
import { backTo, CourseButton, CourseLayout, CourseMessage } from './library/CourseLayout';

const palette = [
  { label: 'Blue', color: '#267ef2' }, { label: 'Red', color: '#eb4f59' }, { label: 'Green', color: '#24a977' },
];

const subscribeNever = () => () => undefined;
type TamilWriteScreenProps = { subjectId: string; lessonId?: string };

export function TamilWriteScreen({ subjectId, lessonId }: TamilWriteScreenProps) {
  // The static export runs without the reader’s appearance or lesson query.
  const hydrated = useSyncExternalStore(subscribeNever, () => true, () => false);
  return <TamilWritingPad key={String(hydrated)} subjectId={subjectId} lessonId={hydrated ? lessonId : undefined} />;
}

function WriteLayout({ subject, back, children }: { subject: ReturnType<typeof getWritingSubject>; back: () => void; children: ReactNode }) {
  if (!subject)
    return (
      <CourseLayout title="Nothing to write" testID="TamilWriteMissing"
        header={<ScreenHeader glass title="Nothing to write" onBack={back} testID="TamilWriteMissingHeader" />}>
        <CourseMessage text="No letter or word with that id." />
      </CourseLayout>
    );
  const title = `${subject.glyph} · ${subject.transliteration}`;
  return (
    <CourseLayout title={title} testID="TamilWriteScreen"
      header={<ScreenHeader glass title={title} subtitle={subject.label} onBack={back} testID="TamilWriteHeader" />}>
      {children}
    </CourseLayout>
  );
}

type Mark = { stroke: Stroke; color: string; width: number };

/** The characters before and after this one: in its lesson, else in the alphabet, else in the track that holds it. */
function neighboursOf(subjectId: string, lessonId: string | undefined) {
  const lesson = lessonId ? TamilCourse.getLesson(lessonId) : undefined;
  const index = lesson?.characterIds.indexOf(subjectId) ?? -1;
  if (lesson && index >= 0) return { currentLesson: lesson, previous: lesson.characterIds[index - 1], next: lesson.characterIds[index + 1] };
  const position = characterPosition(subjectId) ?? trackPosition(subjectId);
  return { currentLesson: undefined, previous: position?.previous?.id, next: position?.next?.id };
}

function trackPosition(subjectId: string) {
  const found = subjectPosition(subjectId);
  return found && { previous: found.track.subjects[found.index - 1], next: found.track.subjects[found.index + 1] };
}

/** The guide up to the stroke a demo plays, or else the one to write next. */
function shownGuide(guide: StrokeGuide | undefined, demoStep: number | undefined, written: number) {
  if (!guide) return undefined;
  const at = demoStep ?? Math.min(written, guide.strokes.length - 1);
  return { active: guide.strokes[at], completed: guide.strokes.slice(0, at), outline: guide.contours };
}

function hintFor(asked: ReferenceStroke | undefined, written: number) {
  if (asked) return asked.hint;
  if (written === 0) return 'Write it as large as you like.';
  return `${written} stroke${written === 1 ? '' : 's'}`;
}

/** Which stroke of the letter comes next, over the canvas. */
function StrokeProgress({ written, total }: { written: number; total: number }) {
  const colors = useSkinTheme().compact;
  return (
    <View style={styles.strokes} testID="TamilStrokeProgress">
      <ProgressBar ratio={Math.min(written, total) / total} testID="TamilStrokeProgressBar" />
      <PlacedText style={[styles.strokeLabel, { color: colors.foreground }]}>Stroke {Math.min(written + 1, total)} of {total}</PlacedText>
    </View>
  );
}

const NEXT_WIDTH: Record<number, number> = { 8: 12, 12: 4, 4: 8 };

function PenRow({ color, setColor, width, setWidth, guided, toggleGuide }: {
  color: string; setColor: (color: string) => void; width: number; setWidth: (width: number) => void;
  guided: boolean; toggleGuide: (() => void) | undefined;
}) {
  const colors = useSkinTheme().compact;
  return (
    <View style={styles.row}>
      {palette.map((item) => (
        <Pressable key={item.label} accessibilityRole="button" accessibilityLabel={`${item.label} ink`}
          accessibilityState={{ selected: item.color === color }} onPress={() => setColor(item.color)}
          style={[styles.swatch, { backgroundColor: item.color, borderColor: item.color === color ? colors.foreground : colors.raised }]} />
      ))}
      <Pressable accessibilityRole="button" accessibilityLabel={`Pen width ${width}. Tap to change.`}
        onPress={() => setWidth(NEXT_WIDTH[width])} style={styles.option}>
        <PlacedText style={{ color: colors.foreground }}>Pen {width}</PlacedText>
      </Pressable>
      {toggleGuide && <Pressable accessibilityRole="button" accessibilityState={{ selected: guided }}
        accessibilityLabel="Toggle stroke guide" onPress={toggleGuide} style={styles.option}>
        <PlacedText style={{ color: guided ? colors.gold : colors.foreground }}>Guide</PlacedText>
      </Pressable>}
    </View>
  );
}

function TamilWritingPad({ subjectId, lessonId }: TamilWriteScreenProps) {
  const colors = useSkinTheme().compact;
  const { bottom } = useSafeAreaInsets();
  const recordAttempt = useTamilProgressStore((state) => state.recordAttempt);
  const subject = getWritingSubject(subjectId);
  const { currentLesson, previous, next } = neighboursOf(subjectId, lessonId);
  const guide = getStrokeGuide(subjectId);
  const [showTemplate, setShowTemplate] = useState(true);
  const [guided, setGuided] = useState(false);
  const demo = useStrokeDemo();
  const mode = demo.step !== undefined ? 'demo' : guided ? 'guide' : 'none';
  const [width, setWidth] = useState(8);
  const [color, setColor] = useState(palette[0].color);
  const [ink, setInk] = useState<readonly Mark[]>([]);
  const saving = useRef(false);
  const attempt = useRef<string>(undefined);
  const [pending, setPending] = useState(false);
  const [size, setSize] = useState<CanvasSize>({ width: 0, height: 0 });
  const [feedback, setFeedback] = useState<string>();
  const [saved, setSaved] = useState(false);

  function open(id: string) {
    router.replace({
      pathname: '/tamil/write/[subjectId]',
      params: currentLesson ? { subjectId: id, lessonId: currentLesson.id } : { subjectId: id },
    });
  }

  function changeInk(change: (marks: readonly Mark[]) => readonly Mark[]) {
    attempt.current = undefined;
    setInk(change);
    setFeedback(undefined);
    setSaved(false);
  }

  const reset = () => changeInk(() => []);

  function check() {
    if (!guide || mode !== 'guide') return;
    if (ink.length !== guide.strokes.length) {
      setFeedback(`Try the ${guide.strokes.length} guide strokes in order.`);
      return;
    }
    const assessment = ink.map((mark, index) => assessStroke(mark.stroke, guide.strokes[index], size)).find((item) => !item.ok);
    setFeedback(assessment?.message ?? 'Your strokes followed the guide.');
  }

  async function finish(outcome: 'got-it' | 'again') {
    if (!subject || !ink.length || saved || saving.current) return;
    saving.current = true;
    setPending(true);
    attempt.current ??= `${subject.id}-${Date.now()}`;
    try {
      if (subject.kind === 'letter') await Promise.resolve(recordAttempt(subject.id, outcome, attempt.current));
      if (outcome === 'again') reset();
      else {
        setSaved(true);
        setFeedback('Practice complete');
      }
    } catch (error) {
      Logger.withError(error).error('tamil.writing.progress_save_failed');
      setFeedback('Couldn’t save your progress. Try again.');
    } finally {
      saving.current = false;
      setPending(false);
    }
  }

  const shown = shownGuide(mode === 'none' ? undefined : guide, demo.step, ink.length);
  const started = ink.length > 0;
  const settled = !started || saved || pending;
  const back = () => backTo(currentLesson ? '/tamil/alphabet' : '/tamil/handwriting');

  return (
    <WriteLayout subject={subject} back={back}>
      {subject && (
        <View testID="TamilWriteControlsInset" style={[styles.content, { paddingBottom: Math.max(bottom, 12) }]}>
          {guide && <StrokeProgress written={ink.length} total={guide.strokes.length} />}
          <TracingCanvas glyph={subject.glyph} strokes={ink.map((mark) => mark.stroke)} strokePens={ink}
            pen={{ color, width }} onStroke={(stroke) => {
              if (saving.current) return;
              demo.stop();
              changeInk((marks) => [...marks, { stroke, color, width }]);
            }} onSizeChange={setSize} showGuide={showTemplate}
            completedGuides={shown?.completed} activeGuide={shown?.active} outline={shown?.outline}
            templateScale={subject.kind === 'word' ? 0.34 : undefined} testID="TamilWriteCanvas" />
          <FloatingSurface style={styles.controls}>
            <View style={styles.row}>
              <CompactIconButton icon="chevron-left" label="Previous character" disabled={!previous}
                onPress={() => { if (previous) open(previous); }} />
              {guide && <CompactIconButton icon="play" label={mode === 'demo' ? 'Stop demo' : 'Play stroke demo'}
                onPress={() => {
                  setGuided(false);
                  if (mode === 'demo') demo.stop();
                  else demo.play(guide.strokes.length);
                }} />}
              <CompactIconButton icon="eye" label={showTemplate ? 'Hide template' : 'Show template'}
                testID="TamilWriteTemplate" onPress={() => setShowTemplate(!showTemplate)} />
              <CompactIconButton icon="rotate-ccw" label="Undo last stroke" disabled={!started}
                testID="TamilWriteUndo" onPress={() => changeInk((marks) => marks.slice(0, -1))} />
              <CompactIconButton icon="trash-2" label="Clear ink" disabled={!started} testID="TamilWriteClear" onPress={reset} />
              <CompactIconButton icon="chevron-right" label="Next character" disabled={!next}
                onPress={() => { if (next) open(next); }} />
            </View>
            <PenRow color={color} setColor={setColor} width={width} setWidth={setWidth} guided={mode === 'guide'}
              toggleGuide={guide && (() => { setShowTemplate(true); demo.stop(); setGuided(mode !== 'guide'); })} />
          </FloatingSurface>
          <View style={styles.status}>
            {feedback
              ? <PlacedText testID="TamilWriteVerdict" accessibilityLiveRegion="polite" style={[styles.label, { color: colors.foreground }]}>{feedback}</PlacedText>
              : <PlacedText testID="TamilWriteHint" style={[styles.label, { color: colors.muted }]}>{hintFor(mode === 'guide' ? shown?.active : undefined, ink.length)}</PlacedText>}
          </View>
          <View style={styles.actions}>
            <CourseButton label="Try again" disabled={settled} onPress={() => { void finish('again'); }} />
            {mode === 'guide' && <CourseButton label="Check strokes" disabled={!started} onPress={check} />}
            <CourseButton label="Done" testID="TamilWriteDone" disabled={settled} onPress={() => { void finish('got-it'); }} />
          </View>
        </View>
      )}
    </WriteLayout>
  );
}

const styles = StyleSheet.create({
  content: { flex: 1, paddingHorizontal: 14, gap: 8 },
  controls: { borderRadius: 21, padding: 5, gap: 4 },
  row: { flexDirection: 'row', alignItems: 'center', justifyContent: 'space-evenly' },
  swatch: { height: 32, width: 32, borderRadius: 16, borderWidth: 2 },
  option: { minHeight: 44, justifyContent: 'center', paddingHorizontal: 6 },
  label: { fontSize: 13, textAlign: 'center' },
  strokes: { gap: 6, paddingTop: 10 },
  strokeLabel: { fontSize: 13 },
  status: { height: 34, justifyContent: 'center' },
  actions: { flexDirection: 'row', justifyContent: 'center', gap: 7 },
});
