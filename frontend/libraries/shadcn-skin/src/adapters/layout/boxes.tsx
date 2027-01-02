import type { BoxProps } from '@lib/skin/layout';

import { Row as SkinRow, Stack as SkinStack } from './layout';

export { useShadcnBoxStyle } from './layout';

// What a screen imports statically in a build made for this skin: the boxes the skin object carries, under the static props.
export function Row({ fill, distribute, ...rest }: BoxProps) {
  return <SkinRow {...rest} grow={fill} justify={distribute} />;
}

export function Stack({ fill, distribute, ...rest }: BoxProps) {
  return <SkinStack {...rest} grow={fill} justify={distribute} />;
}

export { Text } from './layout';
