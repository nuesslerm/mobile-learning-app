import * as base from '@lib/tamagui-skin/ui';

import { withLeading } from './leadingUi';

export * from '@lib/tamagui-skin/ui';
export const { ScreenHeader, useScreenHeaderOptions, HomeTabHeader } = withLeading(base);
