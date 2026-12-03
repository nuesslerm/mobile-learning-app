import { useCopyFeedback, type ChatMessageMetaProps } from '@lib/skin';
import { Pressable, StyleSheet, Text, View } from 'react-native';
import Copy from 'lucide-react-native/dist/esm/icons/copy.mjs';
import Check from 'lucide-react-native/dist/esm/icons/check.mjs';
import { useChatPalette } from './chatPalette';

export function ChatMessageMeta({ time, accessibleTime, onCopy }: ChatMessageMetaProps) {
  const colors = useChatPalette();
  const { status, copy } = useCopyFeedback();
  const copied = status === 'copied';
  return <View style={styles.meta}>
    {time && <Text accessibilityLabel={accessibleTime} style={[styles.time, {color: colors.textMuted}]}>{time}</Text>}
    {onCopy && <Pressable accessibilityRole="button" accessibilityLabel={copied ? 'Copied' : 'Copy message'}
      hitSlop={6} style={styles.copy} onPress={() => void copy(onCopy)}>
      {copied ? <Check size={14} color={colors.textMuted}/> : <Copy size={14} color={colors.textMuted}/>}
    </Pressable>}
  </View>;
}
const styles = StyleSheet.create({
  meta: {flexDirection: 'row', alignItems: 'center', gap: 6},
  time: {fontSize: 12, lineHeight: 18, fontVariant: ['tabular-nums']},
  copy: {width: 24, height: 24, marginHorizontal: -5, alignItems:'center', justifyContent:'center'},
});
