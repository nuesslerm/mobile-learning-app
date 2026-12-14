import * as base from '@lib/rn-skin/ui';

import { withLeading } from './leadingUi';

export * from '@lib/rn-skin/ui';
export const { ScreenHeader, useScreenHeaderOptions, HomeTabHeader } = withLeading(base);
