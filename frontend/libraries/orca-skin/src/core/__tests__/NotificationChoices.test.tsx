import { describe, expect, it, vi } from 'vitest';

const choice = vi.hoisted(() => function Choice() { return null; });
vi.mock('@lib/skin', () => ({ useSkin: () => ({ OnboardingChoice: choice }) }));

import { NotificationChoices } from '../NotificationChoices';

type Element = { props: Record<string, unknown> };

describe('notification choices', () => {
  const props = {
    enableLabel: 'Turn on',
    skipLabel: 'Not now',
    enableAccessibilityLabel: 'enable notifications',
    skipAccessibilityLabel: 'skip notifications',
    busyChoice: 'skip',
    disabled: true,
    onChoice: vi.fn(),
  };

  it('given a busy skip, when rendered, then the enable choice is primary and idle and the skip choice is busy', () => {
    const [enable, skip] = (NotificationChoices(props as never) as unknown as { props: { children: Element[] } }).props.children;

    expect([enable.props.primary, enable.props.busy, skip.props.busy, skip.props.primary]).toEqual([true, false, true, undefined]);
    expect([enable.props.label, skip.props.label, enable.props.disabled]).toEqual(['Turn on', 'Not now', true]);
  });

  it('given the two choices, when each is pressed, then onChoice hears which one', () => {
    const [enable, skip] = (NotificationChoices(props as never) as unknown as { props: { children: Element[] } }).props.children;

    (enable.props.onPress as () => void)();
    (skip.props.onPress as () => void)();

    expect(props.onChoice.mock.calls).toEqual([['enable'], ['skip']]);
  });
});
