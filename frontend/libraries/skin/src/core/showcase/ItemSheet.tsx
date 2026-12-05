import { StyleSheet, View } from 'react-native';

import { useSkin } from '../SkinContext';
import { useSkinTheme } from '../SkinThemeContext';
import { SHOWCASE_GROUPS, type ShowcaseItem } from './catalog';

type Props = {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  items: ShowcaseItem[];
  selectedId: string;
  onSelect: (id: string) => void;
};

/** The item picker: every showcase item, listed under its item type, in a bottom sheet. */
export function ItemSheet({
  open,
  onOpenChange,
  items,
  selectedId,
  onSelect,
}: Props) {
  const skin = useSkin();
  const { colors } = useSkinTheme();

  return (
    <skin.Sheet
      open={open}
      onOpenChange={onOpenChange}
      snapPoints={[62]}
      appearance={{ floating: {} }}
      testID="ShowcaseItemSheet"
    >
      <skin.SheetHeader
        onClose={() => onOpenChange(false)}
        testID="ShowcaseItemSheetHeader"
      >
        <skin.PlacedText
          accessibilityRole="header"
          style={[styles.title, { color: colors.textPrimary }]}
        >
          Choose a component
        </skin.PlacedText>
      </skin.SheetHeader>
      <skin.SheetScroll testID="ShowcaseItemSheetScroll">
        <skin.Stack gap="md" padding="md">
          {SHOWCASE_GROUPS.map((group) => (
            <skin.Stack key={group.id} gap="sm">
              <skin.Text variant="muted" testID={`ShowcaseItemGroup-${group.id}`}>
                {group.title}
              </skin.Text>
              <skin.InsetGroup
                inset={false}
                surface="transparent"
                testID={`ShowcaseItemList-${group.id}`}
              >
                {items
                  .filter((item) => item.group === group.id)
                  .map((item) => (
                    <skin.ListItem
                      key={item.id}
                      variant="grouped"
                      testID={`ShowcaseItem-${item.id}`}
                      onPress={() => onSelect(item.id)}
                    >
                      <skin.Row align="center" justify="between" grow>
                        <skin.Text numberOfLines={1} grow>
                          {item.title}
                        </skin.Text>
                        {item.id === selectedId ? (
                          <skin.Icon name="check" size={16} tone="accent" />
                        ) : (
                          <View />
                        )}
                      </skin.Row>
                    </skin.ListItem>
                  ))}
              </skin.InsetGroup>
            </skin.Stack>
          ))}
        </skin.Stack>
      </skin.SheetScroll>
    </skin.Sheet>
  );
}

const styles = StyleSheet.create({
  title: { fontSize: 17, fontWeight: '600', textAlign: 'center' },
});
