import { profiledRoute } from '@lib/app-platform';
import { useLocalSearchParams } from 'expo-router';

import { ProblemDetailScreen } from '../../ui/library/ProblemDetailScreen';

function ProblemDetailRoute() {
  const { id } = useLocalSearchParams<{ id: string }>();
  return <ProblemDetailScreen key={id} id={id} />;
}

export default profiledRoute('leetcode/[id]/problem', ProblemDetailRoute);
