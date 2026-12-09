import { useSkinTheme } from '@lib/skin';
import { View } from 'react-native';

import type { JourneyTrend } from '../../domain/perf/perfView';

const HEIGHT = 84;
const DOTS = 48;

/** One bar per run, the average as a solid line, the previous window's average dotted, the typical range as a band. */
export function RunBars({ trend, testID }: { trend: JourneyTrend; testID: string }) {
  const { colors } = useSkinTheme();
  const values = trend.runs.map((r) => r.value);
  const top = Math.max(1, ...values, trend.previousAverage ?? 0, trend.band?.high ?? 0) * 1.1;
  const at = (value: number) => `${Math.min(100, (value / top) * 100)}%` as const;
  return (
    <View style={{ height: HEIGHT }} testID={testID}>
      {trend.band ? (
        <View testID={`${testID}-Band`} style={{ position: 'absolute', left: 0, right: 0, bottom: at(trend.band.low), height: at(trend.band.high - trend.band.low), backgroundColor: colors.translucentFill }} />
      ) : null}
      <View style={{ flexDirection: 'row', alignItems: 'flex-end', height: '100%', gap: 2 }}>
        {trend.runs.map((run) => (
          <View key={run.runId} testID={`${testID}-Bar-${run.runId}`} style={{ flex: 1, height: at(run.value), minHeight: 2, backgroundColor: colors.accentBlue, borderTopLeftRadius: 2, borderTopRightRadius: 2 }} />
        ))}
      </View>
      {trend.average !== null ? (
        <View testID={`${testID}-Average`} style={{ position: 'absolute', left: 0, right: 0, bottom: at(trend.average), height: 0, borderTopWidth: 1.5, borderTopColor: colors.textPrimary }} />
      ) : null}
      {trend.previousAverage !== null ? (
        <View testID={`${testID}-Previous`} style={{ position: 'absolute', left: 0, right: 0, bottom: at(trend.previousAverage), height: 1.5, flexDirection: 'row' }}>
          {Array.from({ length: DOTS }, (_, i) => (
            <View key={i} style={{ flex: 1, backgroundColor: i % 2 === 0 ? colors.textMuted : 'transparent' }} />
          ))}
        </View>
      ) : null}
    </View>
  );
}
