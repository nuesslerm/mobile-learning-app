import { View } from 'react-native';
import { Glass } from './GlassMenu';
import { Action, type RailProps } from './Action';

export function Rail({ groups }: RailProps) {
  return (
    <View style={{ gap: 8 }}>
      {groups.map((items) => (
        <Glass key={items[0]?.id}>
          {items.map((item) => (
            <Action key={item.id} {...item} />
          ))}
        </Glass>
      ))}
    </View>
  );
}
