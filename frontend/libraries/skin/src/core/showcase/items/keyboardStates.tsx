import type { KeyboardToolbarButtonProps, KeyboardToolbarRailProps } from '../../../ports/KeyboardToolbar';
import { useSkin } from '../../SkinContext';
import { pageItem, stateItem } from '../stateItem';
import { fill, states } from './basicStates';
import { OVERLAY } from './overlayStates';

const noop = () => undefined;

type Key = Omit<KeyboardToolbarButtonProps, 'accessibilityLabel' | 'onPress' | 'testID'>;

function Key(props: Key) {
  const skin = useSkin();
  const name = props.label ?? props.icon ?? 'Key';
  return <skin.KeyboardToolbarButton {...props} accessibilityLabel={name} onPress={noop} testID={`ShowcaseKeyboardKey-${name}`} />;
}

export const KeyboardToolbarButtonItem = stateItem(
  { id: 'keyboard-toolbar-button', group: 'navigation', title: 'KeyboardToolbarButton' },
  states<Key>(Key, [
    { id: 'label', label: 'Tab' },
    { id: 'icon', icon: 'chevron-down' },
    { id: 'icon-and-label', icon: 'play', label: 'Run' },
    { id: 'accent', label: 'Rename', tone: 'accent' },
    { id: 'success', label: 'Done', tone: 'success' },
    { id: 'danger', label: 'Delete', tone: 'danger' },
    { id: 'disabled', label: 'Undo', disabled: true },
    { id: 'compact', label: 'Tab', density: 'compact' },
  ]),
);

/** What the slot holds in the editor: a pad as high as the rail, there to be dragged. */
function CursorPad() {
  const skin = useSkin();
  return (
    <skin.Stack surface="raised" paddingX="lg" align="center" justify="center">
      <skin.Icon name="move" size={20} />
    </skin.Stack>
  );
}

function Rail({ density, leading }: Pick<KeyboardToolbarRailProps, 'density' | 'leading'>) {
  const skin = useSkin();
  return (
    <skin.KeyboardToolbarRail testID={`${OVERLAY}Rail`} density={density} leading={leading}>
      <Key label="Tab" density={density} />
      <Key label="( )" density={density} />
      <Key label="{ }" density={density} />
      <Key icon="chevron-down" density={density} />
    </skin.KeyboardToolbarRail>
  );
}

export const KeyboardToolbarRailItem = stateItem(
  { id: 'keyboard-toolbar-rail', group: 'navigation', title: 'KeyboardToolbarRail' },
  fill(states<Pick<KeyboardToolbarRailProps, 'density' | 'leading'>>(Rail, [{ id: 'default' }, { id: 'compact', density: 'compact' }, { id: 'with-leading', leading: <CursorPad /> }])),
);

const NOTES = ['Sort the numbers first.', 'Move two pointers towards each other.', 'Skip a number seen before.', 'Return every triplet once.'];

function targetState(up: boolean) {
  return function KeyboardToolbarTargetState() {
    const skin = useSkin();
    return (
      <skin.KeyboardToolbarTarget
        keyboard={{ visible: up, height: 0 }}
        testID={up ? 'ShowcaseKeyboardTarget' : OVERLAY}
        toolbarTestID={OVERLAY}
        toolbar={() => <Rail />}
      >
        <skin.Stack gap="md" padding="lg">
          <skin.Text variant="heading">Notes</skin.Text>
          {/* The App skin reads the keyboard itself: on the web a focused field is what raises it. */}
          <skin.TextField autoFocus={up} value="Two pointers" onChangeText={noop} accessibilityLabel="Notes" testID="ShowcaseKeyboardField" />
        </skin.Stack>
      </skin.KeyboardToolbarTarget>
    );
  };
}

export const KeyboardToolbarTargetItem = pageItem({ id: 'keyboard-toolbar-target', group: 'navigation', title: 'KeyboardToolbarTarget' }, [
  { id: 'keyboard-down', Component: targetState(false) },
  { id: 'keyboard-up', Component: targetState(true) },
]);

function KeyboardToolbarScrollRows() {
  const skin = useSkin();
  return (
    <skin.KeyboardToolbarTarget keyboard={{ visible: false, height: 0 }} testID="ShowcaseKeyboardTarget" toolbar={() => <Rail />}>
      <skin.KeyboardToolbarScroll testID={OVERLAY}>
        <skin.Stack gap="md" padding="lg">
          {NOTES.map((note) => (
            <skin.Text key={note}>{note}</skin.Text>
          ))}
        </skin.Stack>
      </skin.KeyboardToolbarScroll>
    </skin.KeyboardToolbarTarget>
  );
}

export const KeyboardToolbarScrollItem = pageItem({ id: 'keyboard-toolbar-scroll', group: 'navigation', title: 'KeyboardToolbarScroll' }, [{ id: 'rows', Component: KeyboardToolbarScrollRows }]);
