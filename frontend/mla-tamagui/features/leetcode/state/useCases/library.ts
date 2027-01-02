import type { Handler, Message } from '@lib/use-case';

import type { LibrarySnapshot } from '../../domain/library/library';
import type { LeetCodePorts } from '../../domain/ports';

type Storage = Pick<LeetCodePorts, 'libraryStorage'>;

export type LoadLibrary = Message<'LoadLibrary', Promise<LibrarySnapshot | null>>;
export const loadLibraryHandler: Handler<LoadLibrary, Storage> = (_, { libraryStorage }) => libraryStorage.read();

export type SaveLibrary = Message<'SaveLibrary', Promise<void>> & { library: LibrarySnapshot };
export const saveLibraryHandler: Handler<SaveLibrary, Storage> = ({ library }, { libraryStorage }) => libraryStorage.write(library);

/** The picture a person chooses for a list, or null when they choose none. */
export type PickListCover = Message<'PickListCover', Promise<string | null>>;
export const pickListCoverHandler: Handler<PickListCover, Pick<LeetCodePorts, 'libraryCover'>> = (_, { libraryCover }) => libraryCover.pick();
