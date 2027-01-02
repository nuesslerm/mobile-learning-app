import type { CiRunJob, CiRunStep } from '@db/ci-store';
import { useSkinTheme } from '@lib/skin';
import { Icon, PlacedText } from '@lib/skin/ui';
import { memo, type ComponentRef, type Ref } from 'react';
import { Pressable, View } from 'react-native';

import { clockOf, jobSeconds, neverStarted, place, type TimeView } from '../../../domain/ci/runTimeline';
import { formatDuration } from '../../../domain/figures';
import { dotStatusOf, StatusDot } from '../../shared/StatusDot';

import { PHASE_LABELS, PhaseBar } from './phases';
import { Track } from './Track';

export const stepWords = (job: CiRunJob, step: CiRunStep) => `${job.job} · ${PHASE_LABELS[step.phase]}: ${step.name}, ${formatDuration(step.toS - step.fromS)} from ${clockOf(step.fromS)}`;

export type RowNode = ComponentRef<typeof View>;

interface Props {
  job: CiRunJob;
  view: TimeView;
  compact: boolean;
  /** One of the jobs that decided when the run finished. */
  decides: boolean;
  open: boolean;
  onToggle: (job: string) => void;
  onFocus: (job: string) => void;
  /** What the pointer is over, in words; null when it leaves. */
  onPoint: (words: string | null) => void;
  ref?: Ref<RowNode>;
}

/** One job from the start of the run, split into what it was doing. */
export const JobRow = memo(function JobRow({ job, view, compact, decides, open, onToggle, onFocus, onPoint, ref }: Props) {
  const { colors } = useSkinTheme();
  const failed = job.conclusion === 'failure' || job.conclusion === 'timed_out';
  const length = neverStarted(job) ? 'never started' : formatDuration(jobSeconds(job));
  return (
    <Pressable
      ref={ref}
      accessibilityRole="button"
      accessibilityLabel={`${job.job}, ${job.conclusion}, ${length}${decides ? ', decided when the run finished' : ''}`}
      aria-expanded={open}
      onPress={() => onToggle(job.job)}
      onFocus={() => onFocus(job.job)}
      testID={`RunJob-${job.job}`}
      style={{ borderRadius: 4, borderLeftWidth: 3, borderLeftColor: decides ? colors.textPrimary : 'transparent', paddingVertical: compact ? 6 : 0, backgroundColor: open ? colors.translucentFill : 'transparent' }}
    >
      <Track
        compact={compact}
        height={compact ? 16 : 28}
        label={
          <View style={{ flexDirection: 'row', alignItems: 'center', gap: 8, paddingLeft: 6, paddingRight: 8 }}>
            <Icon name={open ? 'chevron-down' : 'chevron-right'} size={14} tone="muted" />
            <StatusDot status={dotStatusOf(job.conclusion)} />
            <PlacedText numberOfLines={1} style={{ flex: 1, textAlign: 'left', fontSize: 13, fontWeight: decides ? '600' : '400', color: failed ? colors.dangerText : colors.textPrimary }}>{job.job}</PlacedText>
            <PlacedText style={{ fontSize: 13, color: colors.textMuted, fontVariant: ['tabular-nums'] }}>{length}</PlacedText>
          </View>
        }
      >
        <View style={{ flex: 1, marginLeft: compact ? 6 : 0, opacity: decides || open ? 1 : 0.6 }}>
          {job.steps.map((step, i) => {
            const at = place(step.fromS, step.toS, view);
            return at ? <PhaseBar key={i} phase={step.phase} at={at} /> : null;
          })}
          {compact ? null : (
            <View style={{ position: 'absolute', top: 0, right: 0, bottom: 0, left: 0 }}>
              {job.steps.map((step, i) => {
                const at = place(step.fromS, step.toS, view);
                return at ? (
                  <View key={i} {...{ onMouseEnter: () => onPoint(stepWords(job, step)), onMouseLeave: () => onPoint(null) }} style={{ position: 'absolute', top: 0, bottom: 0, left: `${at.leftPct}%`, width: `${at.widthPct}%` }} />
                ) : null;
              })}
            </View>
          )}
        </View>
      </Track>
    </Pressable>
  );
});
