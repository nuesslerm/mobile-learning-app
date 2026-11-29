/**
 * Screenshot history + comparison viewer for one golden test case, opened by
 * tapping a row in `GoldenScreenshotsList` (see `ServiceReportScreen.tsx`).
 * Modeled on GitHub's PR image-diff UX: a run picker across historical
 * captures of the same case, three comparison modes (Swipe — drag a divider
 * to reveal baseline vs. actual, matching GitHub's "Swipe" mode and this
 * feature's "onion style left/right swipe" ask; Overlay — a transparent
 * blend with a draggable opacity slider, GitHub's "Onion Skin"; Side by
 * side — two images), and a comment thread scoped to the selected capture.
 *
 * Comparison dragging uses plain `PanResponder` + component state rather than
 * Reanimated — this is a low-frequency, non-hot-path gesture (a single
 * modal's compare slider, not a scroll/list interaction), so the extra
 * worklet/shared-value machinery would add ceremony without a real benefit.
 */

import { Logger } from '@lib/logging';
import {
  buildScreenshotKey,
  type GoldenScreenshotHistoryEntry,
} from '../domain';
import { useSkin } from '@lib/skin';
import * as React from 'react';
import {
  Image,
  type ImageErrorEvent,
  PanResponder,
  Pressable,
  ScrollView,
  View,
} from 'react-native';

import { useGoldenScreenshotComments } from '../state/useGoldenScreenshotComments';

const COMPARE_HEIGHT = 320;

export type GoldenScreenshotViewerState = {
  pkgName: string;
  suite: string;
  name: string;
} | null;

type CompareMode = 'swipe' | 'overlay' | 'side-by-side';
const COMPARE_TABS: readonly { value: CompareMode; label: string }[] = [
  { value: 'swipe', label: 'Swipe' },
  { value: 'overlay', label: 'Overlay' },
  { value: 'side-by-side', label: 'Side by side' },
];

/**
 * A horizontal drag value in `[0, 1]`, driven by touch delta from the pixel
 * position the gesture started at (not absolute screen position) — so the
 * caller never needs the container's page offset, only its width.
 */
function useDragSlider(
  widthRef: React.MutableRefObject<number>,
  initial: number
) {
  const [value, setValue] = React.useState(initial);
  const valueRef = React.useRef(value);
  valueRef.current = value;
  const startPixelRef = React.useRef(0);

  const panResponder = React.useRef(
    PanResponder.create({
      onStartShouldSetPanResponder: () => true,
      onMoveShouldSetPanResponder: () => true,
      onPanResponderGrant: () => {
        startPixelRef.current = valueRef.current * widthRef.current;
      },
      onPanResponderMove: (_evt, gestureState) => {
        const w = widthRef.current;
        if (w <= 0) return;
        const nextPixel = Math.min(
          w,
          Math.max(0, startPixelRef.current + gestureState.dx)
        );
        setValue(nextPixel / w);
      },
    })
  ).current;

  return { value, panResponder };
}

