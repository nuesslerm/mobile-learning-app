import {
  BottomSheet as ExpoBottomSheet,
  Button as ExpoButton,
  Column,
  Host,
  ListItem as ExpoListItem,
  Picker,
  RNHostView,
  Row as ExpoRow,
  ScrollView as ExpoScrollView,
  Spacer,
  Switch as ExpoSwitch,
  Text as ExpoText,
  TextInput,
} from '@expo/ui';
import {
  ShowcaseSheetBody,
  ShowcaseSheetRows,
  useAnnounceSheet,
} from '@lib/skin';
import { GlassView, isGlassEffectAPIAvailable, isLiquidGlassAvailable } from 'expo-glass-effect';
import { Link } from 'expo-router';
import { useState, type ComponentProps, type ReactNode } from 'react';
import { Platform, StyleSheet, View } from 'react-native';

import { ShowcaseNativeList, showcaseNativeRowModifiers } from './ShowcaseNativeList';
import { expoSheetFill, expoSheetModifiers, expoSheetWidth } from './expoSheetModifiers';

const swiftUI =
  Platform.OS === 'ios'
    ? // eslint-disable-next-line @typescript-eslint/no-require-imports -- SwiftUI image API exists only on iOS
      (require('@expo/ui/swift-ui') as typeof import('@expo/ui/swift-ui'))
    : null;

function ExpoHost({ children }: { children: ReactNode }) {
  return (
    <Host matchContents={{ vertical: true }} style={{ width: '100%' }}>
      <Column spacing={12} alignment="start">
        {children}
      </Column>
    </Host>
  );
}

function ExpoSheetAnnouncement() {
  useAnnounceSheet();
  return null;
}

const SHEET_EXAMPLES = [
  { id: 'Default', label: 'Two snap points', title: 'Two snap points', heights: [85, 50], description: 'Drag the handle to switch between the two heights.' },
  { id: 'Compact', label: 'Compact sheet', title: 'Compact sheet', heights: [40], description: 'A single height for a short message or a quick action.' },
  { id: 'NoBackdrop', label: 'Keep the page interactive', title: 'Interactive background', heights: [35], description: 'Try the item picker on the page behind this sheet.' },
  { id: 'Scroll', label: 'Scrolling body', title: 'Scrolling body', heights: [85] },
  { id: 'Form', label: 'With a text field', title: 'With a text field', heights: [95] },
] as const;

type SheetExample = (typeof SHEET_EXAMPLES)[number];

function ExpoSwitchPreview() {
  const [expoOn, setExpoOn] = useState(true);
  return (
    <ExpoHost>
      <ExpoSwitch
        value={expoOn}
        onValueChange={setExpoOn}
        label="Notifications"
        testID="ShowcaseExpoSwitch"
      />
    </ExpoHost>
  );
}

function ExpoPickerPreview() {
  const [segment, setSegment] = useState<'build' | 'plan'>('build');
  return (
    <ExpoHost>
      <Picker
        selectedValue={segment}
        onValueChange={(value) => setSegment(value as 'build' | 'plan')}
        accessibilityLabel="Mode"
        testID="ShowcaseExpoPicker"
      >
        <Picker.Item label="Build" value="build" />
        <Picker.Item label="Plan" value="plan" />
      </Picker>
    </ExpoHost>
  );
}

function ExpoSheetPreview() {
  const [expoOpen, setExpoOpen] = useState<SheetExample | null>(null);
  const expoExamples = SHEET_EXAMPLES.filter(
    (example) => example.id !== 'NoBackdrop' || Platform.OS === 'ios'
  );

  return (
    <>
      <ExpoHost>
        {expoExamples.map((example) => (
          <ExpoButton
            key={example.id}
            label={example.label}
            variant="outlined"
            onPress={() => setExpoOpen(example)}
            testID={`ShowcaseExpoSheetOpen${example.id}`}
          />
        ))}
        {Platform.OS !== 'ios' ? (
          <ExpoText>Expo supports an interactive sheet background on iOS.</ExpoText>
        ) : null}
      </ExpoHost>
      {expoOpen ? (
        <ExpoBottomSheet
          isPresented
          onDismiss={() => setExpoOpen(null)}
          snapPoints={expoOpen.heights.map((height) => ({ fraction: height / 100 }))}
          modifiers={expoSheetModifiers(expoOpen.id === 'NoBackdrop')}
          contentPadding={{ top: 12, bottom: 12, left: 20, right: 20 }}
          testID="ShowcaseExpoSheet"
        >
          <Column spacing={12} modifiers={expoSheetWidth}>
            <ExpoRow
              alignment="center"
              spacing={12}
              style={{ width: '100%', height: 44, paddingHorizontal: 16 }}
              modifiers={expoSheetWidth}
            >
              <ExpoText textStyle={{ fontSize: 20, fontWeight: '600' }}>
                {expoOpen.title}
              </ExpoText>
              <Spacer flexible />
              <ExpoButton
                label="Close"
                variant="text"
                onPress={() => setExpoOpen(null)}
                style={{ paddingHorizontal: 12, height: 44 }}
                testID="ShowcaseExpoSheetHeaderClose"
              />
            </ExpoRow>
            {expoOpen.id === 'Scroll' ? (
              <ExpoScrollView
                modifiers={[...(expoSheetFill ?? []), ...(expoSheetWidth ?? [])]}
                style={{ paddingHorizontal: 16, paddingBottom: 8 }}
                testID="ShowcaseExpoSheetBody"
              >
                <RNHostView matchContents={{ vertical: true }}>
                  <View>
                    <ExpoSheetAnnouncement />
                    <ShowcaseSheetRows testID="ShowcaseExpoSheet" />
                  </View>
                </RNHostView>
              </ExpoScrollView>
            ) : (
              <RNHostView matchContents={{ vertical: true }}>
                <>
                  {expoOpen.id !== 'NoBackdrop' ? <ExpoSheetAnnouncement /> : null}
                  <ShowcaseSheetBody
                    exampleId={expoOpen.id}
                    description={'description' in expoOpen ? expoOpen.description : undefined}
                    testID="ShowcaseExpoSheet"
                  />
                </>
              </RNHostView>
            )}
          </Column>
        </ExpoBottomSheet>
      ) : null}
    </>
  );
}

