import type { Skin } from '@lib/skin';

import { ChatMessageText } from '../screens/ChatMessageText';
import { ChatMessageMeta } from '../screens/ChatMessageMeta';
import { ChatToolActivity } from '../screens/ChatToolActivity';
import { ChatSurface, ChatImage, ChatImageViewer } from '../screens/ChatImages';
import { MessageBubble } from '../screens/MessageBubble';

export const chatEntries: Partial<Skin> = { ChatMessageText, ChatMessageMeta, ChatToolActivity, ChatSurface, ChatImage, ChatImageViewer, MessageBubble };
