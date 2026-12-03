import { profiledRoute } from '@lib/app-platform';
import { TamilTracksScreen } from '../../ui/TamilTracksScreen';

function TamilTracksRoute() {
  return <TamilTracksScreen />;
}

export default profiledRoute('tamil-writing/tracks/index', TamilTracksRoute);
