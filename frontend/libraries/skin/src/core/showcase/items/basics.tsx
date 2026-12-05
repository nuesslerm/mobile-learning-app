import { useSkin } from '../../SkinContext';
import { ShowcaseCompare } from '../showcaseEnv';

export function TextItem() {
  const skin = useSkin();
  return (
    <ShowcaseCompare
      itemId="text"
      testID="ShowcaseText"
      preview={
        <skin.Stack gap="xs">
          <skin.Text variant="title">Heading 1</skin.Text>
          <skin.Text variant="heading">Heading 2</skin.Text>
          <skin.Text>Body text</skin.Text>
          <skin.Text variant="muted">Muted text</skin.Text>
          <skin.Text variant="small">SMALL LABEL</skin.Text>
        </skin.Stack>
      }
    />
  );
}

export function BadgeItem() {
  const skin = useSkin();
  return (
    <ShowcaseCompare
      itemId="badge"
      testID="ShowcaseBadge"
      preview={
        <skin.Row gap="sm" wrap>
          <skin.Badge label="default" testID="BadgeDefault" />
          <skin.Badge label="primary" tone="accent" testID="BadgePrimary" />
          <skin.Badge label="success" tone="success" testID="BadgeSuccess" />
          <skin.Badge label="destructive" tone="danger" testID="BadgeDestructive" />
          <skin.Badge label="outline" tone="outline" testID="BadgeOutline" />
        </skin.Row>
      }
    />
  );
}

export function ButtonItem() {
  const skin = useSkin();
  return (
    <ShowcaseCompare
      itemId="button"
      testID="ShowcaseButton"
      preview={
        <skin.Row gap="sm" wrap>
          <skin.Button label="Default" icon="rocket" onPress={() => undefined} testID="ButtonDefault" />
          <skin.Button label="Secondary" emphasis="secondary" onPress={() => undefined} testID="ButtonSecondary" />
          <skin.Button label="Outline" emphasis="outline" onPress={() => undefined} testID="ButtonOutline" />
          <skin.Button label="Ghost" emphasis="plain" onPress={() => undefined} testID="ButtonGhost" />
        </skin.Row>
      }
    />
  );
}

export function IconButtonItem() {
  const skin = useSkin();
  return (
    <ShowcaseCompare
      itemId="icon-button"
      testID="ShowcaseIconButton"
      preview={
        <skin.Row gap="sm">
          <skin.IconButton
            icon="settings"
            accessibilityLabel="Settings"
            onPress={() => undefined}
            testID="ShowcaseIconButtonSettings"
          />
          <skin.IconButton
            icon="sparkles"
            variant="outline"
            accessibilityLabel="Sparkles"
            onPress={() => undefined}
            testID="ShowcaseIconButtonSparkles"
          />
        </skin.Row>
      }
    />
  );
}

export function IconItem() {
  const skin = useSkin();
  return (
    <ShowcaseCompare
      itemId="icon"
      testID="ShowcaseIcon"
      preview={
        <skin.Row gap="md" align="center">
          <skin.Icon name="settings" size={16} tone="muted" />
          <skin.Icon name="rocket" size={24} tone="muted" />
          <skin.Icon name="sparkles" size={32} tone="muted" />
        </skin.Row>
      }
    />
  );
}

export function SeparatorItem() {
  const skin = useSkin();
  return (
    <ShowcaseCompare
      itemId="separator"
      testID="ShowcaseSeparator"
      preview={
        <skin.Stack gap="sm">
          <skin.Text>Above</skin.Text>
          <skin.Separator />
          <skin.Text>Below</skin.Text>
        </skin.Stack>
      }
    />
  );
}

export function SpinnerItem() {
  const skin = useSkin();
  return (
    <ShowcaseCompare
      itemId="spinner"
      testID="ShowcaseSpinner"
      preview={
        <skin.Row gap="lg" align="center">
          <skin.Spinner size="small" accessibilityLabel="Loading, small" />
          <skin.Spinner size="large" accessibilityLabel="Loading, large" />
        </skin.Row>
      }
    />
  );
}
