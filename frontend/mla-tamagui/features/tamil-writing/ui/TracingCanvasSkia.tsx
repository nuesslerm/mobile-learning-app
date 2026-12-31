import { LoadSkiaWeb, WithSkiaWeb } from './skiaWeb';
import {
  Canvas,
  Circle,
  Path,
  Skia,
  type SkPath,
} from '@shopify/react-native-skia';
import { useSkinTheme } from '@lib/skin';
import { Stack, Text } from '@lib/skin/layout';
import {
  type ComponentProps,
  createContext,
  useContext,
  useSyncExternalStore,
} from 'react';
import { Platform, StyleSheet, View } from 'react-native';
import { GestureDetector } from 'react-native-gesture-handler';

import {
  pointsToPath,
  pointsToSmoothPath,
  type Point,
} from '../domain/strokes';

import { GuideGlyph } from './GuideGlyph';
import { arrowPoints, outlinePath } from './tracingPaths';
import { useTracingPad, type TracingCanvasProps } from './useTracingPad';

const STROKE_WIDTH = 8;
const GUIDE_WIDTH = 10;
const TEMPLATE_SCALE = 0.82;

// The web path is a CanvasKit WASM bundle loaded by LoadSkiaWeb, the same way
// the charts-spike probe does: kick the fetch off at module scope on the
// client, and let WithSkiaWeb's lazy loader await the shared promise. The SSR
// pass runs in Node, so it never calls LoadSkiaWeb and renders the fallback.
const SKIA_WASM_BASE =
  'https://cdn.jsdelivr.net/npm/canvaskit-wasm@0.41.0/bin/full';

// `window` also exists on React Native, where LoadSkiaWeb is a stub that throws.
if (Platform.OS === 'web' && typeof window !== 'undefined') {
  void LoadSkiaWeb({
    locateFile: (file) => `${SKIA_WASM_BASE}/${file}`,
  });
}

function Fallback() {
  return (
    <Stack padding={18} testID="TamilTracingCanvasLoading">
      <Text>Loading Skia…</Text>
    </Stack>
  );
}
const FALLBACK = <Fallback />;

/** Never fires: the value flips once, when the client takes over rendering. */
const subscribeNever = () => () => {};

function useHydrated(): boolean {
  return useSyncExternalStore(
    subscribeNever,
    () => true,
    () => false
  );
}

/** The flow harness's WithSkiaWeb renders the loaded component without
 * componentProps, so the body reads the props from context, which the wrapper
 * always provides. */
const TracingCanvasPropsContext = createContext<TracingCanvasProps | null>(null);

/** Skia types carry no testID; the flow harness's stub reads it off the props,
 * and the real renderers spread extra props through harmlessly. */
type TestablePathProps = ComponentProps<typeof Path> & { testID?: string };
type TestableCircleProps = ComponentProps<typeof Circle> & { testID?: string };

function TestablePath(props: TestablePathProps): React.ReactElement {
  return <Path {...props} />;
}

function TestableCircle(props: TestableCircleProps): React.ReactElement {
  return <Circle {...props} />;
}

/** MakeFromSVGString returns null for a malformed path; ours are built from
 * points, so a null is a bug worth throwing over. */
function makePath(d: string): SkPath {
  const path = Skia.Path.MakeFromSVGString(d);
  if (!path) {
    throw new Error(`TracingCanvasSkia: invalid path ${d}`);
  }
  return path;
}

/**
 * The writing pad drawn by Skia instead of SVG: the same props, the same
 * gesture, the same data attributes on the surface. On web the canvas is
 * mounted behind WithSkiaWeb so CanvasKit can load; the Canvas itself renders
 * the outline, guide, active guide, start dot and ink as paths.
 */
export function TracingCanvasSkia(props: TracingCanvasProps): React.ReactElement {
  const hydrated = useHydrated();

  return (
    <TracingCanvasPropsContext.Provider value={props}>
      {Platform.OS === 'web' ? (
        hydrated ? (
          <WithSkiaWeb getComponent={getSkiaCanvas} fallback={FALLBACK} />
        ) : (
          FALLBACK
        )
      ) : (
        <SkiaTracingCanvas />
      )}
    </TracingCanvasPropsContext.Provider>
  );
}

const getSkiaCanvas = (): Promise<{ default: typeof SkiaTracingCanvas }> =>
  Promise.resolve({ default: SkiaTracingCanvas });

