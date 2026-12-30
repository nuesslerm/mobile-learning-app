import { profiledRoute } from '@lib/app-platform';
import { useLocalSearchParams } from 'expo-router';
import { useSyncExternalStore } from 'react';

import { CiStepsScreen } from '../../../ui/ci/CiStepsScreen';

const subscribeNever = () => () => undefined;

function CiStepsRoute() {
  const params = useLocalSearchParams<{ id: string; job?: string; step?: string }>();
  // The export holds one template page for every run: hydrate as that page, then open the run the address names.
  const hydrated = useSyncExternalStore(subscribeNever, () => true, () => false);
  const id = hydrated ? params.id : '[id]';
  return <CiStepsScreen key={`${id}|${params.job ?? ''}|${params.step ?? ''}`} runId={id} focus={hydrated && params.job ? { job: params.job, stepNo: params.step ? Number(params.step) : null } : null} />;
}

export default profiledRoute('dashboards/ci/steps/[id]', CiStepsRoute);
