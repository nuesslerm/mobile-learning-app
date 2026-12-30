// Pairing and capture must work before Metro can deliver a second bundle.
import * as fileSystemApi from 'expo-file-system';
import * as secureStoreApi from 'expo-secure-store';
import * as photoPickerApi from 'expo-image-picker';
import * as cryptoModuleApi from 'expo-crypto';
import * as pasteboardApi from 'expo-clipboard';

export const fileSystem = () => Promise.resolve(fileSystemApi);
export const secureStore = () => Promise.resolve(secureStoreApi);
export const photoPicker = () => Promise.resolve(photoPickerApi);
export const cryptoModule = () => Promise.resolve(cryptoModuleApi);
export const pasteboard = () => Promise.resolve(pasteboardApi);
