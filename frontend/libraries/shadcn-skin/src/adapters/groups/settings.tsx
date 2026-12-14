import type { Skin } from '@lib/skin';

import { HomeSettingsRow } from '../screens/HomeSettingsRow';
import { HomeSettingsGroup } from '../screens/HomeSettingsGroup';
import { HomeSettingsNote } from '../screens/HomeSettingsNote';
import { HomeSettingsScreen } from '../screens/HomeSettingsScreen';
import { HomeSettingsSectionTitle, HomeSettingsSpacer, ChatTextPreview, OptionSheet } from '../screens/settingsExtras';
import { ChatSizeControl, ChatSpacingControl } from '../screens/ChatTextControls';

export const settingsEntries: Partial<Skin> = { HomeSettingsRow, HomeSettingsGroup, HomeSettingsNote, HomeSettingsScreen, HomeSettingsSectionTitle, HomeSettingsSpacer, ChatTextPreview, OptionSheet, ChatSizeControl, ChatSpacingControl };
