import type { CiRunJob, CiRunLevels, CiRunTarget } from '@db/ci-store';
import { Logger } from '@lib/logging';
import { useSkinTheme } from '@lib/skin';
import { Stack, Text } from '@lib/skin/layout';
import { PlacedText, Text as SelectableText } from '@lib/skin/ui';
import { useState, type ReactNode } from 'react';
import { Pressable, View } from 'react-native';
import Svg, { Polygon, Polyline } from 'react-native-svg';

import { clockOf, loadOf, neverStarted, place, targetsMatching, type TimeView } from '../../../domain/ci/runTimeline';
import { formatDuration } from '../../../domain/figures';

import { idleSentence } from './loadWords';
import { usePhaseColors } from './phases';
import { Track } from './Track';

const CURVE = 32;
const OUTCOMES: Record<string, string> = { ran: 'ran', replayed: 'from cache', failed: 'failed', missing: 'no result' };

/** A curve of one reading over the time in view, from zero to `top`. */
function Curve({ atS, values, top, view, color, testID }: { atS: readonly number[]; values: readonly number[]; top: number; view: TimeView; color: string; testID: string }) {
  const [width, setWidth] = useState(0);
  const x = (s: number) => ((s - view.fromS) / (view.toS - view.fromS)) * width;
  const points = values.map((v, i) => `${x(atS[i] ?? 0).toFixed(1)},${(CURVE - 1 - (Math.min(v, top) / top) * (CURVE - 2)).toFixed(1)}`);
  const ends = [x(atS.at(-1) ?? 0), x(atS[0] ?? 0)].map((end) => `${end.toFixed(1)},${CURVE}`);
  return (
    <View style={{ height: CURVE, overflow: 'hidden' }} onLayout={(e) => setWidth(e.nativeEvent.layout.width)} testID={testID}>
      {width === 0 ? null : (
        <Svg width={width} height={CURVE}>
          <Polygon points={[...points, ...ends].join(' ')} fill={color} fillOpacity={0.18} />
          <Polyline points={points.join(' ')} fill="none" stroke={color} strokeWidth={1.5} />
        </Svg>
      )}
    </View>
  );
}

function Why({ target }: { target: CiRunTarget }) {
  const { reason } = target;
  const unnamed = reason ? reason.changedCount - reason.changed.length : 0;
  return (
    <Stack gap="none" testID="RunTarget-Detail">
      <Text variant="small">{reason ? `Ran because ${reason.why}.` : 'Why it ran was not kept.'}</Text>
      {reason?.changed.map((file) => <SelectableText key={file} variant="code" selectable>{file}</SelectableText>)}
      {unnamed > 0 ? <Text variant="muted">{`and ${unnamed} more`}</Text> : null}
      <SelectableText variant="muted" selectable>{`Inputs ${target.hash}${target.cpuS === null ? '' : ` · ${formatDuration(target.cpuS)} of CPU`}${reason?.expectedS == null ? '' : ` · planned as ${formatDuration(reason.expectedS)}`}`}</SelectableText>
    </Stack>
  );
}

function TargetRow({ target, view, compact, open, onPress }: { target: CiRunTarget; view: TimeView; compact: boolean; open: boolean; onPress: () => void }) {
  const { colors } = useSkinTheme();
  const { tests: ran } = usePhaseColors();
  const { fromS, toS } = target;
  const timed = fromS !== null && toS !== null;
  const at = timed ? place(fromS, toS, view) : null;
  const length = timed ? formatDuration(toS - fromS) : '-';
  const failed = target.outcome === 'failed';
  const textColor = failed ? colors.dangerText : colors.textMuted;
  const barColor = { failed: colors.statusRed, replayed: colors.textMuted }[target.outcome] ?? ran;
  const outcome = OUTCOMES[target.outcome] ?? target.outcome;
  return (
    <Stack gap="none">
      <Pressable
        accessibilityRole="button"
        accessibilityLabel={`${target.target}, ${outcome}, ${length}`}
        aria-expanded={open}
        onPress={onPress}
        testID={`RunTarget-${target.target}`}
        style={{ borderRadius: 4, backgroundColor: open ? colors.translucentFill : 'transparent' }}
      >
        <Track
          compact={compact}
          height={compact ? 10 : 22}
          label={
            <View style={{ flexDirection: 'row', alignItems: 'center', gap: 8, paddingLeft: compact ? 0 : 24, paddingRight: 8 }}>
              <PlacedText numberOfLines={1} ellipsizeMode="head" style={{ flex: 1, textAlign: 'left', fontSize: 12, color: failed ? colors.dangerText : colors.textSecondary }}>{target.target}</PlacedText>
              <PlacedText style={{ fontSize: 12, color: textColor, fontVariant: ['tabular-nums'] }}>{`${outcome} · ${length}`}</PlacedText>
            </View>
          }
        >
          {at ? <View style={{ position: 'absolute', left: `${at.leftPct}%`, width: `${at.widthPct}%`, minWidth: 2, top: '50%', height: 6, marginTop: -3, borderRadius: 2, backgroundColor: barColor }} /> : null}
        </Track>
      </Pressable>
      {open ? <View style={{ paddingLeft: compact ? 0 : 24, paddingVertical: 6 }}><Why target={target} /></View> : null}
    </Stack>
  );
}

