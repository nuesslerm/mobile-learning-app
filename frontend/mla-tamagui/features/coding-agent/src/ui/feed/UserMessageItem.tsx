import { useSkin } from '@lib/skin';
import { View } from 'react-native';

import type { ThreadFeedEntry } from '../../domain';

export type UserMessageItemProps = {
  entry: Extract<ThreadFeedEntry, { kind: 'user-message' }>;
};

export function UserMessageItem({ entry }: UserMessageItemProps): React.ReactElement {
  const { ChatMessageText, MessageBubble } = useSkin();
  return (
    <View testID={`UserMessage-${entry.id}`}>
      <MessageBubble role="user">
        <ChatMessageText text={entry.message.text} tone="user" />
      </MessageBubble>
    </View>
  );
}
