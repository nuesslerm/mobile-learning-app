import { resolveBootSkin } from './bootSkin';
import { SKIN_BUNDLES } from './labSkins';

const layout = SKIN_BUNDLES![resolveBootSkin()].layout;

export const Row = layout.Row;
export const Stack = layout.Stack;
