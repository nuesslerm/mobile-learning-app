import { PlacedText } from '@lib/skin/ui';

import { useContestCountdown } from '../../state/contestCountdown';

export function ContestClock({ color }: { color: string }) {
  const seconds = useContestCountdown(Date.parse('2026-11-29T02:30:00Z'));
  const time = [Math.floor(seconds / 3600) % 24, Math.floor(seconds / 60) % 60, seconds % 60].map((value) => String(value).padStart(2, '0')).join(':');
  return <PlacedText style={{ fontSize: 13, fontWeight: '500', color }}>{seconds ? `●  Starts in ${Math.floor(seconds / 86400)}d ${time}` : 'Contest started'}</PlacedText>;
}
