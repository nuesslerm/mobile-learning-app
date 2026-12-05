import { describe, expect, it } from 'vitest';

import {
  DEFAULT_NOTIFICATION_PREFS,
  NOTIFICATION_CATEGORIES,
  NOTIFICATION_CHOICES,
} from '../notificationCategories';

describe('notificationCategories', () => {
  it('defines defaults for every configured category', () => {
    for (const category of NOTIFICATION_CATEGORIES) {
      expect(['on', 'off']).toContain(DEFAULT_NOTIFICATION_PREFS[category.id]);
    }
    expect(NOTIFICATION_CHOICES.map((c) => c.value)).toEqual(['off', 'on']);
  });
});
