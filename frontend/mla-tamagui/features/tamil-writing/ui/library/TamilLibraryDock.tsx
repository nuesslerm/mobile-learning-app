import { dockBottomPadding } from '@lib/skin';
import { TabDock } from '@lib/skin/ui';
import { router } from 'expo-router';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

const tabs = [
  { id: 'Library', label: 'Library', icon: 'book-open', path: '/tamil', testID: 'TamilTab-Library' },
  { id: 'All Topics', label: 'All Topics', icon: 'search', path: '/tamil/all-topics', testID: 'TamilTab-All Topics' },
  { id: 'Handwriting', label: 'Handwriting', icon: 'pencil', path: '/tamil/handwriting', testID: 'TamilHandwritingEntry' },
] as const;

export function TamilLibraryDock({ selected, inFlow = false }: { selected?: typeof tabs[number]['label']; inFlow?: boolean }) {
  const { bottom } = useSafeAreaInsets();
  const bottomPadding = dockBottomPadding(bottom);
  return <TabDock items={tabs} value={selected} bottom={inFlow ? 0 : bottomPadding}
    style={inFlow ? { position: 'relative', left: 0, right: 0, marginHorizontal: 21, marginBottom: bottomPadding } : undefined}
    onSelect={(id) => { if (id !== selected) router.navigate(tabs.find((tab) => tab.id === id)!.path); }} />;
}
