import { skipToken, useQuery } from '@tanstack/react-query';

import { useDashboards } from './useCases';

export function useFlowCatalog() {
  const run = useDashboards();
  return useQuery({ queryKey: ['dashboards', 'flow-catalog'], queryFn: () => run({ kind: 'LoadFlowCatalog' }) });
}

export function useFlowFixture(id: number | null) {
  const run = useDashboards();
  return useQuery({
    queryKey: ['dashboards', 'flow-fixture', id],
    queryFn: id === null ? skipToken : () => run({ kind: 'LoadFlowFixture', id }),
  });
}
