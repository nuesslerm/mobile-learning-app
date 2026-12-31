import { useSkinTheme } from '@lib/skin';
import { StyleSheet, View } from 'react-native';
import { GestureDetector } from 'react-native-gesture-handler';
import Svg, { Circle, Path, Polygon } from 'react-native-svg';

import {
  pointsToPath,
  pointsToSmoothPath,
} from '../domain/strokes';

import { GuideGlyph } from './GuideGlyph';
import { arrowPoints, outlinePath } from './tracingPaths';
import { useTracingPad, type TracingCanvasProps } from './useTracingPad';

const STROKE_WIDTH = 8;
const GUIDE_WIDTH = 10;
const TEMPLATE_SCALE = 0.82;

/**
 * The writing pad: a faint guide letter, the stroke being asked for drawn over
 * it, and the learner's ink on top.
 *
 * The glyph is the font's own rather than traced outline data -- Tamil ships
 * with the system on both platforms, so a 247-letter course needs no vector
 * assets. The reference strokes on top are what the validator scores against,
 * so what is shown and what is marked are the same line.
 *
 * The in-progress stroke is local state and only reaches the parent on
 * release: lifting every finger sample would re-render the whole screen at
 * touch rate.
 */
export function TracingCanvasSvg({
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
}: TracingCanvasProps): React.ReactElement {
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
          <Svg width="100%" height="100%">
            {showGuide && outline ? (
              <Path
                testID={`${testID}Outline`}
                d={outlinePath(outline, size)}
                fill={colors.textPrimary}
                // Nonzero, like the font: these contours overlap, and even-odd
                // turns every overlap into a hole through the letter.
                fillRule="nonzero"
                opacity={0.12}
              />
            ) : null}

            {(completedGuides ?? []).map((stroke, index) => (
              <Path
                key={`done-${index}`}
                // The polyline, not a smoothed curve: this is the line the
                // stroke is marked against, and rounding its corners for
                // display made tracing it exactly score 67% on ட.
                d={pointsToPath(stroke.points.map(toPad))}
                stroke={guideColor}
                strokeWidth={GUIDE_WIDTH}
                strokeLinecap="round"
                strokeLinejoin="round"
                fill="none"
                opacity={0.15}
              />
            ))}

            {activePath.length > 1 ? (
              <Path
                testID={`${testID}ActiveGuide`}
                d={pointsToPath(activePath)}
                stroke={guideColor}
                strokeWidth={GUIDE_WIDTH}
                strokeLinecap="round"
                strokeLinejoin="round"
                fill="none"
                opacity={0.35}
              />
            ) : null}
            {activeStart ? (
              <Circle
                testID={`${testID}StartDot`}
                cx={activeStart.x}
                cy={activeStart.y}
                r={7}
                fill={guideColor}
              />
            ) : null}
            {activeEnd && activePrevious ? (
              <Polygon
                testID={`${testID}DirectionArrow`}
                points={arrowPoints(activePrevious, activeEnd)}
                fill={guideColor}
              />
            ) : null}

            {strokes.map((stroke, index) => (
              <Path
                key={index}
                d={pointsToSmoothPath(stroke)}
                stroke={strokePens?.[index]?.color ?? inkColor}
                strokeWidth={strokePens?.[index]?.width ?? STROKE_WIDTH}
                strokeLinecap="round"
                strokeLinejoin="round"
                fill="none"
              />
            ))}
            {current ? (
              <Path
                d={pointsToSmoothPath(current)}
                stroke={pen?.color ?? inkColor}
                strokeWidth={pen?.width ?? STROKE_WIDTH}
                strokeLinecap="round"
                strokeLinejoin="round"
                fill="none"
              />
            ) : null}
          </Svg>
        </View>
      </GestureDetector>
    </View>
  );
}

// 9 points is the design system's radius 4.
const styles = StyleSheet.create({
  pad: { borderRadius: 9, overflow: 'hidden', borderWidth: 1 },
  fill: { flex: 1 },
});
