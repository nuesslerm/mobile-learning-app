import { profiledRoute } from '@lib/app-platform';
import { SkinThemeBoundary } from '@lib/skin';

import { TamilWritingContainer } from '../di/TamilWritingContainer';
import { TamilStack } from '../ui/TamilStack';

function TamilWritingLayout() {
  return (
    <TamilWritingContainer>
      <SkinThemeBoundary>
        <TamilStack />
      </SkinThemeBoundary>
    </TamilWritingContainer>
  );
}

export default profiledRoute('tamil-writing/_layout', TamilWritingLayout);
