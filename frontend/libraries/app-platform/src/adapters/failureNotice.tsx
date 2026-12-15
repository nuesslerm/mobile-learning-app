import React from 'react';
import { Pressable, StyleSheet, Text, View } from 'react-native';

/** What stands in for a failed route or feature: skin-free, so it still renders when the failure is the skin's. */
export function FailureNotice({ onRetry }: { onRetry: () => void }) {
  return (
    <View style={styles.notice}>
      <Text style={styles.text}>Something went wrong.</Text>
      <Pressable accessibilityRole="button" onPress={onRetry}>
        <Text style={styles.action}>Try again</Text>
      </Pressable>
    </View>
  );
}

const styles = StyleSheet.create({
  notice: { flex: 1, alignItems: 'center', justifyContent: 'center', gap: 12, backgroundColor: '#000' },
  text: { color: '#fff', fontSize: 17 },
  action: { color: '#f5a623', fontSize: 17 },
});
