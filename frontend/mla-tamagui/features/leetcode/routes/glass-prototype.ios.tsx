import { Button, GlassEffectContainer, Host, HStack, Image, Namespace, Text, VStack } from '@expo/ui/swift-ui';
import { Animation, animation, buttonStyle, font, foregroundStyle, frame, glassEffect, glassEffectId, padding } from '@expo/ui/swift-ui/modifiers';
import { Stack } from 'expo-router';
import { useId, useState } from 'react';
import { ScrollView, StyleSheet, View } from 'react-native';

import { profiledRoute } from '@lib/app-platform';

const sample = `def earliest_full_connection(n, logs):
  parent = list(range(n))
  size = [1] * n
  groups = n

  def root(x):
    while parent[x] != x:
      # Skip one link per hop.
      parent[x] = parent[parent[x]]
      x = parent[x]
    return x

  for time, u, v in logs:
    a, b = root(u), root(v)
    if a == b:
      continue
    # Keep the larger root.
    if size[a] < size[b]:
      a, b = b, a
    parent[b] = a
    size[a] += size[b]
    groups -= 1
    if groups == 1:
      return time`;

const modes = ['Smooth', 'Spring', 'Bounce'] as const;
const icons = ['textformat', 'rectangle.split.2x1', 'lightbulb'] as const;
const styles = StyleSheet.create({
  screen: { flex: 1, backgroundColor: '#11151F' },
  code: { paddingVertical: 16, paddingHorizontal: 48 },
  host: { position: 'absolute', right: 44, top: 0, bottom: 0, width: 325 },
});

function GlassPrototype() {
  const id = useId();
  const [panel, setPanel] = useState(-1);
  const [mode, setMode] = useState(1);
  const [size, setSize] = useState(12);
  const expanded = panel !== -1;
  const motion = Animation.spring({ duration: expanded ? 0.38 : 0.28, bounce: [0, 0.16, 0.35][mode] });
  const surface = [
    padding({ all: expanded ? 16 : 3 }),
    glassEffect({ glass: { variant: 'regular', interactive: true }, shape: 'roundedRectangle', cornerRadius: 26 }),
    glassEffectId('reader', id),
  ];
  return (
    <View style={styles.screen}>
      <Stack.Screen options={{ headerShown: false, orientation: 'landscape' }} />
      <ScrollView contentContainerStyle={styles.code}>
        <Host matchContents colorScheme="dark">
          <Text modifiers={[font({ size, design: 'monospaced' }), foregroundStyle('#A8D9FA')]}>{sample}</Text>
        </Host>
      </ScrollView>
      <Host style={styles.host} alignment="trailing" colorScheme="dark" ignoreSafeArea="all">
        <Namespace id={id}>
          <GlassEffectContainer spacing={32} modifiers={[animation(motion, panel)]}>
            {expanded ? (
              <VStack key="panel" spacing={14} modifiers={surface}>
                <Text modifiers={[font({ size: 18, weight: 'semibold' })]}>
                  {['Font size', 'Motion comparison', 'Solution brief'][panel]}
                </Text>
                {panel === 0 && <HStack spacing={10}>
                  {[10, 12, 14].map(pt => <Button key={pt} label={pt + ' pt'} onPress={() => setSize(pt)}
                    modifiers={[buttonStyle(pt === size ? 'glassProminent' : 'glass')]} />)}
                </HStack>}
                {panel === 2 && <Text modifiers={[frame({ width: 248 })]}>
                  Merge smaller groups into larger ones. Path halving shortens future searches. Stop when one group remains.
                </Text>}
                <HStack spacing={5}>
                  {modes.map((label, index) => <Button key={label} label={label} onPress={() => setMode(index)}
                    modifiers={[buttonStyle(index === mode ? 'glassProminent' : 'glass')]} />)}
                </HStack>
                <Button label="Done" onPress={() => setPanel(-1)} modifiers={[buttonStyle('glass')]} />
              </VStack>
            ) : (
              <VStack key="rail" spacing={0} modifiers={surface}>
                {icons.map((icon, index) => <Button key={icon} onPress={() => setPanel(index)} modifiers={[buttonStyle('plain')]}>
                  <Image systemName={icon} size={19} modifiers={[frame({ width: 44, height: 44 })]} />
                </Button>)}
              </VStack>
            )}
          </GlassEffectContainer>
        </Namespace>
      </Host>
    </View>
  );
}

export default profiledRoute('leetcode/glass-prototype.ios', GlassPrototype);