export function renderExpoCounterpart(itemId: string): ReactNode {
  switch (itemId) {
    case 'text':
      return (
        <ExpoHost>
          <ExpoText textStyle={{ fontSize: 28, fontWeight: 'bold' }}>Heading 1</ExpoText>
          <ExpoText textStyle={{ fontSize: 22, fontWeight: '600' }}>Heading 2</ExpoText>
          <ExpoText>Body text</ExpoText>
        </ExpoHost>
      );
    case 'button':
      return (
        <ExpoHost>
          <ExpoButton label="Filled" variant="filled" testID="ExpoButtonFilled" />
          <ExpoButton label="Outlined" variant="outlined" testID="ExpoButtonOutlined" />
          <ExpoButton label="Text" variant="text" testID="ExpoButtonText" />
        </ExpoHost>
      );
    case 'text-field':
      return (
        <ExpoHost>
          <TextInput placeholder="Ada Lovelace" accessibilityLabel="Your name (Expo UI)" />
        </ExpoHost>
      );
    case 'switch':
      return <ExpoSwitchPreview />;
    case 'segmented-control':
      return <ExpoPickerPreview />;
    case 'list':
      return (
        <View style={{ height: 168 }}>
          <Host style={{ flex: 1 }}>
            <ShowcaseNativeList>
              <ExpoListItem modifiers={showcaseNativeRowModifiers} onPress={() => undefined}>
                Settings
              </ExpoListItem>
              <ExpoListItem modifiers={showcaseNativeRowModifiers} onPress={() => undefined}>
                Second row
              </ExpoListItem>
              <ExpoText modifiers={showcaseNativeRowModifiers}>Read-only row</ExpoText>
            </ShowcaseNativeList>
          </Host>
        </View>
      );
    case 'sheet':
      return <ExpoSheetPreview />;
    default:
      return undefined;
  }
}

export function renderShowcaseApprovalSymbol(symbol: string, size: number, color: string): ReactNode {
  if (!swiftUI) return undefined;
  return (
    <View style={styles.symbol}>
      <swiftUI.Host matchContents>
        <swiftUI.Image systemName={symbol as ComponentProps<typeof swiftUI.Image>['systemName']} size={size} color={color} />
      </swiftUI.Host>
      {symbol === 'shield' ? (
        <View style={styles.shieldFace}>
          <View style={styles.shieldMarks}>
            <View style={styles.shieldDot} />
            <View style={styles.shieldDot} />
          </View>
          <View style={styles.shieldDash} />
        </View>
      ) : null}
    </View>
  );
}

export function renderShowcaseExternalLink(href: string, label: string): ReactNode {
  return (
    <Link href={href as never} target="_blank" style={styles.link}>
      {label}
    </Link>
  );
}

export function wrapShowcasePickerGlass(button: ReactNode): ReactNode {
  const glass = Platform.OS === 'ios' && isLiquidGlassAvailable() && isGlassEffectAPIAvailable();
  if (!glass) return button;
  return (
    <GlassView style={styles.picker} glassEffectStyle="regular" isInteractive>
      {button}
    </GlassView>
  );
}

const styles = StyleSheet.create({
  picker: { borderRadius: 26 },
  link: { color: '#379AFF', fontSize: 15, lineHeight: 19 },
  symbol: { alignItems: 'center', justifyContent: 'center' },
  shieldFace: { position: 'absolute', top: 6, alignItems: 'center', gap: 2 },
  shieldMarks: { flexDirection: 'row', gap: 3 },
  shieldDot: { width: 2, height: 2, backgroundColor: '#F9F9FB' },
  shieldDash: { width: 4, height: 1, backgroundColor: '#F9F9FB' },
});
