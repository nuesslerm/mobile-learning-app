import { Logger } from '@lib/logging';
import { Row } from '@lib/skin/layout';
import { RangePills, Text } from '@lib/skin/ui';
import { View } from 'react-native';

import { countIn, rangeForSpan, spansFor, type BucketRange, type Strip } from '../../domain/timeWindow';

import { WindowStrip } from './WindowStrip';

/** The window a tab shows, and the span pill that set it (null after a pick on the strip). */
export interface WindowPick {
  range: BucketRange | null;
  span: string | null;
}

export const WHOLE: WindowPick = { range: null, span: 'all' };

/** On a phone a row of range pills, from a tablet up the strip with its draggable window. */
export function WindowControl({ strip, pick, onPick, compact, noun, testID }: { strip: Strip; pick: WindowPick; onPick: (pick: WindowPick) => void; compact: boolean; noun: string; testID: string }) {
  if (!compact) return <WindowStrip strip={strip} range={pick.range} onChange={(range) => onPick({ range, span: null })} noun={noun} testID={testID} />;
  const spans = spansFor(strip);
  return (
    <Row align="center" gap="sm" testID={testID}>
      <View style={{ flex: 1 }}>
        <RangePills
          options={spans.map((s) => ({ value: s.id, label: s.label }))}
          value={pick.span}
          accessibilityLabel="Time range"
          onChange={(id) => {
            const span = spans.find((s) => s.id === id);
            Logger.info('dashboards.window.span_picked', { testID, span: id });
            onPick({ range: rangeForSpan(strip, span?.seconds ?? null), span: id });
          }}
          testID={`${testID}-Range`}
        />
      </View>
      <Text variant="muted" testID={`${testID}-Count`}>{`${countIn(strip, pick.range)} ${noun}`}</Text>
    </Row>
  );
}
