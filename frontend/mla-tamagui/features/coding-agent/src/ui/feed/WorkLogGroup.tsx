import { type IconName } from '@lib/skin';
import { Text } from '@lib/skin/layout';
import { CodeBlock, DiffView, Icon, Spinner } from '@lib/skin/ui';
import { useState } from 'react';
import { Pressable, View } from 'react-native';

import { parseUnifiedDiff, type WorkLogEntry, type WorkLogKind, type WorkLogStatus } from '../../domain';

const KIND_ICON: Record<WorkLogKind, IconName> = {
  command: 'square-terminal',
  file_change: 'file-pen',
  file_read: 'eye',
  web_search: 'globe',
  mcp: 'plug',
  tool: 'wrench',
  diff: 'code',
};

const GROUP = { gap: 4 } as const;
const HEAD = { flexDirection: 'row', alignItems: 'center', gap: 8, padding: 4 } as const;
const DETAIL = { paddingLeft: 20, gap: 6 } as const;

export type WorkLogGroupProps = {
  groupId: string;
  entries: readonly WorkLogEntry[];
};

export function WorkLogGroup({ groupId, entries }: WorkLogGroupProps): React.ReactElement | null {
  if (entries.length === 0) {
    return null;
  }
  return (
    <View testID={`ToolGroup-${groupId}`} style={GROUP}>
      {entries.map((entry) => (
        <WorkLogRow key={entry.id} entry={entry} />
      ))}
    </View>
  );
}

function WorkLogRow({ entry }: { entry: WorkLogEntry }): React.ReactElement {
  const [expanded, setExpanded] = useState(false);
  const canExpand = entry.output !== undefined || entry.diff !== undefined;

  return (
    <View testID={`ToolRow-${entry.id}`} style={GROUP}>
      <View testID={`WorkLogRow-${entry.id}`} style={GROUP}>
        <Pressable
          accessibilityRole={canExpand ? 'button' : undefined}
          accessibilityState={canExpand ? { expanded } : undefined}
          disabled={!canExpand}
          onPress={() => setExpanded((current) => !current)}
          style={HEAD}
        >
          <Icon name={KIND_ICON[entry.kind]} size={15} tone="muted" />
          <Text variant="small" numberOfLines={1} grow>
            {entry.title}
          </Text>
          <StatusGlyph status={entry.status} />
          {canExpand ? <Icon name={expanded ? 'chevron-up' : 'chevron-down'} size={14} tone="muted" /> : null}
        </Pressable>
        {expanded ? (
          <View style={DETAIL}>
            {entry.output !== undefined ? <CodeBlock code={entry.output} title={entry.title} testID={`ToolRowDetail-${entry.id}`} /> : null}
            {entry.diff !== undefined ? <DiffView files={parseUnifiedDiff(entry.diff)} testID={`ToolRowDiff-${entry.id}`} /> : null}
          </View>
        ) : null}
      </View>
    </View>
  );
}

function StatusGlyph({ status }: { status: WorkLogStatus }): React.ReactElement {
  if (status === 'running') {
    return <Spinner />;
  }
  return <Icon name={status === 'done' ? 'circle-check' : 'circle-x'} size={14} tone={status === 'done' ? 'success' : 'danger'} />;
}
