import { useRef, useState } from 'react';
import { View } from 'react-native';
import { Logger } from '@lib/logging';
import { Row, Stack, Text } from '@lib/skin/layout';
import { Button } from '@lib/skin/ui';
import type { HeldTurn, T3Conversation } from '../domain/t3Mobile';
import { T3ChatAttachments } from './T3ChatAttachments';

export function T3HeldQueue({ turns, session, newId }: {
  turns: HeldTurn[];
  session?: T3Conversation;
  newId: () => string;
}) {
  const updating = useRef(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

  async function changeQueue(command: (connected: T3Conversation) => Promise<void>) {
    if (!session || updating.current) return;
    updating.current = true;
    setBusy(true);
    setError('');
    try {
      await command(session);
    } catch (failure) {
      Logger.warn('coding_agent.t3.queue_command_failed');
      setError(failure instanceof Error ? failure.message : 'Could not update the queue.');
    } finally {
      updating.current = false;
      setBusy(false);
    }
  }

  return (
    <Stack testID="T3HeldQueue" marginX="md" marginTop="sm" padding="md" gap="sm" surface="group" radius="md">
      <Row align="center" distribute="between" gap="sm">
        <Text variant="strong">Queue on hold</Text>
        <Button
          label="Resume queue"
          testID="T3ResumeQueue"
          emphasis="secondary"
          disabled={!session || busy}
          onPress={() => void changeQueue(connected => connected.resumeQueue(newId()))}
        />
      </Row>
      {turns.map(({ run, message }, index) => {
        const earlier = turns[index - 1];
        return (
          <Row key={run.id} align="center" gap="sm">
            <Stack fill gap="xs">
              <Text testID={`T3HeldQueueMessage-${run.id}`} numberOfLines={2}>
                {message?.text || 'Queued message'}
              </Text>
              {!!message?.attachments?.length && <T3ChatAttachments attachments={message.attachments} session={session} />}
            </Stack>
            {earlier && (
              <Button
                label="Move earlier"
                accessibilityLabel={`Move queued message ${index + 1} earlier`}
                testID={`T3HeldQueueMove-${run.id}`}
                emphasis="plain"
                disabled={!session || busy}
                onPress={() => void changeQueue(connected =>
                  connected.reorderQueuedRun(newId(), run.id, earlier.run.id))}
              />
            )}
          </Row>
        );
      })}
      {!!error && <View role="alert"><Text tone="danger">{error}</Text></View>}
    </Stack>
  );
}
