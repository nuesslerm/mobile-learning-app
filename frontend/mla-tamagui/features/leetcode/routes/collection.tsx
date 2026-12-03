import { profiledRoute } from '@lib/app-platform';
import { useLocalSearchParams } from 'expo-router';

import { AlgorithmsLibraryScreen } from '../ui/library/AlgorithmsLibraryScreen';

function LibraryCollectionRoute() {
  const { collection, search } = useLocalSearchParams<{ collection?: string; search?: string }>();
  return <AlgorithmsLibraryScreen collection={collection ?? 'Algorithms'} focusSearch={search === '1'} />;
}

export default profiledRoute('leetcode/collection', LibraryCollectionRoute);
