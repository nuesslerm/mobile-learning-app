import * as base from '@lib/shadcn-skin/ui';

import { withLeading } from './leadingUi';

export * from '@lib/shadcn-skin/ui';
export const { ScreenHeader, useScreenHeaderOptions, HomeTabHeader } = withLeading(base);
