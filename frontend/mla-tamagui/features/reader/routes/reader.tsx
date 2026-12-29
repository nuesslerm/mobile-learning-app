import { profiledRoute } from '@lib/app-platform';

import { useReaderSource } from '../di/useReaderSource';
import { ReaderScreen } from '../ui/ReaderScreen';

function ReaderRoute() {
  const source = useReaderSource();
  return <ReaderScreen source={source} />;
}

export default profiledRoute('reader/reader', ReaderRoute);