function CurveRow({ name, note, compact, children }: { name: string; note: string; compact: boolean; children: ReactNode }) {
  return (
    <Track
      compact={compact}
      height={CURVE}
      label={
        <View style={{ flexDirection: 'row', gap: 8, paddingLeft: compact ? 0 : 24, paddingRight: 8 }}>
          <Text variant="small" grow>{name}</Text>
          <Text variant="muted">{note}</Text>
        </View>
      }
    >
      {children}
    </Track>
  );
}

/** An opened job: how hard its machine worked, then its targets, on the time axis of the jobs. */
export function JobDetail({ job, levels, view, compact, query }: { job: CiRunJob; levels: CiRunLevels; view: TimeView; compact: boolean; query: string }) {
  const { colors } = useSkinTheme();
  const [open, setOpen] = useState<string | null>(null);
  const load = loadOf(job, levels);
  const readings = job.readings;
  const gb = (mb: number) => (mb / 1024).toFixed(1);
  const memTop = job.memTotalMb ?? load?.peakMemMb ?? 1;
  const others = Math.max(0, (load?.running.length ?? 0) - 3);
  return (
    <Stack gap="sm" paddingTop="xs" paddingBottom="sm" testID={`RunJob-${job.job}-Detail`}>
      {load && readings ? (
        <Stack gap="xs">
          <CurveRow name="CPU" note={`${Math.round(load.peakCpu)}% at most`} compact={compact}>
            <Curve atS={readings.atS} values={readings.cpu} top={100} view={view} color={colors.textSecondary} testID={`RunJob-${job.job}-Cpu`} />
          </CurveRow>
          <CurveRow name="Memory" note={`${gb(load.peakMemMb)}${job.memTotalMb === null ? '' : ` of ${gb(job.memTotalMb)}`} GB at most`} compact={compact}>
            <Curve atS={readings.atS} values={readings.memMb} top={memTop} view={view} color={colors.textMuted} testID={`RunJob-${job.job}-Memory`} />
          </CurveRow>
          <View style={{ paddingLeft: compact ? 0 : 24 }}>
            <Text variant="small" testID={`RunJob-${job.job}-Load`}>
              {`Busiest at ${clockOf(load.peakAtS)}${load.running.length === 0 ? '' : `, while ${load.running.slice(0, 3).join(', ')}${others > 0 ? ` and ${others} more` : ''} ran`}. ${idleSentence(load)}`}
            </Text>
          </View>
        </Stack>
      ) : (
        <View style={{ paddingLeft: compact ? 0 : 24 }}><Text variant="muted">{neverStarted(job) ? 'It was cancelled before a machine picked it up.' : 'Its machine kept no readings.'}</Text></View>
      )}
      <Stack gap={compact ? 'sm' : 'none'}>
        {targetsMatching(job, query).map((target) => (
          <TargetRow
            key={target.target}
            target={target}
            view={view}
            compact={compact}
            open={open === target.target}
            onPress={() => {
              Logger.info('dashboards.ci_run.target_pressed', { target: target.target });
              setOpen(open === target.target ? null : target.target);
            }}
          />
        ))}
      </Stack>
    </Stack>
  );
}
