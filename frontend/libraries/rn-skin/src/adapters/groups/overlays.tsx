import type { Skin } from '@lib/skin';

import { BottomSheet } from '../layout/bottomSheet';
import { AlertDialog, ContentDialog, PageSheet, PromptDialog, Sheet, SheetHeader, SheetPager, SheetScroll } from '../layout/overlays';

export const overlaysEntries: Partial<Skin> = { Sheet, SheetScroll, SheetHeader, PageSheet, SheetPager, AlertDialog, PromptDialog, ContentDialog, BottomSheet };
