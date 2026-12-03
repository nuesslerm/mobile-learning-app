import { useCodingAgentPorts } from '../state/ports';
import { useState } from 'react';
import { useT3Image } from '../state/useT3Image';
import { ChatImage, ChatImageViewer, Text } from '@lib/skin/ui';
import { View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import type {
  T3Attachment,
  T3Conversation,
} from '../domain/t3Mobile';

function ImageAttachment({
  attachment,
  session,
}: {
  attachment: T3Attachment;
  session?: T3Conversation;
}) {
  const insets = useSafeAreaInsets();
  const { imageActionsFor } = useCodingAgentPorts();
  const [viewing, setViewing] = useState(false);
  const { name } = attachment;
  const { source, failed, actions } = useT3Image(imageActionsFor, session, attachment, viewing);
  return (
    <>
      <ChatImage
        label={source || failed ? name : `Loading ${name}`}
        uri={source?.uri}
        unavailable={failed}
        onOpen={() => setViewing(true)}
      />
      {source && viewing ? (
        <ChatImageViewer
          label={name}
          actions={actions}
          bottomInset={insets.bottom}
          uri={source.uri}
          topInset={insets.top}
          rightInset={insets.right}
          onClose={() => setViewing(false)}
        />
      ) : null}
    </>
  );
}

export function T3ChatAttachments({
  attachments,
  session,
}: {
  attachments: readonly T3Attachment[];
  session?: T3Conversation;
}) {
  return (
    <View style={{ flexDirection: 'row', flexWrap: 'wrap', gap: 8 }}>
      {attachments.map((attachment) =>
        attachment.type === 'image' ? (
          <ImageAttachment
            key={attachment.id}
            attachment={attachment}
            session={session}
          />
        ) : (
          <Text key={attachment.id} selectable>
            {attachment.name}
          </Text>
        )
      )}
    </View>
  );
}
