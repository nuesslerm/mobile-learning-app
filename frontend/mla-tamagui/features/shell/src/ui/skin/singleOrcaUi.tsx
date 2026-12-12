import * as base from '@lib/orca-skin/ui';

import { withLeading } from './leadingUi';

export * from '@lib/orca-skin/ui';
export const { ScreenHeader, useScreenHeaderOptions, HomeTabHeader } = withLeading(base);
