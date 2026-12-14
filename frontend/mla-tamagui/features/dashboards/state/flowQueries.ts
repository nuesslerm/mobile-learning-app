import { skipToken, useQuery } from '@tanstack/react-query';

import { useDashboardsPorts } from './ports';

export function useFlowCatalog() {
  const { flowGateway } = useDashboardsPorts();
  return useQuery({ queryKey: ['dashboards', 'flow-catalog'], queryFn: () => flowGateway.getCatalog() });
}

export function useFlowFixture(id: number | null) {
  const { flowGateway } = useDashboardsPorts();
  return useQuery({
    queryKey: ['dashboards', 'flow-fixture', id],
    queryFn: id === null ? skipToken : () => flowGateway.getFixture(id),
  });
}
