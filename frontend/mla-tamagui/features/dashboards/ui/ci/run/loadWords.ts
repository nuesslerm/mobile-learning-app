import type { JobLoad } from '../../../domain/ci/runTimeline';
import { formatDuration } from '../../../domain/figures';

import { PHASE_LABELS } from './phases';

/** How long the machine had nothing to do, and in which phases. */
export function idleSentence(load: JobLoad): string {
  if (load.idleS === 0) return 'Never idle.';
  const [first] = load.idleIn;
  if (load.idleIn.length === 1 && first) return `Idle for ${formatDuration(load.idleS)}, all of it in ${PHASE_LABELS[first.phase].toLowerCase()}.`;
  return `Idle for ${formatDuration(load.idleS)}: ${load.idleIn.map(({ phase, seconds }) => `${formatDuration(seconds)} in ${PHASE_LABELS[phase].toLowerCase()}`).join(', ')}.`;
}
