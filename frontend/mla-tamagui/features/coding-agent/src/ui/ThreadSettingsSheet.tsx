import type { ThreadId } from '@app/remote-chat-agent-contracts/orchestration';
import { Logger } from '@lib/logging';
import { Stack } from '@lib/skin/layout';
import { Button, CompactHeader, ListItem, SegmentedControl, Sheet, SheetScroll, Text, TextField } from '@lib/skin/ui';
import { useCallback, useRef, useState, type ComponentRef } from 'react';
import { View } from 'react-native';

import { useCodingAgentPorts } from '../state/ports';
import {
  INTERACTION_MODE_OPTIONS,
  RUNTIME_MODE_OPTIONS,
  type InteractionMode,
  type ModelSelection,
  type RuntimeMode,
} from '../domain';
import { useThreadCommands } from '../state/useThreadCommands';
import { useComposerStore } from '../state/composerStore';
import { useGatewayStore } from '../state/gatewayStore';
import { useServerModelOptions } from '../state/serverConfigStore';

export function ThreadSettingsSheet({ threadId }: { threadId: ThreadId }): React.ReactElement {
  const [open, setOpen] = useState(true);
  const clear = () => setOpen(false);
  const gateway = useGatewayStore((state) => state.gateway);

  const currentSelection = useComposerStore((state) =>
    state.modelSelection[threadId]
  );
  const runtimeMode = useComposerStore((state) =>
    state.runtimeMode[threadId]
  );
  const interactionMode = useComposerStore((state) =>
    state.interactionMode[threadId]
  );

  const { setModelSelection, setRuntimeMode, setInteractionMode } =
    useThreadCommands(threadId);

  const groups = useServerModelOptions(gateway, currentSelection ?? null, open);

  const handleSelectModel = (selection: ModelSelection) => {
    void setModelSelection(selection);
  };

  return (
    <Sheet
      open={open}
      onOpenChange={(next) => {
        if (!next) clear();
      }}
      testID="ThreadSettingsSheet"
    >
      <CompactHeader title="Thread settings" onClose={clear} closeIcon="x" closeLabel="Close" />
      <SheetScroll tapsReachControls>
        <Stack gap="md" paddingX="lg" paddingBottom="lg">
          <Stack gap="xs">
            <Text variant="strong" testID="ThreadSettingsModelSection">
              Model
            </Text>
            {groups.map((group) => (
              <Stack key={group.cli} gap="xs">
                <Text variant="muted" testID={`ModelGroup-${group.cli}`}>
                  {group.cliLabel}
                  {group.isAvailable ? '' : ' (unavailable)'}
                </Text>
                {group.options.map((option) => (
                  <ListItem key={option.key} testID={`ModelOption-${option.cli}-${option.modelID}`} accessibilityLabel={option.label} onPress={() => handleSelectModel(option.selection)}>
                    <Text>{option.label}</Text>
                    <Text variant="muted">{modelNote(option)}</Text>
                  </ListItem>
                ))}
              </Stack>
            ))}
          </Stack>

          <Stack gap="xs">
            <Text variant="strong" testID="ThreadSettingsRuntimeSection">
              Runtime mode
            </Text>
            <SegmentedControl
              testID="RuntimeModeOption"
              options={RUNTIME_MODE_OPTIONS.map((option) => ({ value: option.mode, label: option.label }))}
              value={runtimeMode ?? RUNTIME_MODE_OPTIONS[0].mode}
              onChange={(value) => {
                void setRuntimeMode(value as RuntimeMode);
              }}
            />
          </Stack>

          <Stack gap="xs">
            <Text variant="strong" testID="ThreadSettingsInteractionSection">
              Interaction mode
            </Text>
            <SegmentedControl
              testID="InteractionModeOption"
              options={INTERACTION_MODE_OPTIONS.map((option) => ({ value: option.mode, label: option.label }))}
              value={interactionMode ?? INTERACTION_MODE_OPTIONS[0].mode}
              onChange={(value) => {
                void setInteractionMode(value as InteractionMode);
              }}
            />
          </Stack>

          {open ? <ThreadSettingsToken /> : null}
        </Stack>
      </SheetScroll>
    </Sheet>
  );
}

function ThreadSettingsToken() {
  const { tokenStore } = useCodingAgentPorts();
  const [token, setToken] = useState('');
  const [saving, setSaving] = useState(false);
  const currentRead = useRef<symbol | null>(null);
  const bind = useCallback((view: ComponentRef<typeof View> | null) => {
    currentRead.current = null;
    if (!view) return;
    const read = Symbol();
    currentRead.current = read;
    void tokenStore.read().then((value) => {
      if (currentRead.current === read) setToken(value ?? '');
    }).catch((cause) => {
      Logger.withError(cause).warn('coding-agent.settings.token_read_failed');
    });
  }, [tokenStore]);

  const handleSaveToken = async () => {
    setSaving(true);
    try {
      if (token.length === 0) {
        await tokenStore.clear();
      } else {
        await tokenStore.write(token);
      }
      Logger.info('coding-agent.settings.token_saved', {
        cleared: token.length === 0,
      });
    } catch (cause) {
      Logger.withError(cause).warn('coding-agent.settings.token_save_failed');
    } finally {
      setSaving(false);
    }
  };

  return (
    <View ref={bind}>
      <Stack gap="xs">
        <Text variant="strong" testID="ThreadSettingsTokenSection">API token</Text>
        <TextField testID="ThreadSettingsToken" placeholder="Masked token" secure value={token} onChangeText={(next) => {
          currentRead.current = null;
          setToken(next);
        }} />
        <Button label="Save token" disabled={saving} onPress={() => void handleSaveToken()} testID="ThreadSettingsTokenSave" />
      </Stack>
    </View>
  );
}

function modelNote(option: { isCurrent: boolean; isLegacy: boolean; subtitle?: string }): string | undefined {
  if (option.isCurrent) return 'Current';
  return option.isLegacy ? 'Legacy' : option.subtitle;
}
