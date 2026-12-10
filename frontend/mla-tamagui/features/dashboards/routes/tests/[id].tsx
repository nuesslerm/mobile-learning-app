import { profiledRoute } from '@lib/app-platform';
import { useLocalSearchParams } from 'expo-router';
import { useSyncExternalStore } from 'react';

import { TestScreen } from '../../ui/tests/TestScreen';

const subscribeNever = () => () => undefined;

function TestRoute() {
  const params = useLocalSearchParams<{ id: string }>();
  // The export holds one template page for every test: hydrate as that page, then open the test the address names.
  const hydrated = useSyncExternalStore(subscribeNever, () => true, () => false);
  const id = hydrated ? params.id : '[id]';
  return <TestScreen key={id} routeId={id} />;
}

export default profiledRoute('dashboards/tests/[id]', TestRoute);
