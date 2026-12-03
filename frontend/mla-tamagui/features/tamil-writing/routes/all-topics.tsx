import { profiledRoute } from '@lib/app-platform';
import { useLocalSearchParams } from 'expo-router';

import { TamilTopicScreen } from '../ui/lessons/TamilTopicScreen';

function TamilAllTopicsRoute() {
  const { section } = useLocalSearchParams<{ section?: string }>();
  return <TamilTopicScreen sectionId={section} />;
}

export default profiledRoute('tamil-writing/all-topics', TamilAllTopicsRoute);
