import { Row, Stack, Text } from '@lib/skin/layout';
import { Card, CardContent } from '@lib/skin/ui';

import type { CompilerRow } from '../../domain/ci/ciView';
import { CardTitle } from '../shared/StatusCard';

const signed = (n: number) => (n > 0 ? `+${n}` : `${n}`);

/** What the Tamagui compiler left in the newest run's iOS bundle: flattened (hoisted) styles and theme-bound views are the gain, stacks left to the runtime the work still to do. */
export function CompilerCard({ rows }: { rows: CompilerRow[] }) {
  return (
    <Card testID="CiCompilerCard">
      <CardTitle>Tamagui compiler</CardTitle>
      <CardContent gap="sm">
        {rows.length === 0 ? (
          <Text variant="muted" testID="CiCompilerCard-Empty">No run has reported what the compiler left in its bundle yet.</Text>
        ) : (
          rows.map((row) => (
            <Stack key={row.skin} gap="xs" testID={`CiCompiler-${row.skin}`}>
              <Row gap="sm" align="center">
                <Text variant="small" grow numberOfLines={1}>{`${row.skin} · run ${row.runId}`}</Text>
                <Text variant="strong" testID={`CiCompiler-${row.skin}-Hoisted`}>{`${row.hoistedStyles} hoisted`}</Text>
                {row.hoistedChange === null || row.hoistedChange === 0 ? null : (
                  <Text variant="muted" testID={`CiCompiler-${row.skin}-Change`}>{signed(row.hoistedChange)}</Text>
                )}
              </Row>
              <Text variant="muted" testID={`CiCompiler-${row.skin}-Rest`}>{`${row.themeBoundViews} theme-bound views, ${row.runtimeStacks} stacks left to the runtime`}</Text>
              {row.leftovers.map((left, index) => (
                <Row key={left.file} gap="sm" align="center">
                  <Text variant="small" grow numberOfLines={1} testID={`CiCompiler-${row.skin}-File-${index}`}>{left.file}</Text>
                  <Text variant="muted" testID={`CiCompiler-${row.skin}-File-${index}-Stacks`}>{`${left.stacks}`}</Text>
                </Row>
              ))}
            </Stack>
          ))
        )}
      </CardContent>
    </Card>
  );
}