function SkiaTracingCanvas(): React.ReactElement {
  const props = useContext(TracingCanvasPropsContext);
  if (!props) {
    throw new Error('TracingCanvasSkia: rendered without a props provider');
  }
  const {
    glyph,
    strokes,
    pen,
    strokePens,
    onStroke,
    onSizeChange,
    showGuide = true,
    completedGuides,
    activeGuide,
    outline,
    templateScale = TEMPLATE_SCALE,
    testID = 'TamilTracingCanvas',
  } = props;

  const { colors } = useSkinTheme();
  const inkColor = colors.accentBlue;
  const guideColor = colors.statusGreen;
  const { size, onLayout, current, pan, toPad, activePath, surfaceProps } = useTracingPad({ onStroke, onSizeChange, activeGuide, strokes });
  const activeStart = activePath[0];
  const activeEnd = activePath[activePath.length - 1];
  const activePrevious = activePath[activePath.length - 2];

  return (
    <View
      testID={testID}
      style={[styles.pad, styles.fill, { borderColor: colors.borderSubtle, backgroundColor: colors.bgGroup }]}
      onLayout={onLayout}
    >
      {showGuide && !outline ? (
        <GuideGlyph
          glyph={glyph}
          width={size.width}
          height={size.height}
          scale={templateScale}
          testID={testID}
        />
      ) : null}

      <GestureDetector gesture={pan}>
        <View
          style={styles.fill}
          testID={`${testID}Surface`}
          {...surfaceProps}
        >
          <Canvas>
            {showGuide && outline ? (
              <TestablePath
                testID={`${testID}Outline`}
                path={makePath(outlinePath(outline, size))}
                color={colors.textPrimary}
                style="fill"
                fillType="winding"
                opacity={0.12}
              />
            ) : null}

            {(completedGuides ?? []).map((stroke, index) => (
              <TestablePath
                key={`done-${index}`}
                // The polyline, not a smoothed curve: this is the line the
                // stroke is marked against, and rounding its corners for
                // display made tracing it exactly score 67% on ட.
                path={makePath(pointsToPath(stroke.points.map(toPad)))}
                color={guideColor}
                strokeWidth={GUIDE_WIDTH}
                style="stroke"
                strokeCap="round"
                strokeJoin="round"
                opacity={0.15}
              />
            ))}

            {activePath.length > 1 ? (
              <TestablePath
                testID={`${testID}ActiveGuide`}
                path={makePath(pointsToPath(activePath))}
                color={guideColor}
                strokeWidth={GUIDE_WIDTH}
                style="stroke"
                strokeCap="round"
                strokeJoin="round"
                opacity={0.35}
              />
            ) : null}
            {activeStart ? (
              <TestableCircle
                testID={`${testID}StartDot`}
                cx={activeStart.x}
                cy={activeStart.y}
                r={7}
                color={guideColor}
              />
            ) : null}
            {activeEnd && activePrevious ? (
              <TestablePath
                testID={`${testID}DirectionArrow`}
                path={makePath(arrowPath(activePrevious, activeEnd))}
                color={guideColor}
                style="fill"
              />
            ) : null}

            {strokes.map((stroke, index) => (
              <TestablePath
                key={index}
                path={makePath(pointsToSmoothPath(stroke))}
                color={strokePens?.[index]?.color ?? inkColor}
                strokeWidth={strokePens?.[index]?.width ?? STROKE_WIDTH}
                style="stroke"
                strokeCap="round"
                strokeJoin="round"
              />
            ))}
            {current ? (
              <TestablePath
                path={makePath(pointsToSmoothPath(current))}
                color={pen?.color ?? inkColor}
                strokeWidth={pen?.width ?? STROKE_WIDTH}
                style="stroke"
                strokeCap="round"
                strokeJoin="round"
              />
            ) : null}
          </Canvas>
        </View>
      </GestureDetector>
    </View>
  );
}

/** The direction arrow as a fillable path (Skia has no Polygon primitive). */
function arrowPath(from: Point, tip: Point): string {
  const [tipPoint, left, right] = arrowPoints(from, tip)
    .split(' ')
    .map((pair) => pair.split(','));
  if (!tipPoint || !left || !right) return '';
  return `M ${tipPoint[0]} ${tipPoint[1]} L ${left[0]} ${left[1]} L ${right[0]} ${right[1]} Z`;
}

// 9 points is the design system's radius 4.
const styles = StyleSheet.create({
  pad: { borderRadius: 9, overflow: 'hidden', borderWidth: 1 },
  fill: { flex: 1 },
});