function ImageCompareArea({
  mode,
  baselineUri,
  actualUri,
}: {
  mode: CompareMode;
  baselineUri?: string;
  actualUri?: string;
}) {
  const skin = useSkin();
  const widthRef = React.useRef(0);
  const [, forceLayoutUpdate] = React.useState(0);
  const { value, panResponder } = useDragSlider(widthRef, 0.5);

  if (!baselineUri && !actualUri) {
    return (
      <skin.Text variant="muted" testID="GoldenScreenshotViewer-Compare-Empty">
        No images captured for this run.
      </skin.Text>
    );
  }

  const imageFailed =
    (side: 'baseline' | 'actual') =>
    (e: ImageErrorEvent) => {
      Logger.warn('service_report.golden_image_failed', {
        side,
        mode,
        error: e.nativeEvent.error,
      });
    };

  if (mode === 'side-by-side') {
    return (
      <View
        style={{ gap: 8, height: COMPARE_HEIGHT }}
        testID="GoldenScreenshotViewer-Compare-SideBySide"
      >
        <skin.Stack
          gap="xs"
          testID="GoldenScreenshotViewer-Compare-SideBySide-Baseline"
        >
          <skin.Text
            variant="muted"
            testID="GoldenScreenshotViewer-Compare-SideBySide-BaselineLabel"
          >
            Baseline
          </skin.Text>
          {baselineUri ? (
            <Image
              source={{ uri: baselineUri }}
              resizeMode="contain"
              style={{ flex: 1 }}
              onError={imageFailed('baseline')}
              testID="GoldenScreenshotViewer-Compare-Baseline"
            />
          ) : (
            <skin.Text
              variant="muted"
              testID="GoldenScreenshotViewer-Compare-SideBySide-BaselineNone"
            >
              (none)
            </skin.Text>
          )}
        </skin.Stack>
        <skin.Stack
          gap="xs"
          testID="GoldenScreenshotViewer-Compare-SideBySide-ActualBox"
        >
          <skin.Text
            variant="muted"
            testID="GoldenScreenshotViewer-Compare-SideBySide-ActualLabel"
          >
            Actual
          </skin.Text>
          {actualUri ? (
            <Image
              source={{ uri: actualUri }}
              resizeMode="contain"
              style={{ flex: 1 }}
              onError={imageFailed('actual')}
              testID="GoldenScreenshotViewer-Compare-Actual"
            />
          ) : (
            <skin.Text
              variant="muted"
              testID="GoldenScreenshotViewer-Compare-SideBySide-ActualNone"
            >
              (none)
            </skin.Text>
          )}
        </skin.Stack>
      </View>
    );
  }

  return (
    <skin.Stack
      gap="sm"
      testID={
            mode === 'swipe'
              ? 'GoldenScreenshotViewer-Compare-Swipe'
              : 'GoldenScreenshotViewer-Compare-Overlay'
          }
    >
      <View
        style={{ height: COMPARE_HEIGHT }}
        onLayout={(e) => {
          widthRef.current = e.nativeEvent.layout.width;
          forceLayoutUpdate((n) => n + 1);
        }}
        testID="GoldenScreenshotViewer-Compare-Viewport"
      >
        {baselineUri ? (
          <Image
            source={{ uri: baselineUri }}
            resizeMode="contain"
            style={{
              position: 'absolute',
              left: 0,
              top: 0,
              height: '100%',
              width: '100%',
            }}
            onError={imageFailed('baseline')}
            testID="GoldenScreenshotViewer-Compare-Baseline"
          />
        ) : null}
        {actualUri && mode === 'swipe' ? (
          <View
            style={{ width: widthRef.current * value }}
            testID="GoldenScreenshotViewer-Compare-SwipeClip"
          >
            <Image
              source={{ uri: actualUri }}
              resizeMode="contain"
              style={{ width: widthRef.current, height: COMPARE_HEIGHT }}
              onError={imageFailed('actual')}
              testID="GoldenScreenshotViewer-Compare-Actual"
            />
          </View>
        ) : null}
        {actualUri && mode === 'overlay' ? (
          <Image
            source={{ uri: actualUri }}
            resizeMode="contain"
            style={{
              position: 'absolute',
              left: 0,
              top: 0,
              height: '100%',
              width: '100%',
              opacity: value,
            }}
            onError={imageFailed('actual')}
            testID="GoldenScreenshotViewer-Compare-Actual"
          />
        ) : null}
        {mode === 'swipe' ? (
          <View
            {...panResponder.panHandlers}
            style={{ left: Math.max(0, widthRef.current * value - 12) }}
            testID="GoldenScreenshotViewer-Compare-Handle"
          >
            <View testID="GoldenScreenshotViewer-Compare-HandleBar" />
          </View>
        ) : null}
      </View>
      {mode === 'overlay' ? (
        <View
          {...panResponder.panHandlers}
          testID="GoldenScreenshotViewer-Compare-OpacitySlider"
        >
          <View testID="GoldenScreenshotViewer-Compare-OpacitySlider-Track">
            <View
              style={{ width: `${value * 100}%` }}
              testID="GoldenScreenshotViewer-Compare-OpacitySlider-Fill"
            />
          </View>
        </View>
      ) : null}
      <skin.Text variant="muted" testID="GoldenScreenshotViewer-Compare-Caption">
        {mode === 'swipe'
          ? 'Drag the divider to reveal baseline vs. actual'
          : `Actual opacity ${Math.round(value * 100)}% — drag to blend`}
      </skin.Text>
    </skin.Stack>
  );
}

