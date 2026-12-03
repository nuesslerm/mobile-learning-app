import { profiledRoute } from '@lib/app-platform';
import { useLocalSearchParams } from 'expo-router';

import { TamilTrackScreen } from '../../ui/TamilTrackScreen';
import { tamilPageParams } from '../../di/pageParams';

export const generateStaticParams = tamilPageParams.tracks;

function TamilTrackRoute() {
  const { trackId } = useLocalSearchParams<{ trackId: string }>();
  return <TamilTrackScreen trackId={trackId} />;
}

export default profiledRoute('tamil-writing/tracks/[trackId]', TamilTrackRoute);
