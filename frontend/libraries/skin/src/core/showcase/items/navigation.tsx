import { useSkin } from '../../SkinContext';
import { useShowcaseEnv } from '../showcaseEnv';

export function DrawerItem() {
  const skin = useSkin();
  const { onOpenDrawer } = useShowcaseEnv();

  return (
    <skin.Stack align="start" gap="lg">
      <skin.Text variant="muted">
        The page moves aside to reveal app navigation. Tap the page to close it.
      </skin.Text>
      <skin.Button
        emphasis="outline"
        icon="menu"
        label="Open drawer"
        testID="ShowcaseOpenDrawer"
        onPress={() => onOpenDrawer?.()}
      />
    </skin.Stack>
  );
}