function RunSelector({
  history,
  selectedIndex,
  onSelect,
}: {
  history: GoldenScreenshotHistoryEntry[];
  selectedIndex: number;
  onSelect: (index: number) => void;
}) {
  const skin = useSkin();
  return (
    <ScrollView
      horizontal
      showsHorizontalScrollIndicator={false}
      testID="GoldenScreenshotViewer-RunSelector"
    >
      <skin.Stack gap="sm" testID="GoldenScreenshotViewer-RunSelector-Row">
        {history.map((entry, index) => (
          <Pressable
            key={entry.generatedAt}
            onPress={() => {
              onSelect(index);
            }}
            testID={`GoldenScreenshotViewer-RunSelector-Run-${index}`}
          >
            <skin.Badge
              label={entry.generatedAt}
              tone={index === selectedIndex ? 'neutral' : 'outline'}
              testID={`GoldenScreenshotViewer-RunSelector-Run-${index}-Badge`}
            />
          </Pressable>
        ))}
      </skin.Stack>
    </ScrollView>
  );
}

function CommentsSection({
  screenshotKey,
}: {
  screenshotKey: string | undefined;
}) {
  const skin = useSkin();
  const comments = useGoldenScreenshotComments(screenshotKey);
  const [author, setAuthor] = React.useState('');
  const [commentText, setCommentText] = React.useState('');
  const [posting, setPosting] = React.useState(false);
  const [postError, setPostError] = React.useState<string | undefined>();

  const submit = React.useCallback(() => {
    const trimmed = commentText.trim();
    if (!trimmed) return;
    setPosting(true);
    setPostError(undefined);
    comments
      .post({ author: author.trim() || undefined, commentText: trimmed })
      .then((result) => {
        setPosting(false);
        if (result.ok) {
          setCommentText('');
          Logger.info('service_report.comment_posted');
        } else {
          setPostError(result.error);
        }
      })
      .catch((err: unknown) => {
        setPosting(false);
        Logger.error('service_report.comment_post_unexpected_error', { err });
        setPostError(err instanceof Error ? err.message : String(err));
      });
  }, [author, commentText, comments]);

  return (
    <skin.Stack gap="sm" testID="GoldenScreenshotViewer-Comments">
      <skin.Text variant="strong" testID="GoldenScreenshotViewer-Comments-Title">
        Comments
      </skin.Text>

      {comments.status === 'loading' ? (
        <skin.Text variant="muted" testID="GoldenScreenshotViewer-Comments-Loading">
          Loading comments…
        </skin.Text>
      ) : comments.status === 'not-configured' ? (
        <skin.Text
          variant="muted"
          testID="GoldenScreenshotViewer-Comments-NotConfigured"
        >
          {comments.reason}
        </skin.Text>
      ) : comments.status === 'unreachable' ? (
        <skin.Text
          variant="muted"
          testID="GoldenScreenshotViewer-Comments-Unreachable"
        >
          {comments.error}
        </skin.Text>
      ) : comments.comments.length === 0 ? (
        <skin.Text variant="muted" testID="GoldenScreenshotViewer-Comments-Empty">
          No comments yet.
        </skin.Text>
      ) : (
        <skin.Stack gap="sm" testID="GoldenScreenshotViewer-Comments-List">
          {comments.comments.map((comment) => (
            <skin.Stack
              key={comment.id}
              gap={2}
              testID={`GoldenScreenshotViewer-Comments-Item-${comment.id}`}
            >
              <skin.Stack
                gap="sm"
                testID={`GoldenScreenshotViewer-Comments-Item-${comment.id}-Header`}
              >
                <skin.Text
                  variant="strong"
                  testID={`GoldenScreenshotViewer-Comments-Item-${comment.id}-Author`}
                >
                  {comment.author || 'anonymous'}
                </skin.Text>
                <skin.Text
                  variant="muted"
                  testID={`GoldenScreenshotViewer-Comments-Item-${comment.id}-CreatedAt`}
                >
                  {comment.createdAt}
                </skin.Text>
              </skin.Stack>
              <skin.Text
                testID={`GoldenScreenshotViewer-Comments-Item-${comment.id}-Text`}
              >
                {comment.commentText}
              </skin.Text>
            </skin.Stack>
          ))}
        </skin.Stack>
      )}

      {comments.status === 'not-configured' ? null : (
        <skin.Stack gap="sm" testID="GoldenScreenshotViewer-Comments-Form">
          <skin.Textarea
            testID="GoldenScreenshotViewer-Comments-AuthorInput"
            placeholder="Your name (optional)"
            value={author}
            onChangeText={setAuthor}
            rows={1}
          />
          <skin.Textarea
            testID="GoldenScreenshotViewer-Comments-BodyInput"
            placeholder="Add a comment…"
            value={commentText}
            onChangeText={setCommentText}
          />
          {postError ? (
            <skin.Text
              variant="muted"
              testID="GoldenScreenshotViewer-Comments-PostError"
            >
              {postError}
            </skin.Text>
          ) : null}
          <skin.Button
            label={posting ? 'Posting…' : 'Post comment'}
            size="regular"
            onPress={submit}
            disabled={posting || commentText.trim().length === 0}
            testID="GoldenScreenshotViewer-Comments-PostButton"
          />
        </skin.Stack>
      )}
    </skin.Stack>
  );
}

