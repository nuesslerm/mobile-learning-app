import { useCallback, useRef, useState } from 'react';
import { Platform, type LayoutChangeEvent } from 'react-native';
import { Gesture } from 'react-native-gesture-handler';

import type { GlyphContour } from '../domain/glyphGeometry';
import type { ReferenceStroke } from '../domain/strokeGuide';
import { appendPoint, pointsToPath, type CanvasSize, type Point, type Stroke } from '../domain/strokes';
import { traceGuideValue } from './traceGuideValue';

export type TracingCanvasProps = {
  /** The letter shown faintly underneath, for the finger to follow. */
  glyph: string;
  /** Strokes to render. The parent owns them, so it can refuse one. */
  strokes: readonly Stroke[];
  pen?: { color: string; width: number };
  strokePens?: readonly { color: string; width: number }[];
  /** A finished stroke. The parent decides whether to keep it. */
  onStroke: (stroke: Stroke) => void;
  onSizeChange?: (size: CanvasSize) => void;
  showGuide?: boolean;
  /** Reference strokes already written, drawn faintly behind the ink. */
  completedGuides?: readonly ReferenceStroke[];
  /** The stroke being asked for: drawn as a line with a start dot and an arrow. */
  activeGuide?: ReferenceStroke;
  /** The letter's own outline. Filled instead of drawing the glyph as text, so
   * the printed letter and the stroke guide are the same geometry. */
  outline?: readonly GlyphContour[];
  /** Fraction of the pad used by the font template. */
  templateScale?: number;
  testID?: string;
};

type Input = Pick<TracingCanvasProps, 'onStroke' | 'onSizeChange' | 'activeGuide' | 'strokes'>;

/** What both drawings of the pad share: its size, the finger's stroke and the asked-for stroke in pixels. */
export function useTracingPad({ onStroke, onSizeChange, activeGuide, strokes }: Input) {
  const [size, setSize] = useState<CanvasSize>({ width: 0, height: 0 });
  const [current, setCurrent] = useState<Stroke | null>(null);
  const drawing = useRef<Stroke | null>(null);

  const onLayout = useCallback(
    (event: LayoutChangeEvent) => {
      const { width, height } = event.nativeEvent.layout;
      setSize({ width, height });
      onSizeChange?.({ width, height });
    },
    [onSizeChange]
  );

  const draw = (stroke: Stroke | null) => {
    drawing.current = stroke;
    setCurrent(stroke);
  };
  const extendStroke = (point: Point) => draw(drawing.current ? appendPoint(drawing.current, point) : [point]);
  // onEnd and onFinalize both fire for one release: the first hands the stroke to the parent, the second finds none
  const endStroke = () => {
    const stroke = drawing.current;
    if (stroke === null) return;
    draw(null);
    if (stroke.length > 0) onStroke(stroke);
  };

  // runOnJS(true) keeps every callback on the JS thread: the stroke lives in
  // React state, and a worklet cannot call setState.
  const pan = Gesture.Pan()
    .runOnJS(true)
    .minDistance(0)
    .maxPointers(1)
    .onBegin((event) => draw([{ x: event.x, y: event.y }]))
    .onUpdate((event) => extendStroke({ x: event.x, y: event.y }))
    .onEnd(endStroke)
    .onFinalize(endStroke);

  /** Reference paths are pad fractions; the pad is pixels. */
  const toPad = (point: Point): Point => ({ x: point.x * size.width, y: point.y * size.height });
  const activePath = activeGuide?.points.map(toPad) ?? [];
  const surfaceProps = {
    ...(Platform.OS === 'ios' && process.env.EXPO_PUBLIC_NATIVE_SUITE === '1' ? {
      accessible: true,
      accessibilityLabel: 'Tracing surface',
      accessibilityValue: { text: traceGuideValue(activePath) },
    } : {}),
    // react-native-web writes dataSet as data-* attributes, which the browser tests read
    dataSet: { 'active-guide': activePath.length > 1 ? pointsToPath(activePath) : '', 'ink-count': strokes.length },
  };
  return { size, onLayout, current, pan, toPad, activePath, surfaceProps };
}
