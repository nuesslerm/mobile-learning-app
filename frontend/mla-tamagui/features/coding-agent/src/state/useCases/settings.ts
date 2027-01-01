import type { ChatTextPreference } from '@lib/skin';
import type { Handler, Message } from '@lib/use-case';

import type { AppearancePreference, CodingAgentPorts } from '../../domain/ports';

type Preferences = Pick<CodingAgentPorts, 'preferences'>;
type Tokens = Pick<CodingAgentPorts, 'tokenStore'>;

export type LoadChatText = Message<'LoadChatText', Promise<Partial<ChatTextPreference> | null>>;
export const loadChatTextHandler: Handler<LoadChatText, Preferences> = (_, { preferences }) => preferences.readChatText();

/** Keeps how a chat's text looks; null goes back to the default. */
export type SaveChatText = Message<'SaveChatText', Promise<void>> & { chatText: ChatTextPreference | null };
export const saveChatTextHandler: Handler<SaveChatText, Preferences> = ({ chatText }, { preferences }) => preferences.writeChatText(chatText);

export type LoadAppearance = Message<'LoadAppearance', Promise<AppearancePreference>>;
export const loadAppearanceHandler: Handler<LoadAppearance, Preferences> = (_, { preferences }) => preferences.readAppearance();

export type SaveAppearance = Message<'SaveAppearance', Promise<void>> & { appearance: AppearancePreference };
export const saveAppearanceHandler: Handler<SaveAppearance, Preferences> = ({ appearance }, { preferences }) => preferences.writeAppearance(appearance);

/** Whether the person asked for agent notifications. */
export type LoadNotifications = Message<'LoadNotifications', Promise<boolean>>;
export const loadNotificationsHandler: Handler<LoadNotifications, Preferences> = (_, { preferences }) => preferences.readNotificationsEnabled();

export type SaveNotifications = Message<'SaveNotifications', Promise<void>> & { enabled: boolean };
export const saveNotificationsHandler: Handler<SaveNotifications, Preferences> = ({ enabled }, { preferences }) => preferences.writeNotificationsEnabled(enabled);

/** When the person last asked for an update check, or null when never. */
export type LoadLastUpdateCheck = Message<'LoadLastUpdateCheck', Promise<number | null>>;
export const loadLastUpdateCheckHandler: Handler<LoadLastUpdateCheck, Preferences> = (_, { preferences }) => preferences.readLastUpdateCheckAt();

export type SaveLastUpdateCheck = Message<'SaveLastUpdateCheck', Promise<void>> & { at: number };
export const saveLastUpdateCheckHandler: Handler<SaveLastUpdateCheck, Preferences> = ({ at }, { preferences }) => preferences.writeLastUpdateCheckAt(at);

export type LoadToken = Message<'LoadToken', Promise<string | null>>;
export const loadTokenHandler: Handler<LoadToken, Tokens> = (_, { tokenStore }) => tokenStore.read();

/** Keeps the token of the agent's API; an empty one forgets it. */
export type SaveToken = Message<'SaveToken', Promise<void>> & { token: string };
export const saveTokenHandler: Handler<SaveToken, Tokens> = ({ token }, { tokenStore }) => (token === '' ? tokenStore.clear() : tokenStore.write(token));
