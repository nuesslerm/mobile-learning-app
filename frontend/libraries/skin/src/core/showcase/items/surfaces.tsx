import { useSkin } from '../../SkinContext';
import { ShowcaseCompare } from '../showcaseEnv';

export function CardItem() {
  const skin = useSkin();
  return (
    <ShowcaseCompare
      itemId="card"
      testID="ShowcaseCard"
      preview={
        <skin.Stack gap="sm">
          <skin.Card tone="default" testID="Showcase-CodingAgent-CardDefault">
            <skin.Text>default</skin.Text>
          </skin.Card>
          <skin.Card tone="accent" testID="Showcase-CodingAgent-CardAccent">
            <skin.Text>accent</skin.Text>
          </skin.Card>
          <skin.Card tone="danger" testID="Showcase-CodingAgent-CardDanger">
            <skin.Text>danger</skin.Text>
          </skin.Card>
          <skin.Card tone="warning" testID="Showcase-CodingAgent-CardWarning">
            <skin.Text>warning</skin.Text>
          </skin.Card>
        </skin.Stack>
      }
    />
  );
}

export function ListItemsItem() {
  const skin = useSkin();
  return (
    <ShowcaseCompare
      itemId="list"
      testID="ShowcaseList"
      preview={
        <skin.InsetGroup inset={false} surface="transparent" testID="ShowcaseGroup">
          <skin.ListItem
            testID="RowSettings"
            variant="grouped"
            showChevron
            onPress={() => undefined}
          >
            <skin.Row gap="sm" align="center">
              <skin.Icon name="settings" size={16} tone="muted" />
              <skin.Text testID="RowSettingsLabel">Settings</skin.Text>
            </skin.Row>
          </skin.ListItem>
          <skin.ListItem
            testID="RowSecond"
            variant="grouped"
            showChevron
            onPress={() => undefined}
          >
            <skin.Text testID="RowSecondLabel">Second row</skin.Text>
          </skin.ListItem>
          <skin.ListItem testID="RowThird" variant="grouped">
            <skin.Text testID="RowThirdLabel">Read-only row</skin.Text>
          </skin.ListItem>
        </skin.InsetGroup>
      }
    />
  );
}

export function StatTileItem() {
  const skin = useSkin();
  return (
    <ShowcaseCompare
      itemId="stat-tile"
      testID="ShowcaseStatTile"
      preview={<skin.StatTile icon="rocket" value="98%" label="Tests passing" />}
    />
  );
}
