import type { Handler, Message } from '@lib/use-case';

import type { ChatImageFile, ImageActions } from '../../domain/imageActions';
import type { AppUpdateCheck, CodingAgentPorts, PairingCameraPermission } from '../../domain/ports';

type Camera = Pick<CodingAgentPorts, 'pairingCamera'>;
type Updates = Pick<CodingAgentPorts, 'appUpdate'>;

export interface AppInfo {
  /** The app's version, e.g. "1.0.0"; null when the build carries none. */
  version: string | null;
  /** The native build number; null when the build carries none. */
  build: string | null;
}

export type LoadAppInfo = Message<'LoadAppInfo', Promise<AppInfo>>;
export const loadAppInfoHandler: Handler<LoadAppInfo, Pick<CodingAgentPorts, 'appInfo'>> = async (_, { appInfo }) => {
  const [version, build] = await Promise.all([appInfo.version(), appInfo.build()]);
  return { version, build };
};

export type CheckForUpdate = Message<'CheckForUpdate', Promise<AppUpdateCheck>>;
export const checkForUpdateHandler: Handler<CheckForUpdate, Updates> = (_, { appUpdate }) => appUpdate.checkNow();

export type InstallUpdate = Message<'InstallUpdate', Promise<void>> & { updateId: string };
export const installUpdateHandler: Handler<InstallUpdate, Updates> = ({ updateId }, { appUpdate }) => appUpdate.install(updateId);

/** Opens a page outside the app. */
export type OpenLink = Message<'OpenLink', Promise<void>> & { url: string };
export const openLinkHandler: Handler<OpenLink, Pick<CodingAgentPorts, 'externalLinks'>> = ({ url }, { externalLinks }) => externalLinks.open(url);

export type CopyMessage = Message<'CopyMessage', Promise<boolean>> & { text: string };
export const copyMessageHandler: Handler<CopyMessage, Pick<CodingAgentPorts, 'copyMessage'>> = ({ text }, { copyMessage }) => copyMessage(text);

/** What this device can do with a picture of a chat. */
export type LoadImageActions = Message<'LoadImageActions', Promise<ImageActions>> & { image: ChatImageFile; signal: AbortSignal };
export const loadImageActionsHandler: Handler<LoadImageActions, Pick<CodingAgentPorts, 'imageActionsFor'>> = async ({ image, signal }, { imageActionsFor }) =>
  imageActionsFor(image, signal);

/** Copies, saves or shares a picture, one of the `actions` its device offers. */
export type ActOnImage = Message<'ActOnImage', Promise<void>> & { actions: ImageActions; action: keyof ImageActions };
export const actOnImageHandler: Handler<ActOnImage> = async ({ actions, action }) => actions[action]?.();

export type LoadCameraPermission = Message<'LoadCameraPermission', Promise<PairingCameraPermission>>;
export const loadCameraPermissionHandler: Handler<LoadCameraPermission, Camera> = (_, { pairingCamera }) => pairingCamera.get();

export type AskForCamera = Message<'AskForCamera', Promise<PairingCameraPermission>>;
export const askForCameraHandler: Handler<AskForCamera, Camera> = (_, { pairingCamera }) => pairingCamera.request();

export type PastePairingLink = Message<'PastePairingLink', Promise<string>>;
export const pastePairingLinkHandler: Handler<PastePairingLink, Pick<CodingAgentPorts, 'pastePairingLink'>> = async (_, { pastePairingLink }) => {
  if (!pastePairingLink) throw new Error('This device cannot paste a pairing link.');
  return pastePairingLink();
};
