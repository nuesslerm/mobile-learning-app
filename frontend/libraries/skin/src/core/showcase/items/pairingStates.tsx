import type { PairingScreenProps } from '../../../ports/PairingComponents';
import type { NotificationChoicesProps, OnboardingChoiceProps, PairedDesktopsProps } from '../../../ports/Skin';
import { useSkin } from '../../SkinContext';
import { pageItem, stateItem } from '../stateItem';
import { fill, states } from './basicStates';
import { OVERLAY, useOpened } from './overlayStates';
import { ScreenSpecimen } from './screenSpecimen';

const noop = () => undefined;

type Desktop = Pick<PairedDesktopsProps, 'desktop'>;

function Desktops(props: Desktop) {
  const skin = useSkin();
  return <skin.PairedDesktops {...props} onPair={noop} onOpen={noop} />;
}

export const PairedDesktopsItem = stateItem(
  { id: 'paired-desktops', group: 'pairing', title: 'PairedDesktops' },
  fill(
    states<Desktop>(Desktops, [
      { id: 'none' },
      { id: 'online', desktop: { name: 'Studio Mac', summary: '3 workspaces · 2 agents working' } },
      { id: 'offline', desktop: { name: 'Studio Mac', summary: 'Last seen 2 hours ago', offline: true } },
    ]),
  ),
);

function pairingState(shown: Partial<PairingScreenProps>) {
  return function PairingScreenState() {
    const skin = useSkin();
    return (
      <ScreenSpecimen>
        <skin.PairingScreen
          permission="prompt"
          status="scanning"
          topInset={59}
          bottomInset={34}
          keyboardInset={0}
          pasteVisible={false}
          onBack={noop}
          onCamera={noop}
          onPaste={noop}
          onCancel={noop}
          onSubmit={noop}
          onRetry={noop}
          {...shown}
        />
      </ScreenSpecimen>
    );
  };
}

export const PairingScreenItem = pageItem({ id: 'pairing-screen', group: 'pairing', title: 'PairingScreen' }, [
  { id: 'asks-for-camera', Component: pairingState({}) },
  { id: 'camera-refused', Component: pairingState({ permission: 'denied' }) },
  { id: 'connecting', Component: pairingState({ permission: 'granted', status: 'connecting' }) },
  { id: 'failed', Component: pairingState({ permission: 'granted', status: 'error', error: 'This code has expired. Make a new one on the desktop.' }) },
]);

function PairingCodeSheetOpen() {
  const skin = useSkin();
  const [open, setOpen] = useOpened();
  return <skin.PairingCodeSheet visible={open} bottomInset={34} keyboardInset={0} onCancel={() => setOpen(false)} onSubmit={noop} testID={OVERLAY} />;
}

export const PairingCodeSheetItem = pageItem({ id: 'pairing-code-sheet', group: 'pairing', title: 'PairingCodeSheet' }, [{ id: 'open', Component: PairingCodeSheetOpen }]);

function PairButton() {
  const skin = useSkin();
  return <skin.PairDesktopButton label="Pair desktop" onPress={noop} />;
}

export const PairDesktopButtonItem = stateItem({ id: 'pair-desktop-button', group: 'pairing', title: 'PairDesktopButton' }, [{ id: 'default', Component: PairButton, width: 'fill' }]);

function UnpairedHomeDefault() {
  const skin = useSkin();
  return (
    <ScreenSpecimen>
      <skin.HomeSurface>
        <skin.UnpairedHome
          contentMaxWidth={480}
          isWideLayout={false}
          bottomInset={34}
          title="Connect your desktop"
          description="Pair with your computer to check on your agents and drive work from your phone."
          steps={[
            { id: 'open', title: 'Open the desktop app', description: 'Go to Settings, then Mobile, and generate a pairing code.' },
            { id: 'scan', title: 'Scan the code', description: 'Tap Pair desktop below and point your camera at the code.' },
            { id: 'done', title: "You're connected", description: 'Your desktop appears here.' },
          ]}
          pairLabel="Pair desktop"
          onPairDesktop={noop}
        />
      </skin.HomeSurface>
    </ScreenSpecimen>
  );
}

export const UnpairedHomeItem = pageItem({ id: 'unpaired-home', group: 'pairing', title: 'UnpairedHome' }, [{ id: 'default', Component: UnpairedHomeDefault }]);

type Choice = Partial<Pick<OnboardingChoiceProps, 'primary' | 'busy' | 'disabled'>>;

function Choice(props: Choice) {
  const skin = useSkin();
  return <skin.OnboardingChoice label="Continue" busy={false} disabled={false} onPress={noop} {...props} />;
}

export const OnboardingChoiceItem = stateItem(
  { id: 'onboarding-choice', group: 'pairing', title: 'OnboardingChoice' },
  fill(states<Choice>(Choice, [{ id: 'primary', primary: true }, { id: 'plain' }, { id: 'busy', primary: true, busy: true }, { id: 'disabled', disabled: true }])),
);

function Notifications(props: Pick<NotificationChoicesProps, 'busyChoice'>) {
  const skin = useSkin();
  return (
    <skin.NotificationChoices
      enableLabel="Enable notifications"
      enableAccessibilityLabel="Enable agent notifications"
      skipLabel="Not now"
      skipAccessibilityLabel="Skip notifications for now"
      disabled={props.busyChoice !== null}
      onChoice={noop}
      {...props}
    />
  );
}

export const NotificationChoicesItem = stateItem(
  { id: 'notification-choices', group: 'pairing', title: 'NotificationChoices' },
  fill(states<Pick<NotificationChoicesProps, 'busyChoice'>>(Notifications, [{ id: 'default', busyChoice: null }, { id: 'enabling', busyChoice: 'enable' }])),
);

function Mark({ size }: { size?: number }) {
  const skin = useSkin();
  return <skin.BrandMark size={size} />;
}

export const BrandMarkItem = stateItem({ id: 'brand-mark', group: 'pairing', title: 'BrandMark' }, states<{ size?: number }>(Mark, [{ id: 'default' }, { id: 'large', size: 40 }]));
