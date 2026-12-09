import { useSkinTheme } from '@lib/skin';
import { View } from 'react-native';
import Svg, { Polyline } from 'react-native-svg';

const VIEW_H = 100;

/** Values in order as one thin line, scaled to its own range; drawn in a view box, so it needs no measured width. */
export function Sparkline({ values, width = 72, height = 24, testID }: { values: readonly number[]; width?: number | '100%'; height?: number; testID: string }) {
  const { colors } = useSkinTheme();
  const lo = Math.min(...values);
  const hi = Math.max(...values);
  const span = hi - lo;
  const points = values
    .map((v, i) => {
      const x = values.length === 1 ? 50 : (i / (values.length - 1)) * 100;
      const y = span === 0 ? VIEW_H / 2 : VIEW_H - 8 - ((v - lo) / span) * (VIEW_H - 16);
      return `${x.toFixed(2)},${y.toFixed(2)}`;
    })
    .join(' ');
  return (
    <View style={{ width, height }} testID={testID} accessible accessibilityLabel={`${values.length} points`}>
      {values.length < 2 ? null : (
        <Svg width="100%" height="100%" viewBox={`0 0 100 ${VIEW_H}`} preserveAspectRatio="none">
          <Polyline points={points} fill="none" stroke={colors.accentBlue} strokeWidth={1.5} vectorEffect="non-scaling-stroke" strokeLinejoin="round" />
        </Svg>
      )}
    </View>
  );
}
