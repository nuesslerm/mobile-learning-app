/**
 * The dashboard's shared 3-level drill-down surface, reused by every chart
 * and list on the screen (error trend, service uptime, log levels, recent
 * logs, recent traces, services grid) so the interaction model is identical
 * regardless of which data category the user is exploring:
 *
 *   Level 1 — tapping a chart bar/slice/point (or a list row) opens this
 *             dialog showing a filtered LIST of `DrillItem`s.
 *   Level 2 — tapping a row in that list replaces the list with a DETAIL
 *             view of that single item's formatted fields.
 *   Level 3 — tapping "View raw JSON" in the detail view reveals the item's
 *             complete, unformatted underlying data.
 *
 * One dialog with internal drill state, rather than stacking multiple
 * Sheet/Dialog primitives, keeps this reliable on web (gorhom's bottom sheet
 * has documented web-only gesture quirks — see Sheet.tsx's own comments) and
 * keeps every entry point consistent.
 */

import { type BadgeProps } from '@lib/skin';
import { Stack } from '@lib/skin/layout';
import { Badge, ContentDialog, ListItem, Text } from '@lib/skin/ui';

export type DrillItem = {
  id: string;
  title: string;
  subtitle?: string;
  badge?: { label: string; tone: NonNullable<BadgeProps['tone']> };
  /** Full field set shown in the level-2 detail view and level-3 raw view. */
  raw: Record<string, string | number | boolean>;
};

export type DrillState = {
  title: string;
  items: DrillItem[];
  selected?: DrillItem;
  showRaw?: boolean;
} | null;

type DrillDialogProps = {
  state: DrillState;
  onClose: () => void;
  onSelect: (item: DrillItem) => void;
  onShowRaw: () => void;
  onBack: () => void;
};

const ID = 'ServiceReportScreen-DrillDialog';

function DrillDialogList({ items, onSelect }: { items: DrillItem[]; onSelect: (item: DrillItem) => void }) {
  if (items.length === 0) {
    return (
      <Text variant="muted" testID={`${ID}-Empty`}>
        Nothing to show.
      </Text>
    );
  }
  return (
    <Stack gap="sm" testID={`${ID}-List`}>
      {items.map((item) => (
        <ListItem key={item.id} onPress={() => onSelect(item)} testID={`${ID}-Item-${item.id}`}>
          <Stack gap="sm" testID={`${ID}-Item-${item.id}-Row`}>
            <Stack gap={2} testID={`${ID}-Item-${item.id}-Info`}>
              <Text variant="strong" testID={`${ID}-Item-${item.id}-Title`}>
                {item.title}
              </Text>
              {item.subtitle ? (
                <Text variant="muted" testID={`${ID}-Item-${item.id}-Subtitle`}>
                  {item.subtitle}
                </Text>
              ) : null}
            </Stack>
            {item.badge ? <Badge label={item.badge.label} tone={item.badge.tone} testID={`${ID}-Item-${item.id}-Badge`} /> : null}
          </Stack>
        </ListItem>
      ))}
    </Stack>
  );
}

function DrillDialogDetail({ item }: { item: DrillItem }) {
  return (
    <Stack gap="md" testID={`${ID}-Detail`}>
      {item.badge ? <Badge label={item.badge.label} tone={item.badge.tone} testID={`${ID}-Detail-Badge`} /> : null}
      {Object.entries(item.raw).map(([key, value]) => (
        <Stack key={key} gap={2} testID={`${ID}-Detail-Field-${key}`}>
          <Text variant="muted" testID={`${ID}-Detail-Field-${key}-Label`}>
            {key}
          </Text>
          <Text testID={`${ID}-Detail-Field-${key}-Value`}>{String(value)}</Text>
        </Stack>
      ))}
    </Stack>
  );
}

function DrillDialog({ state, onClose, onSelect, onShowRaw, onBack }: DrillDialogProps) {
  const selected = state?.selected;
  const showsRaw = Boolean(selected && state?.showRaw);
  return (
    <ContentDialog
      open={state !== null}
      onOpenChange={(next) => {
        if (!next) onClose();
      }}
      title={selected ? selected.title : (state?.title ?? '')}
      subtitle={selected?.subtitle}
      actions={[
        ...(selected && !showsRaw ? [{ label: 'View raw JSON', emphasis: 'outline' as const, onPress: onShowRaw, testID: `${ID}-ShowRaw` }] : []),
        ...(selected ? [{ label: 'Back', emphasis: 'secondary' as const, onPress: onBack, testID: `${ID}-Back` }] : []),
      ]}
      testID={ID}
    >
      {!selected ? (
        <DrillDialogList items={state?.items ?? []} onSelect={onSelect} />
      ) : showsRaw ? (
        <Text variant="small" testID={`${ID}-Raw`}>
          {JSON.stringify(selected.raw, null, 2)}
        </Text>
      ) : (
        <DrillDialogDetail item={selected} />
      )}
    </ContentDialog>
  );
}

export { DrillDialog };
