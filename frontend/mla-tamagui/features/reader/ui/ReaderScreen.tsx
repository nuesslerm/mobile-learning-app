import { useOnUnmount } from '@lib/effects';
import type { IconName } from '@lib/skin';
import { Icon, PlacedText, useReducedMotion } from '@lib/skin/ui';
import { useRef, useState } from 'react';
import { Animated, Platform, Pressable, ScrollView, StyleSheet, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import type { ReaderAnswer, ReaderSource } from '../domain/answer';
import { columnBreak } from '../domain/columnBreak';
import { CodeListing } from './CodeListing';
import { History } from './History';

function ExplanationPane({ answer }: { answer: ReaderAnswer }) {
  const { question, explanation } = answer;
  return (
    <ScrollView showsVerticalScrollIndicator={false} testID="ReaderExplanation" contentContainerStyle={styles.content}>
      <PlacedText style={styles.question}>{question}</PlacedText>
      {explanation && (
        <>
          <PlacedText style={styles.answer}>{explanation.answer}</PlacedText>
          <View style={styles.examples}>
            {explanation.examples.map((example) => (
              <PlacedText key={example} style={styles.example}>{example}</PlacedText>
            ))}
          </View>
          <PlacedText style={styles.takeaway}>{explanation.takeaway}</PlacedText>
          {explanation.walkthrough.map((step) => <PlacedText key={step} style={styles.detail}>{step}</PlacedText>)}
          <PlacedText style={styles.detail}>{explanation.cost}</PlacedText>
        </>
      )}
    </ScrollView>
  );
}

function Action({ id, label, icon, press, active }: {
  id: string;
  label: string;
  icon?: IconName;
  press: () => void;
  active?: boolean;
}) {
  return (
    <Pressable testID={id} accessibilityRole="button" accessibilityLabel={label}
      accessibilityState={{ selected: active }} onPress={press} style={styles.button}>
      {icon ? <Icon name={icon} color={active ? '#84e6d1' : '#f1f5fc'} size={21} />
        : <PlacedText style={styles.symbol}>?</PlacedText>}
    </Pressable>
  );
}

export function ReaderScreen({ source }: { source: ReaderSource }) {
  const [answer, setAnswer] = useState<ReaderAnswer>();
  const [expanded, setExpanded] = useState(true);
  const [history, setHistory] = useState(false);
  const [focused, setFocused] = useState(false);
  const [selected, setSelected] = useState<string>();
  const reduced = useReducedMotion();
  const [opacity] = useState(() => new Animated.Value(1));
  const [reveal] = useState(() => new Animated.Value(0));
  const scrollY = useRef(0);
  const viewport = useRef(0);
  const [anchor, setAnchor] = useState(0);
  function brighten() {
    opacity.setValue(1);
    Animated.timing(opacity, { toValue: 0.1, delay: 2000, duration: reduced ? 0 : 200,
      useNativeDriver: Platform.OS !== 'web', isInteraction: false }).start();
  }
  function toggle() {
    brighten();
    setAnchor(scrollY.current > 0 ? viewport.current + scrollY.current : 0);
    setExpanded(!expanded);
    reveal.setValue(expanded ? 1 : -1);
    Animated.timing(reveal, { toValue: 0, duration: reduced ? 0 : 160,
      useNativeDriver: Platform.OS !== 'web' }).start();
  }
  const stop = useRef<() => void>(undefined);
  useOnUnmount(() => {
    stop.current?.();
    opacity.stopAnimation();
    reveal.stopAnimation();
  });
  const insets = useSafeAreaInsets();
  const bottom = Math.max(22, insets.bottom);
  const start = () => {
    if (stop.current) return;
    brighten();
    setAnswer({});
    stop.current = source.start((part) => setAnswer((prior) => ({ ...prior, ...part })));
  };
  const choices = answer?.alternatives ?? [];
  const choice = choices.find((item) => item.id === selected);
  const sections = choice?.code ?? answer?.code ?? [];
  const visibility = { visibleSteps: focused ? choice?.focusSteps : undefined, showFull: () => setFocused(false) };
  const split = columnBreak(sections, visibility.visibleSteps);
  const active = selected ?? 'base';
  const motion = {
    opacity: reveal.interpolate({ inputRange: [-1, 0, 1], outputRange: [0.2, 1, 0.2] }),
    transform: [{ translateX: Animated.multiply(reveal, -18) }],
  };
  return (
    <View style={styles.screen} testID="LandscapeReader">
      {answer && (
        <>
          <ScrollView key={active} testID="ReaderCode" showsVerticalScrollIndicator={false} style={styles.pane}
            onLayout={(event) => { viewport.current = event.nativeEvent.layout.height; }}
            onScroll={(event) => { scrollY.current = Math.max(0, event.nativeEvent.contentOffset.y); }}
            scrollEventThrottle={32}
            contentContainerStyle={{ paddingLeft: Math.max(18, insets.left), paddingBottom: 76, minHeight: expanded ? 0 : anchor }}>
            <CodeListing sections={expanded ? sections : sections.slice(0, split)} {...visibility} />
          </ScrollView>
          <Animated.View style={[styles.pane, !expanded && styles.hidden, motion]}
            accessibilityElementsHidden={!expanded || history} importantForAccessibility={expanded && !history ? 'auto' : 'no-hide-descendants'}>
            <ExplanationPane key={active} answer={{ ...answer, explanation: choice?.explanation ?? answer.explanation }} />
          </Animated.View>
          {!expanded && (
            <Animated.View style={[styles.pane, motion]}>
              <ScrollView showsVerticalScrollIndicator={false}
                contentContainerStyle={{ paddingRight: insets.right, paddingBottom: 76 }}>
                <CodeListing sections={sections.slice(split)} {...visibility} />
              </ScrollView>
            </Animated.View>
          )}
          {history && (
            <History alternatives={choices} current={selected} select={(id) => {
              brighten();
              setSelected(id);
              setHistory(false);
            }} />
          )}
        </>
      )}
      <Animated.View onTouchStart={brighten} style={[styles.actions, { bottom, right: Math.max(9, insets.right),
        opacity: !answer || history ? 1 : opacity }]}>
        {!answer ? (
          <>
            <PlacedText style={styles.hint}>{source.prompt}</PlacedText>
            <Action id="ReaderStart" label="New problem" icon="plus" press={start} />
          </>
        ) : history ? (
          <Action id="ReaderCloseHistory" icon="x" label="Close history" press={() => { brighten(); setHistory(false); }} />
        ) : expanded ? (
          <>
            <View style={styles.navigation}>
              <Icon name="chevron-left" color="#8391a7" size={18} />
              <PlacedText style={styles.position}>1 / 1</PlacedText>
              <Icon name="chevron-right" color="#8391a7" size={18} />
            </View>
            <View style={styles.rail}>
              {choice && <Action id="ReaderFocus" label={focused ? 'Show full code' : 'Focus'}
                active={focused} icon={focused ? 'maximize-2' : 'minimize-2'} press={() => setFocused(!focused)} />}
              <Action id="ReaderHistory" label="History" icon={choices.length && !choice ? 'network' : 'clock'}
                press={() => setHistory(true)} />
              <Action id="ReaderToggle" label="Minimize explanation" icon="chevron-down" press={toggle} />
            </View>
          </>
        ) : <Action id="ReaderToggle" label="Open explanation" press={toggle} />}
      </Animated.View>
    </View>
  );
}

const styles = StyleSheet.create({
  screen: { flex: 1, flexDirection: 'row', backgroundColor: '#101520' },
  pane: { flexGrow: 0, flexShrink: 0, width: '50%', backgroundColor: '#151d2b' },
  content: { paddingHorizontal: 9, paddingTop: 10, paddingBottom: 84, gap: 10 },
  question: { color: '#84e6d1', fontWeight: '600', fontSize: 15, lineHeight: 19 },
  answer: { color: '#f1f5fc', fontSize: 15, lineHeight: 20 },
  examples: { backgroundColor: '#202d40', padding: 10, borderRadius: 9, gap: 6 },
  example: { color: '#ffd390', fontSize: 15, lineHeight: 20, fontWeight: '500' },
  takeaway: { color: '#eef3fa', fontSize: 15, fontWeight: '600' },
  detail: { color: '#b7c8df', fontSize: 14, lineHeight: 19 },
  actions: { position: 'absolute', flexDirection: 'row', alignItems: 'flex-end', gap: 8 },
  hidden: { display: 'none' },
  hint: { lineHeight: 44, color: '#b4c3d7', fontSize: 15 },
  navigation: { height: 44, paddingHorizontal: 10, flexDirection: 'row', alignItems: 'center', gap: 12,
    backgroundColor: '#1c2739ed', borderRadius: 22, borderWidth: 1, borderColor: '#435065' },
  position: { color: '#e3eaf6', fontSize: 14, fontVariant: ['tabular-nums'] },
  rail: { borderRadius: 22, backgroundColor: '#1b2432f5' },
  button: { width: 44, height: 44, alignItems: 'center', justifyContent: 'center', borderRadius: 22,
    backgroundColor: '#1b2432ed' },
  symbol: { color: '#84e6d1', fontSize: 22, lineHeight: 28 },
});
