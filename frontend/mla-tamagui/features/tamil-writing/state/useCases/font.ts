import type { Handler, Message } from '@lib/use-case';

import type { TamilFontPort } from '../../domain/font';

export type LoadTamilFont = Message<'LoadTamilFont', Promise<void>>;
export const loadTamilFontHandler: Handler<LoadTamilFont, { font: TamilFontPort }> = (_, { font }) => font.load();
