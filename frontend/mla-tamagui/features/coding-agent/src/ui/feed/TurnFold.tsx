import { Text } from '@lib/skin/layout';
import { Icon } from '@lib/skin/ui';
import { useState } from 'react';
import { Pressable, View } from 'react-native';

export type TurnFoldProps = {
  turnId: string;
  title: string;
  children?: React.ReactNode;
};

const FOLD = { gap: 4 } as const;
const HEAD = { flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', paddingVertical: 4 } as const;

export function TurnFold({ turnId, title, children }: TurnFoldProps): React.ReactElement {
  const [expanded, setExpanded] = useState(true);

  return (
    <View testID={`TurnFold-${turnId}`} style={FOLD}>
      <Pressable accessibilityRole="button" accessibilityState={{ expanded }} onPress={() => setExpanded((current) => !current)} style={HEAD}>
        <Text variant="muted">{title}</Text>
        <Icon name={expanded ? 'chevron-up' : 'chevron-down'} size={14} tone="muted" />
      </Pressable>
      {expanded ? children : null}
    </View>
  );
}
