import type { HomeSettingsRowProps } from '../../../ports/Skin';
import { HOME_SETTINGS_SEPARATOR_INSET_PLAIN } from '../../../ports/Skin';
import { useSkin } from '../../SkinContext';
import { pageItem, stateItem } from '../stateItem';
import { fill, states } from './basicStates';
import { ScreenSpecimen } from './screenSpecimen';

const noop = () => undefined;

function Row(props: HomeSettingsRowProps) {
  const skin = useSkin();
  return <skin.HomeSettingsRow {...props} />;
}

export const HomeSettingsRowItem = stateItem(
  { id: 'home-settings-row', group: 'settings', title: 'HomeSettingsRow' },
  fill(
    states<HomeSettingsRowProps>(Row, [
      { id: 'opens', icon: 'appearance', label: 'Appearance', navigates: true, onPress: noop },
      { id: 'with-value', icon: 'terminal', label: 'Font', value: 'Menlo', navigates: true, onPress: noop },
      { id: 'switch-on', icon: 'notifications', label: 'Notifications', toggle: { value: true, onValueChange: noop } },
      { id: 'switch-off', icon: 'voice', label: 'Voice', toggle: { value: false, onValueChange: noop } },
      { id: 'with-action', icon: 'about', label: 'Version', accessory: 'Update', onPress: noop },
      { id: 'selected', label: 'System', selected: true, onPress: noop },
      { id: 'disabled', label: 'Reset text settings', disabled: true, onPress: noop },
    ]),
  ),
);

function IconRows() {
  const skin = useSkin();
  return (
    <skin.HomeSettingsGroup>
      <skin.HomeSettingsRow icon="appearance" label="Appearance" navigates onPress={noop} />
      <skin.HomeSettingsRow icon="terminal" label="Terminal" navigates onPress={noop} />
      <skin.HomeSettingsRow icon="notifications" label="Notifications" navigates onPress={noop} />
    </skin.HomeSettingsGroup>
  );
}

function PlainRows() {
  const skin = useSkin();
  return (
    <skin.HomeSettingsGroup separatorInset={HOME_SETTINGS_SEPARATOR_INSET_PLAIN}>
      <skin.HomeSettingsRow label="System" selected onPress={noop} />
      <skin.HomeSettingsRow label="Serif" onPress={noop} />
    </skin.HomeSettingsGroup>
  );
}

export const HomeSettingsGroupItem = stateItem({ id: 'home-settings-group', group: 'settings', title: 'HomeSettingsGroup' }, [
  { id: 'with-icons', Component: IconRows, width: 'fill' },
  { id: 'plain', Component: PlainRows, width: 'fill' },
]);

function Note() {
  const skin = useSkin();
  return <skin.HomeSettingsNote>Pinch in a chat to change its text size; it saves here.</skin.HomeSettingsNote>;
}

export const HomeSettingsNoteItem = stateItem({ id: 'home-settings-note', group: 'settings', title: 'HomeSettingsNote' }, [{ id: 'default', Component: Note, width: 'fill' }]);

function SectionTitle() {
  const skin = useSkin();
  return <skin.HomeSettingsSectionTitle>TEXT</skin.HomeSettingsSectionTitle>;
}

export const HomeSettingsSectionTitleItem = stateItem({ id: 'home-settings-section-title', group: 'settings', title: 'HomeSettingsSectionTitle' }, [
  { id: 'default', Component: SectionTitle, width: 'fill' },
]);

/** A spacer draws nothing of its own: it shows as the room between two groups. */
function Spaced({ size }: { size: 'md' | 'lg' }) {
  const skin = useSkin();
  return (
    <skin.Stack>
      <PlainRows />
      <skin.HomeSettingsSpacer size={size} />
      <PlainRows />
    </skin.Stack>
  );
}

export const HomeSettingsSpacerItem = stateItem(
  { id: 'home-settings-spacer', group: 'settings', title: 'HomeSettingsSpacer' },
  fill(states<{ size: 'md' | 'lg' }>(Spaced, [{ id: 'medium', size: 'md' }, { id: 'large', size: 'lg' }])),
);

function HomeSettingsScreenDefault() {
  const skin = useSkin();
  return (
    <ScreenSpecimen>
      <skin.HomeSettingsScreen title="Settings" topInset={59} onBack={noop}>
        <IconRows />
        <skin.HomeSettingsSpacer />
        <skin.HomeSettingsSectionTitle>TEXT</skin.HomeSettingsSectionTitle>
        <PlainRows />
        <Note />
      </skin.HomeSettingsScreen>
    </ScreenSpecimen>
  );
}

export const HomeSettingsScreenItem = pageItem({ id: 'home-settings-screen', group: 'settings', title: 'HomeSettingsScreen' }, [{ id: 'default', Component: HomeSettingsScreenDefault }]);

function AppearanceSettingsDefault() {
  const skin = useSkin();
  return (
    <ScreenSpecimen>
      <skin.AppearanceSettings testID="ShowcaseAppearanceSettings">
        <skin.Stack gap="sm">
          <skin.Text variant="strong">Design</skin.Text>
          <skin.Text variant="muted">The choices of the app itself, among the skin&apos;s own.</skin.Text>
        </skin.Stack>
      </skin.AppearanceSettings>
    </ScreenSpecimen>
  );
}

export const AppearanceSettingsItem = pageItem({ id: 'appearance-settings', group: 'settings', title: 'AppearanceSettings' }, [{ id: 'default', Component: AppearanceSettingsDefault }]);
