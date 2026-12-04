import type { IconName } from '@lib/skin';

export type CategoryId = 'push' | 'digest' | 'updates';

export type NotificationCategory = {
  id: CategoryId;
  label: string;
  icon: IconName;
};

export const NOTIFICATION_CATEGORIES: readonly NotificationCategory[] = [
  { id: 'push', label: 'Push notifications', icon: 'zap' },
  { id: 'digest', label: 'Digest email', icon: 'message-square' },
  { id: 'updates', label: 'Product updates', icon: 'sparkles' },
];

export const NOTIFICATION_CHOICES = [
  { value: 'off', label: 'Off' },
  { value: 'on', label: 'On' },
] as const;

export const DEFAULT_NOTIFICATION_PREFS: Record<CategoryId, 'on' | 'off'> = {
  push: 'on',
  digest: 'off',
  updates: 'on',
};
