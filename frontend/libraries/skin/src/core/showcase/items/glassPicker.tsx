import { useState } from 'react';
import { Linking, Platform, Pressable, StyleSheet, useWindowDimensions, View } from 'react-native';

import type { IconName } from '../../../ports/Icon';
import { AppearancePreferenceContextProvider, type AppearancePreferenceValue } from '../../appearance';
import { useSkin } from '../../SkinContext';
import { SkinThemeBoundary } from '../../skinPreference';
import { useShowcaseEnv } from '../showcaseEnv';

const APPROVALS = [
  {
    id: 'ask',
    label: 'Ask for approval',
    detail: 'Always ask to edit external files and use\nthe internet',
    symbol: 'hand.raised',
    icon: 'hand' as IconName,
  },
  {
    id: 'automatic',
    label: 'Approve for me',
    detail: 'Only ask for actions detected as\npotentially unsafe',
    symbol: 'shield',
    icon: 'shield-check' as IconName,
  },
  {
    id: 'full',
    label: 'Full access',
    detail: 'Full computer access (elevated risk)',
    symbol: 'exclamationmark.shield',
    icon: 'shield-alert' as IconName,
  },
  {
    id: 'custom',
    label: 'Custom (config.toml)',
    detail: 'Uses permissions defined in config.toml',
    symbol: 'gearshape',
    icon: 'settings' as IconName,
  },
] as const;

const LINK = 'https://developers.openai.com/codex/agent-approvals-security';
const DARK_APPEARANCE: AppearancePreferenceValue = { preference: 'dark', select: () => undefined };
type Approval = (typeof APPROVALS)[number];

export function GlassPickerItem() {
  const skin = useSkin();
  const { renderApprovalSymbol, renderExternalLink } = useShowcaseEnv();
  const [open, setOpen] = useState(false);
  const [selection, setSelection] = useState<Approval>(APPROVALS[1]);
  const { width, height } = useWindowDimensions();
  const snapPoint = Math.min(92, 100 * (width * (1317 / 1284)) / Math.max(1, height));

  const symbol = (sym: Approval['symbol'] | 'checkmark', fallbackIcon: IconName, size = 20, color = '#F9F9FB') =>
    renderApprovalSymbol?.(sym, size, color) ?? <skin.Icon name={fallbackIcon} size={size} color={color} />;

  return (
    <>
      <Pressable
        accessibilityRole="button"
        accessibilityLabel="Approval mode"
        testID="ShowcaseOpenApprovals"
        aria-expanded={open}
        onPress={() => setOpen(true)}
        style={styles.trigger}
      >
        <skin.PlacedText style={styles.triggerLabel}>Approval mode</skin.PlacedText>
        <View style={styles.triggerValue}>
          <skin.PlacedText testID="ShowcaseApprovalValue" style={styles.triggerLabel}>
            {selection.label}
          </skin.PlacedText>
          <skin.Icon name="chevron-down" size={16} tone="muted" />
        </View>
      </Pressable>
      <View
        pointerEvents="none"
        accessibilityElementsHidden
        importantForAccessibility="no-hide-descendants"
        style={styles.preview}
      >
        <View style={styles.previewBand} />
        <View style={styles.previewMiddleBand} />
        <View style={styles.previewLowerBand} />
        <View style={styles.previewAccent} />
      </View>
      <AppearancePreferenceContextProvider value={DARK_APPEARANCE}>
        <SkinThemeBoundary>
          <skin.Sheet
            accessible={false}
            open={open}
            onOpenChange={setOpen}
            snapPoints={[snapPoint]}
            handleLabel="Dismiss approval mode"
            appearance={{
              floating: {
                horizontalInset: Math.round(width * (26 / 1284)),
                bottomInset: Math.round(height * (26 / 2778)),
              },
              cornerRadius: 34,
              backdropOpacity: 0.43,
              glass: { scheme: 'dark', tint: 'rgba(31, 31, 33, 0.36)' },
              handleStyle: styles.indicator,
              surfaceStyle: styles.content,
            }}
            testID="ShowcaseApprovalSheet"
          >
            <View style={styles.header}>
              <skin.PlacedText style={styles.title}>
                Select approval mode for\nevery new thread.
              </skin.PlacedText>
              {renderExternalLink ? (
                renderExternalLink(LINK, 'Learn more')
              ) : (
                <Pressable
                  accessibilityRole="link"
                  onPress={() => void Linking.openURL(LINK)}
                >
                  <skin.PlacedText style={styles.link}>Learn more</skin.PlacedText>
                </Pressable>
              )}
            </View>
            <skin.SheetScroll testID="ShowcaseApprovalScroll">
              <View
                {...(Platform.OS === 'web' ? { role: 'radiogroup', 'aria-label': 'Approval mode' } : {})}
                style={styles.group}
              >
                {APPROVALS.map((option, index) => {
                  const checked = selection.id === option.id;
                  const elevated = option.id === 'full';
                  return (
                    <View key={option.id}>
                      <Pressable
                        accessibilityRole="radio"
                        accessibilityLabel={option.label}
                        accessibilityHint={option.detail.replace('\n', ' ')}
                        accessibilityState={{ checked }}
                        {...(Platform.OS === 'web'
                          ? { role: 'radio', 'aria-label': option.label, 'aria-checked': checked }
                          : {})}
                        testID={`ShowcaseApproval-${option.id}`}
                        onPress={() => setSelection(option)}
                        style={({ pressed }) => [
                          styles.row,
                          index >= 2 && styles.compactRow,
                          pressed && styles.pressedRow,
                        ]}
                      >
                        <View style={styles.leading}>
                          {symbol(option.symbol, option.icon, 20, elevated ? '#FF9C65' : '#F9F9FB')}
                        </View>
                        <View style={styles.rowText}>
                          <skin.PlacedText style={[styles.label, elevated && styles.elevated]}>
                            {option.label}
                          </skin.PlacedText>
                          <skin.PlacedText style={[styles.detail, elevated && styles.elevatedDetail]}>
                            {option.detail}
                          </skin.PlacedText>
                        </View>
                        <View style={styles.trailing}>
                          {checked ? symbol('checkmark', 'check', 17, '#F9F9FB') : null}
                        </View>
                      </Pressable>
                      {index < APPROVALS.length - 1 ? <View style={styles.divider} /> : null}
                    </View>
                  );
                })}
              </View>
            </skin.SheetScroll>
          </skin.Sheet>
        </SkinThemeBoundary>
      </AppearancePreferenceContextProvider>
    </>
  );
}

