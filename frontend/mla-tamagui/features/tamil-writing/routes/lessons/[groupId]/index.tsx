import { profiledRoute } from '@lib/app-platform';
import { useLocalSearchParams } from 'expo-router';

import { tamilPageParams } from '../../../di/pageParams';
import { TamilTopicScreen } from '../../../ui/lessons/TamilTopicScreen';

export const generateStaticParams = tamilPageParams.topics;

function TamilTopicRoute() {
  const { groupId } = useLocalSearchParams<{ groupId: string }>();
  return <TamilTopicScreen topicId={groupId} />;
}

export default profiledRoute('tamil-writing/lessons/[groupId]/index', TamilTopicRoute);
