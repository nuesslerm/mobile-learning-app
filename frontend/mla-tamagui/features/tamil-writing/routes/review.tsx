import { profiledRoute } from '@lib/app-platform';
import { useLocalSearchParams } from 'expo-router';

import { TamilReviewScreen } from '../ui/TamilReviewScreen';

function TamilReviewRoute() {
  const { lessonId } = useLocalSearchParams<{ lessonId?: string }>();
  return <TamilReviewScreen {...(lessonId ? { lessonId } : {})} />;
}

export default profiledRoute('tamil-writing/review', TamilReviewRoute);
