import { Logger } from '@lib/logging';
import { useSkinTheme } from '@lib/skin';
import { Row, Stack } from '@lib/skin/layout';
import { PlacedText, Text } from '@lib/skin/ui';
import { Pressable, View } from 'react-native';

import type { Waterfall, WaterfallJob, WaterfallStep } from '../../domain/ci/ciView';
import { formatDuration } from '../../domain/figures';
import { dotStatusOf, StatusDot } from '../shared/StatusDot';

const LABEL_W = 260;

const axis = (s: number) => (s < 60 ? `${s}s` : s < 3600 ? `${Math.round(s / 60)}m` : `${Math.floor(s / 3600)}h${s % 3600 === 0 ? '' : ` ${Math.round((s % 3600) / 60)}m`}`);

function Ticks({ waterfall }: { waterfall: Waterfall }) {
  const { colors } = useSkinTheme();
  return (
    <>
      {waterfall.ticks.map((tick) => (
        <View key={tick.atS} style={{ position: 'absolute', top: 0, bottom: 0, left: `${tick.pct}%`, width: 1, backgroundColor: colors.borderSubtle }} />
      ))}
    </>
  );
}

function Bar({ left, width, color, height, outline }: { left: number; width: number; color: string; height: number; outline?: string }) {
  return (
    <View
      style={{
        position: 'absolute',
        left: `${left}%`,
        width: `${width}%`,
        minWidth: 2,
        top: '50%',
        height,
        marginTop: -height / 2,
        borderRadius: 2,
        backgroundColor: color,
        borderWidth: outline ? 1.5 : 0,
        borderColor: outline,
      }}
    />
  );
}

function JobRows({ job, waterfall, selected, onSelect }: { job: WaterfallJob; waterfall: Waterfall; selected: string | null; onSelect: (key: string) => void }) {
  const { colors } = useSkinTheme();
  const tone = job.critical ? colors.accentBlue : colors.textMuted;
  return (
    <Stack gap="none" testID={`CiWaterfall-Job-${job.job}`}>
      <Row align="center" gap="none" paddingTop="xs">
        <Row gap="sm" align="center" paddingX="sm" testID={`CiWaterfall-Job-${job.job}-Label`}>
          <View style={{ width: LABEL_W - 16, flexDirection: 'row', alignItems: 'center', gap: 8 }}>
            <StatusDot status={dotStatusOf(job.conclusion)} />
            <View style={{ flex: 1 }}><Text variant="strong" numberOfLines={1}>{job.job}</Text></View>
            <Text variant="muted">{formatDuration(job.durationS)}</Text>
          </View>
        </Row>
        <View style={{ flex: 1, height: 24 }}>
          <Ticks waterfall={waterfall} />
          <Bar left={job.leftPct} width={job.widthPct} color={job.critical ? colors.accentBlue : colors.fillStrong} height={6} />
        </View>
      </Row>
      {job.steps.map((step: WaterfallStep) => {
        const picked = step.key === selected;
        return (
          <Pressable
            key={step.key}
            accessibilityRole="button"
            accessibilityLabel={`${step.name}, ${formatDuration(step.durationS)}`}
            accessibilityState={{ selected: picked }}
            onPress={() => { Logger.info('dashboards.ci.step_picked', { job: step.job, stepNo: step.stepNo }); onSelect(step.key); }}
            testID={`CiWaterfall-Step-${step.key}`}
            style={{ flexDirection: 'row', alignItems: 'center', height: 22, borderRadius: 4, backgroundColor: picked ? colors.translucentFill : 'transparent' }}
          >
            <View style={{ width: LABEL_W, paddingLeft: 28, paddingRight: 8, flexDirection: 'row', alignItems: 'center', gap: 8 }}>
              {/* a pressable with the button role centres its text on the web: this label sets its own alignment */}
              <PlacedText numberOfLines={1} style={{ flex: 1, textAlign: 'left', fontSize: 13, color: colors.textPrimary }}>{step.name}</PlacedText>
              <Text variant="muted">{formatDuration(step.durationS)}</Text>
            </View>
            <View style={{ flex: 1, height: '100%' }}>
              <Ticks waterfall={waterfall} />
              <Bar left={step.leftPct} width={step.widthPct} color={picked ? colors.accentStrong : tone} height={10} outline={picked ? colors.textPrimary : undefined} />
            </View>
          </Pressable>
        );
      })}
    </Stack>
  );
}

/** Jobs as row groups, steps as bars on one time axis; the critical path's jobs in the accent, the rest muted. */
export function WaterfallChart({ waterfall, selected, onSelect }: { waterfall: Waterfall; selected: string | null; onSelect: (key: string) => void }) {
  return (
    <Stack gap="none" testID="CiWaterfall">
      <Row align="center" gap="none">
        <View style={{ width: LABEL_W }}><Text variant="muted" caps>Job / step</Text></View>
        <View style={{ flex: 1, height: 18 }} testID="CiWaterfall-Axis">
          {waterfall.ticks.map((tick) => (
            <View key={tick.atS} style={tick.pct > 85 ? { position: 'absolute', right: `${100 - tick.pct}%`, top: 0 } : { position: 'absolute', left: `${tick.pct}%`, top: 0 }}>
              <Text variant="muted">{axis(tick.atS)}</Text>
            </View>
          ))}
        </View>
      </Row>
      {waterfall.jobs.map((job) => <JobRows key={job.job} job={job} waterfall={waterfall} selected={selected} onSelect={onSelect} />)}
    </Stack>
  );
}
