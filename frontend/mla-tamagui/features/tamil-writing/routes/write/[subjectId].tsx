import { profiledRoute } from '@lib/app-platform';
import { useLocalSearchParams } from 'expo-router';

import { TamilWriteScreen } from '../../ui/TamilWriteScreen';
import { tamilPageParams } from '../../di/pageParams';

export const generateStaticParams = tamilPageParams.subjects;

function TamilWriteRoute() {
  const { subjectId, lessonId } = useLocalSearchParams<{ subjectId: string; lessonId?: string }>();
  // A link to another subject updates this screen's params in place; the key gives the new subject an empty pad.
  return <TamilWriteScreen key={subjectId} subjectId={subjectId} lessonId={lessonId} />;
}

export default profiledRoute('tamil-writing/write/[subjectId]', TamilWriteRoute);
