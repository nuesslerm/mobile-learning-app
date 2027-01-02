import { useSkinTheme, type ChipProps, type RangePillsProps, type SegmentedControlProps, type TabsProps, type ToggleGroupProps } from '@lib/skin';
import {
  Chip as DesignChip,
  RangePills as DesignRangePills,
  SegmentedControl as DesignSegmentedControl,
  Tabs as DesignTabs,
  TabsList,
  TabsTrigger,
  Text,
  ToggleGroup as DesignToggleGroup,
  ToggleGroupItem,
  UnderlineTabs,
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
      strong={props.strong}
      onPress={props.onPress}
      testID={props.testID}
    />
  );
}

// the skin knows the scheme in use; the Tamagui theme name does not always say dark under a dark page
const COMPACT_DARK = { track: { backgroundColor: 'rgba(118,118,128,0.24)' }, thumb: { backgroundColor: '#636366', shadowOpacity: 0 } };

export function SegmentedControl(props: SegmentedControlProps) {
  const dark = useSkinTheme().scheme === 'dark' && props.size === 'compact';
  return (
    <DesignSegmentedControl
      options={[...props.options]}
      value={props.value}
      onChange={props.onChange}
      variant={props.variant}
      tone={props.tone}
      density={props.density}
      size={props.size}
      trackStyle={dark ? { ...COMPACT_DARK.track, ...props.trackStyle } : props.trackStyle}
      thumbStyle={dark ? { ...COMPACT_DARK.thumb, ...props.thumbStyle } : props.thumbStyle}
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
  if (props.variant === 'underline') {
    return <UnderlineTabs options={props.tabs} value={props.value} onValueChange={props.onValueChange} testID={props.testID} itemTestID={props.itemTestID} />;
  }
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

export function RangePills(props: RangePillsProps) {
  return <DesignRangePills options={props.options} value={props.value} onChange={props.onChange} accessibilityLabel={props.accessibilityLabel} testID={props.testID} />;
}
