import { dockBottomPadding, useSkinTheme } from '@lib/skin';
import { FloatingBar, FloatingSurface, Icon, PlacedText } from '@lib/skin/ui';
import { router } from 'expo-router';
import { Pressable } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

const tabs = [
  { label: 'Library', icon: 'book-open', path: '/tamil' },
  { label: 'All Topics', icon: 'search', path: '/tamil/all-topics' },
  { label: 'Handwriting', icon: 'pencil', path: '/tamil/handwriting' },
] as const;

export function TamilLibraryDock({ selected, inFlow = false }: { selected?: typeof tabs[number]['label']; inFlow?: boolean }) {
  const colors = useSkinTheme().compact;
  const { bottom } = useSafeAreaInsets();
  const bottomPadding = dockBottomPadding(bottom);
  return <FloatingBar bottom={inFlow ? 0 : bottomPadding}
    style={inFlow ? { position: 'relative', left: 0, right: 0, marginHorizontal: 21, marginBottom: bottomPadding } : { left: 21, right: 21 }}>
    <FloatingSurface tone="overlay" style={{ flex: 1, flexDirection: 'row', borderRadius: 32, padding: 6 }}>
      {tabs.map((tab) => {
        const active = tab.label === selected;
        const color = active ? colors.gold : colors.foreground;
        return <Pressable key={tab.path} accessibilityRole="tab" accessibilityState={{ selected: active }} accessibilityLabel={tab.label}
          testID={tab.label === 'Handwriting' ? 'TamilHandwritingEntry' : `TamilTab-${tab.label}`}
          onPress={() => { if (!active) router.navigate(tab.path); }}
          style={{ flex: 1, minHeight: 48, alignItems: 'center', justifyContent: 'center', borderRadius: 24, backgroundColor: active ? colors.background : 'transparent' }}>
          <Icon name={tab.icon} size={21} color={color} /><PlacedText style={{ color, fontSize: 11, fontWeight: '600' }}>{tab.label}</PlacedText>
        </Pressable>;
      })}
    </FloatingSurface>
  </FloatingBar>;
}
