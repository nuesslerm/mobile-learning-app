import { profiledRoute } from '@lib/app-platform';
import { TamilLibraryScreen } from '../ui/library/TamilLibraryScreen';

function TamilCourseRoute() {
  return <TamilLibraryScreen />;
}

export default profiledRoute('tamil-writing/index', TamilCourseRoute);
