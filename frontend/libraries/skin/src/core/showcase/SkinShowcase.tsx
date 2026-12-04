import { useState, type ReactNode } from 'react';
import { StyleSheet } from 'react-native';

import { useSkin } from '../SkinContext';
import { useSkinTheme } from '../SkinThemeContext';
import { DESIGN_LABELS, type SkinId } from '../skinSelection';
import { SHOWCASE_GROUPS } from './catalog';
import { ItemSheet } from './ItemSheet';
import { SHOWCASE_ITEMS } from './items';
import { ShowcaseEnvProvider, type ShowcaseEnv } from './showcaseEnv';

export interface SkinShowcaseProps {
  selectedId: string;
  onSelect: (id: string) => void;
  skinName: SkinId;
  availableSkins: readonly SkinId[];
  onSelectSkin: (skin: SkinId) => void;
  onBack: () => void;
  onOpenDrawer?: () => void;
  renderNativeCounterpart?: ShowcaseEnv['renderNativeCounterpart'];
  renderApprovalSymbol?: ShowcaseEnv['renderApprovalSymbol'];
  renderExternalLink?: ShowcaseEnv['renderExternalLink'];
  wrapPickerButton?: (button: ReactNode) => ReactNode;
}

/**
 * Shared Design System showcase over `@lib/skin`: works identically under every skin
 * and swaps skins inline when multiple skins are compiled into the build.
 */
export function SkinShowcase({
  selectedId,
  onSelect,
  skinName,
  availableSkins,
  onSelectSkin,
  onBack,
  onOpenDrawer,
  renderNativeCounterpart,
  renderApprovalSymbol,
  renderExternalLink,
  wrapPickerButton,
}: SkinShowcaseProps) {
  const skin = useSkin();
  const { colors } = useSkinTheme();
  const [pickerOpen, setPickerOpen] = useState(false);

  const selected = SHOWCASE_ITEMS.find((item) => item.id === selectedId) ?? SHOWCASE_ITEMS[0];
  const group = SHOWCASE_GROUPS.find((entry) => entry.id === selected.group);
  const Selected = selected.Component;

  const pickerButton = (
    <skin.Button
      emphasis="outline"
      icon="chevron-down"
      label="Browse components"
      accessibilityLabel="Browse components"
      testID="ShowcaseItemButton"
      onPress={() => setPickerOpen(true)}
    />
  );

  return (
    <ShowcaseEnvProvider
      value={{
        skinLabel: DESIGN_LABELS[skinName],
        renderNativeCounterpart,
        renderApprovalSymbol,
        renderExternalLink,
        onOpenDrawer,
      }}
    >
      <skin.Stack grow surface="base" testID="ShowcaseScreen">
        <skin.ScreenHeader
          title="Design system"
          testID="ShowcaseNavigation"
          onBack={onBack}
        />
        <skin.ScreenScroll testID="ShowcaseScroll">
          <skin.Stack gap="lg" padding="md">
            <skin.Stack gap="md" align="start">
              {availableSkins.length > 1 ? (
                <skin.SegmentedControl
                  options={availableSkins.map((id) => ({ value: id, label: DESIGN_LABELS[id] }))}
                  value={skinName}
                  onChange={(value) => onSelectSkin(value as SkinId)}
                  testID="ShowcaseSkinSwitch"
                />
              ) : null}
              {wrapPickerButton ? wrapPickerButton(pickerButton) : pickerButton}
              <skin.Stack gap="xs" marginTop="xs">
                <skin.Text variant="muted">{group?.title}</skin.Text>
                <skin.PlacedText
                  accessibilityRole="header"
                  testID="ShowcaseItemTitle"
                  style={[styles.heading, { color: colors.textPrimary }]}
                >
                  {selected.title}
                </skin.PlacedText>
              </skin.Stack>
            </skin.Stack>
            <Selected />
          </skin.Stack>
        </skin.ScreenScroll>
        <ItemSheet
          open={pickerOpen}
          onOpenChange={setPickerOpen}
          items={SHOWCASE_ITEMS}
          selectedId={selected.id}
          onSelect={(id) => {
            onSelect(id);
            setPickerOpen(false);
          }}
        />
      </skin.Stack>
    </ShowcaseEnvProvider>
  );
}

const styles = StyleSheet.create({
  heading: { fontSize: 28, lineHeight: 34, fontWeight: '700' },
});
