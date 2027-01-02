import { profiledRoute } from '@lib/app-platform';

import { ReaderContainer } from '../di/ReaderContainer';
import { ReaderScreen } from '../ui/ReaderScreen';

function ReaderRoute() {
  return (
    <ReaderContainer>
      <ReaderScreen />
    </ReaderContainer>
  );
}

export default profiledRoute('reader/reader', ReaderRoute);
