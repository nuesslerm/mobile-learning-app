import { profiledRoute } from '@lib/app-platform';
import { useLocalSearchParams } from 'expo-router';
import { useSyncExternalStore } from 'react';

import { CiStepScreen } from '../../../ui/ci/CiStepScreen';

const subscribeNever = () => () => undefined;

function CiStepRoute() {
  const params = useLocalSearchParams<{ id: string }>();
  // The export holds one template page for every step: hydrate as that page, then open the step the address names.
  const hydrated = useSyncExternalStore(subscribeNever, () => true, () => false);
  const id = hydrated ? params.id : '[id]';
  return <CiStepScreen key={id} routeId={id} />;
}

export default profiledRoute('dashboards/ci/step/[id]', CiStepRoute);
