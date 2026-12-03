import { profiledRoute } from '@lib/app-platform';
import { useLocalSearchParams } from 'expo-router';

import { tamilPageParams } from '../di/pageParams';
import { TamilLessonPad } from '../ui/TamilWriteScreen';

export const generateStaticParams = tamilPageParams.lessons;

function TamilLessonRoute() {
  const { lessonId } = useLocalSearchParams<{ lessonId: string }>();
  return <TamilLessonPad lessonId={lessonId} />;
}

export default profiledRoute('tamil-writing/[lessonId]', TamilLessonRoute);
