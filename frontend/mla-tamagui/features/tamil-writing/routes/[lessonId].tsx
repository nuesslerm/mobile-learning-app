import { useLocalSearchParams } from 'expo-router';

import { tamilPageParams } from '../di/pageParams';
import { TamilLessonPad } from '../ui/TamilWriteScreen';

export const generateStaticParams = tamilPageParams.lessons;

export default function TamilLessonRoute() {
  const { lessonId } = useLocalSearchParams<{ lessonId: string }>();
  return <TamilLessonPad lessonId={lessonId} />;
}
