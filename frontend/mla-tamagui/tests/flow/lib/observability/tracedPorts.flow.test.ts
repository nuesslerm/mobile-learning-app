import { isTraced } from '@lib/tracing';
import { describe, expect, it } from 'vitest';

import { createDefaultPorts as createDashboardsPorts } from '../../../../features/dashboards/di/DashboardsContainer';
import { createDefaultContainer } from '../../../../features/leetcode/di/LeetCodeContainer';
import { createDefaultPorts as createTamilPorts } from '../../../../features/tamil-writing/di/TamilWritingContainer';

/**
 * A port bound in a feature's composition root is a data-layer call unless it is on this list with the reason it is not: every other one
 * must come out of `tracedPort`, so a new adapter cannot be bound bare. (coding-agent's own root is checked in its package.)
 */
const NOT_DATA: Record<string, Record<string, string>> = {
  leetcode: {
    clock: 'a function returning performance.now()',
    timers: 'setTimeout and clearTimeout',
    editorBridge: 'the WebView editor bridge, UI plumbing that fires per keystroke',
    flags: 'resolved feature flags, plain values',
    audio: 'device microphone capture',
    deviceRunner: 'reached only through the traced runner',
  },
  tamilWriting: { audio: 'device audio playback' },
  dashboards: {},
};

function untraced(ports: object, exempt: Record<string, string>): string[] {
  return Object.entries(ports)
    .filter(([name, port]) => !(name in exempt) && !isTraced(port))
    .map(([name]) => name);
}

describe('the data ports of a feature composition root', () => {
  it('given the leetcode root, when its ports are built, then every data port is traced', () => {
    expect(untraced(createDefaultContainer({ audio: {} as never }), NOT_DATA.leetcode!)).toEqual([]);
  });

  it('given the tamil-writing root, when its ports are built, then every data port is traced', () => {
    expect(untraced(createTamilPorts(), NOT_DATA.tamilWriting!)).toEqual([]);
  });

  it('given the dashboards root, when its ports are built, then every data port is traced', () => {
    expect(untraced(createDashboardsPorts(), NOT_DATA.dashboards!)).toEqual([]);
  });

  it('given a port bound bare, when checked, then it is named and an exempt one is not', () => {
    expect(untraced({ gateway: {}, audio: {} }, { audio: 'device' })).toEqual(['gateway']);
  });
});