const styles = StyleSheet.create({
  trigger: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    borderWidth: 1,
    borderColor: 'rgba(127, 127, 127, 0.35)',
    borderRadius: 12,
    paddingHorizontal: 14,
    paddingVertical: 11,
  },
  triggerValue: { flexDirection: 'row', alignItems: 'center', gap: 8 },
  triggerLabel: { color: '#9A9AA0', fontSize: 15 },
  preview: { height: 458, marginTop: 16, position: 'relative' },
  previewBand: {
    position: 'absolute',
    left: 0,
    right: 0,
    top: 91,
    height: 62,
    borderRadius: 24,
    backgroundColor: '#3A3A3A',
  },
  previewMiddleBand: {
    position: 'absolute',
    left: 6,
    right: 5,
    top: 190,
    height: 42,
    borderRadius: 22,
    backgroundColor: '#272727',
  },
  previewLowerBand: {
    position: 'absolute',
    left: 0,
    right: 0,
    top: 348,
    height: 83,
    borderRadius: 24,
    backgroundColor: '#252525',
  },
  previewAccent: {
    position: 'absolute',
    right: 6,
    top: 381,
    height: 42,
    width: 34,
    borderRadius: 12,
    backgroundColor: '#3053AD',
  },
  indicator: {
    width: 58,
    height: 3,
    backgroundColor: 'rgba(224, 224, 229, 0.43)',
    transform: [{ translateY: -4 }],
  },
  content: { gap: 15, paddingHorizontal: 24, paddingTop: 1, paddingBottom: 16 },
  header: { alignItems: 'center' },
  title: { color: '#F7F7F9', textAlign: 'center', fontSize: 15, lineHeight: 20, fontWeight: '500' },
  link: { color: '#379AFF', fontSize: 15, lineHeight: 19 },
  group: {
    backgroundColor: 'rgba(255, 255, 255, 0.048)',
    borderRadius: 25,
    overflow: 'hidden',
  },
  row: {
    minHeight: 90,
    flexDirection: 'row',
    gap: 13,
    paddingHorizontal: 13,
    paddingVertical: 8,
    alignItems: 'center',
  },
  compactRow: { minHeight: 68 },
  pressedRow: { backgroundColor: 'rgba(255, 255, 255, 0.09)' },
  leading: { width: 24, alignItems: 'center' },
  rowText: { flex: 1, minWidth: 0, gap: 1 },
  label: { color: '#F5F5F7', fontSize: 16, lineHeight: 20 },
  detail: { color: '#AAAAAE', fontSize: 14, lineHeight: 18 },
  elevated: { color: '#FFA16B' },
  elevatedDetail: { color: '#FF955D' },
  trailing: { width: 20, alignItems: 'center' },
  divider: {
    marginLeft: 50,
    height: StyleSheet.hairlineWidth,
    backgroundColor: 'rgba(255, 255, 255, 0.13)',
  },
});