function GoldenScreenshotViewer({
  state,
  history,
  onClose,
}: {
  state: GoldenScreenshotViewerState;
  history: GoldenScreenshotHistoryEntry[];
  onClose: () => void;
}) {
  const skin = useSkin();
  const [selectedIndex, setSelectedIndex] = React.useState(0);
  const [mode, setMode] = React.useState<CompareMode>('swipe');
  // Reset to the latest run and default mode each time a different case opens.
  React.useEffect(() => {
    setSelectedIndex(0);
    setMode('swipe');
  }, [state?.pkgName, state?.suite, state?.name]);

  const selected = history[selectedIndex];
  const screenshotKey =
    state && selected
      ? buildScreenshotKey(state.suite, state.name, selected.generatedAt)
      : undefined;

  return (
    <skin.ContentDialog
      open={state !== null}
      onOpenChange={(next) => {
        if (!next) onClose();
      }}
      title={state ? `${state.suite} — ${state.name}` : ''}
      maxContentHeight={520}
      testID="GoldenScreenshotViewer"
    >
      {history.length === 0 ? (
        <skin.Text variant="muted" testID="GoldenScreenshotViewer-Empty">
          No captured runs for this test case yet.
        </skin.Text>
      ) : (
        <skin.Stack gap="md" testID="GoldenScreenshotViewer-Body">
          <RunSelector history={history} selectedIndex={selectedIndex} onSelect={setSelectedIndex} />
          <skin.Tabs
            tabs={COMPARE_TABS}
            value={mode}
            onValueChange={(next) => {
              const tab = COMPARE_TABS.find(({ value }) => value === next);
              if (tab) setMode(tab.value);
            }}
            testID="GoldenScreenshotViewer-Tabs"
          />
          <ImageCompareArea mode={mode} baselineUri={selected?.testCase.baselineImageUrl} actualUri={selected?.testCase.actualImageUrl} />
          <CommentsSection screenshotKey={screenshotKey} />
        </skin.Stack>
      )}
    </skin.ContentDialog>
  );
}

export { GoldenScreenshotViewer };
