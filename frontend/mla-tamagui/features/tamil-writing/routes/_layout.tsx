import { SkinThemeBoundary } from '@lib/skin';

import { TamilWritingContainer } from '../di/TamilWritingContainer';
import { TamilStack } from '../ui/TamilStack';

export default function TamilWritingLayout() {
  return (
    <TamilWritingContainer>
      <SkinThemeBoundary>
        <TamilStack />
      </SkinThemeBoundary>
    </TamilWritingContainer>
  );
}
