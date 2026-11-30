import type { ChipProps, SegmentedControlProps, TabsProps, ToggleGroupProps } from '@lib/skin';
import {
  Chip as DesignChip,
  SegmentedControl as DesignSegmentedControl,
  Tabs as DesignTabs,
  TabsList,
  TabsTrigger,
  Text,
  ToggleGroup as DesignToggleGroup,
  ToggleGroupItem,
} from '@lib/tamagui-design-system';

import { glyph } from './icon';

const item = (testID: string | undefined, value: string) => (testID ? `${testID}-${value}` : undefined);

export function Chip(props: ChipProps) {
  return (
    <DesignChip
      label={props.label}
      icon={props.icon ? glyph(props.icon) : undefined}
      selected={props.selected}
      size={props.size}
      onPress={props.onPress}
      testID={props.testID}
    />
  );
}

export function SegmentedControl(props: SegmentedControlProps) {
  return (
    <DesignSegmentedControl
      options={[...props.options]}
      value={props.value}
      onChange={props.onChange}
      variant={props.variant}
      tone={props.tone}
      density={props.density}
      trackStyle={props.trackStyle}
      thumbStyle={props.thumbStyle}
      testID={props.testID}
    />
  );
}

export function ToggleGroup(props: ToggleGroupProps) {
  return (
    <DesignToggleGroup
      type="single"
      size={props.size === 'sm' ? 'sm' : 'default'}
      value={props.value}
      // pressing the chosen item again would leave none chosen
      onValueChange={(value: string) => value && props.onValueChange(value)}
      testID={props.testID}
    >
      {props.options.map((option) => (
        <ToggleGroupItem key={option.value} value={option.value} testID={item(props.testID, option.value)}>
          <Text variant="small">{option.label}</Text>
        </ToggleGroupItem>
      ))}
    </DesignToggleGroup>
  );
}

export function Tabs(props: TabsProps) {
  return (
    <DesignTabs value={props.value} onValueChange={props.onValueChange} testID={props.testID}>
      <TabsList>
        {props.tabs.map((tab) => (
          <TabsTrigger key={tab.value} value={tab.value} testID={item(props.itemTestID ?? props.testID, tab.value)}>
            {tab.label}
          </TabsTrigger>
        ))}
      </TabsList>
    </DesignTabs>
  );
}
