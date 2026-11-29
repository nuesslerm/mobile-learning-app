import type { BoxProps } from '@lib/skin/ui';

import { Row as SkinRow, Stack as SkinStack } from './layout/layout';

// What a screen imports statically in a build made for this skin: the same boxes the skin object carries, under the static names.
export function Row({ fill, distribute, ...rest }: BoxProps) {
  return <SkinRow {...rest} grow={fill} justify={distribute} />;
}

export function Stack({ fill, distribute, ...rest }: BoxProps) {
  return <SkinStack {...rest} grow={fill} justify={distribute} />;
}
