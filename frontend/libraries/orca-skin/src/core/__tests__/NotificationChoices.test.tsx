import { SkinProvider, type OnboardingChoiceProps, type Skin } from '@lib/skin';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

import { NotificationChoices } from '../NotificationChoices';

function render(busyChoice: 'enable' | 'skip' | null) {
  const seen: OnboardingChoiceProps[] = [];
  const Choice = (props: OnboardingChoiceProps) => {
    seen.push(props);
    return null;
  };
  const onChoice = vi.fn();
  renderToStaticMarkup(
    <SkinProvider value={{ OnboardingChoice: Choice } as unknown as Skin}>
      <NotificationChoices
        enableLabel="Turn on"
        skipLabel="Not now"
        enableAccessibilityLabel="enable notifications"
        skipAccessibilityLabel="skip notifications"
        busyChoice={busyChoice}
        disabled
        onChoice={onChoice}
      />
    </SkinProvider>
  );
  return { seen, onChoice };
}

describe('notification choices', () => {
  it('given a busy skip, when rendered, then the enable choice is primary and idle and the skip choice is busy', () => {
    const [enable, skip] = render('skip').seen;

    expect([enable?.primary, enable?.busy, skip?.busy, skip?.primary]).toEqual([true, false, true, undefined]);
    expect([enable?.label, skip?.label, enable?.disabled]).toEqual(['Turn on', 'Not now', true]);
  });

  it('given the two choices, when each is pressed, then onChoice hears which one', () => {
    const { seen, onChoice } = render(null);

    seen[0]?.onPress();
    seen[1]?.onPress();

    expect(onChoice.mock.calls).toEqual([['enable'], ['skip']]);
  });
});
