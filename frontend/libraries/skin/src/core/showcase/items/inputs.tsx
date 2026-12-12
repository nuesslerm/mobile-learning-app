import { useState } from 'react';

import { useSkin } from '../../SkinContext';
import { ShowcaseCompare } from '../showcaseEnv';

export function TextFieldItem() {
  const skin = useSkin();
  const [name, setName] = useState('');
  return (
    <ShowcaseCompare
      itemId="text-field"
      testID="ShowcaseTextField"
      preview={
        <skin.Stack gap="xs">
          <skin.TextField
            testID="ShowcaseNameField"
            label="Your name"
            placeholder="Ada Lovelace"
            value={name}
            onChangeText={setName}
          />
          <skin.Text variant="muted">Rendered by the skin TextField</skin.Text>
        </skin.Stack>
      }
    />
  );
}

export function SwitchItem() {
  const skin = useSkin();
  const [on, setOn] = useState(true);
  return (
    <ShowcaseCompare
      itemId="switch"
      testID="ShowcaseSwitch"
      preview={
        <skin.Switch
          value={on}
          onValueChange={setOn}
          accessibilityLabel="Notifications"
          testID="ShowcaseSwitchControl"
        />
      }
    />
  );
}

export function SegmentedControlItem() {
  const skin = useSkin();
  const [segment, setSegment] = useState<'build' | 'plan'>('build');
  return (
    <ShowcaseCompare
      itemId="segmented-control"
      testID="ShowcaseSegmented"
      preview={
        <skin.Stack gap="sm">
          <skin.SegmentedControl
            options={[
              { value: 'build', label: 'Build' },
              { value: 'plan', label: 'Plan' },
            ]}
            value={segment}
            onChange={(value) => setSegment(value as 'build' | 'plan')}
            testID="Showcase-CodingAgent-Segmented"
          />
          <skin.Text variant="muted">size compact (28 pt)</skin.Text>
          <skin.SegmentedControl
            size="compact"
            options={[
              { value: 'build', label: 'Build' },
              { value: 'plan', label: 'Plan' },
            ]}
            value={segment}
            onChange={(value) => setSegment(value as 'build' | 'plan')}
            testID="Showcase-Segmented-Compact"
          />
        </skin.Stack>
      }
    />
  );
}

export function ChipItem() {
  const skin = useSkin();
  const [mode, setMode] = useState<'build' | 'plan'>('build');
  return (
    <ShowcaseCompare
      itemId="chip"
      testID="ShowcaseChip"
      preview={
        <skin.Row gap="sm" wrap>
          <skin.Chip
            label="Build"
            icon="code"
            selected={mode === 'build'}
            onPress={() => setMode('build')}
            testID="Showcase-CodingAgent-ChipBuild"
          />
          <skin.Chip
            label="Plan"
            icon="sparkles"
            selected={mode === 'plan'}
            onPress={() => setMode('plan')}
            testID="Showcase-CodingAgent-ChipPlan"
          />
          <skin.Chip
            label="Disabled"
            icon="code"
            selected={false}
            onPress={() => undefined}
            testID="Showcase-CodingAgent-ChipDisabled"
          />
        </skin.Row>
      }
    />
  );
}
