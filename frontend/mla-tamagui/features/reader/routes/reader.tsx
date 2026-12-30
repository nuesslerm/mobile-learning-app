import { profiledRoute } from '@lib/app-platform';

import { useReaderSource } from '../di/useReaderSource';
import { ReaderScreen } from '../ui/ReaderScreen';

function ReaderRoute() {
  const ports = useReaderSource();
  return <ReaderScreen ports={ports} />;
}

export default profiledRoute('reader/reader', ReaderRoute);
