import { Logger } from '@lib/logging';
import { useSkinTheme } from '@lib/skin';
import { Text } from '@lib/skin/layout';
import { router } from 'expo-router';
import { Pressable, View } from 'react-native';

const SIZE = 72;

/** Who is signed in, over the settings list; pressed, it opens the profile. */
export function ProfileHeader({ name, testID }: { name: string; testID: string }) {
  const { colors } = useSkinTheme();
  const initials = name.split(' ').map((word) => word[0]).join('').slice(0, 2).toUpperCase();
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={`${name}, view profile`}
      testID={testID}
      style={{ alignItems: 'center', gap: 6, paddingVertical: 16 }}
      onPress={() => {
        Logger.info('settings.row.pressed', { href: '/settings/profile', label: 'Profile' });
        router.push('/settings/profile');
      }}
    >
      <View style={{ width: SIZE, height: SIZE, borderRadius: SIZE / 2, alignItems: 'center', justifyContent: 'center', backgroundColor: colors.bgRaised }}>
        <Text variant="title" testID={`${testID}Initials`}>{initials}</Text>
      </View>
      <Text variant="strong" testID={`${testID}Name`}>{name}</Text>
      <Text variant="muted" testID={`${testID}Hint`}>View profile</Text>
    </Pressable>
  );
}
