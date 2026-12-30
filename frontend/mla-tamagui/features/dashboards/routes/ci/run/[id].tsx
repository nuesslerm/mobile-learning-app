import { profiledRoute } from '@lib/app-platform';
import { useLocalSearchParams } from 'expo-router';
import { useSyncExternalStore } from 'react';

import { CiRunScreen } from '../../../ui/ci/CiRunScreen';

const subscribeNever = () => () => undefined;

function CiRunRoute() {
  const params = useLocalSearchParams<{ id: string; job?: string }>();
  // The export holds one template page for every run: hydrate as that page, then open the run the address names.
  const hydrated = useSyncExternalStore(subscribeNever, () => true, () => false);
  const id = hydrated ? params.id : '[id]';
  return <CiRunScreen key={`${id}|${params.job ?? ''}`} runId={id} openedJob={hydrated ? (params.job ?? null) : null} />;
}

export default profiledRoute('dashboards/ci/run/[id]', CiRunRoute);
