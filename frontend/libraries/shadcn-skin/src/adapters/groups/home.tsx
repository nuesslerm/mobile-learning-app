import type { Skin } from '@lib/skin';

import { HomeSurface } from '../screens/HomeSurface';
import { HomeTabBar } from '../screens/HomeTabBar';
import { HomeTabHeader } from '../screens/HomeTabHeader';
import { HomeEmptyState } from '../screens/HomeEmptyState';
import { HomeSearchField } from '../screens/HomeSearchField';
import { HomeAgentSection } from '../screens/HomeAgentSection';
import { HomeActionSheet } from '../screens/HomeActionSheet';
import { BrandMark } from '../screens/BrandMark';
import { PairDesktopButton } from '../screens/PairDesktopButton';
import { UnpairedHome } from '../screens/UnpairedHome';
import { OnboardingChoice } from '../screens/OnboardingChoice';
import { NotificationChoices } from '../screens/NotificationChoices';

export const homeEntries: Partial<Skin> = { HomeSurface, HomeTabBar, HomeTabHeader, HomeEmptyState, HomeSearchField, HomeAgentSection, HomeActionSheet, BrandMark, PairDesktopButton, UnpairedHome, OnboardingChoice, NotificationChoices };
