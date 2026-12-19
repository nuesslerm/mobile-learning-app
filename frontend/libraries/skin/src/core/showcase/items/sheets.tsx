import { useState } from 'react';
import { Platform } from 'react-native';

import { useSkin } from '../../SkinContext';
import { useShowcaseEnv } from '../showcaseEnv';

type Example = {
  id: 'Default' | 'Compact' | 'NoBackdrop' | 'Scroll' | 'Form';
  label: string;
  title: string;
  heights: number[];
  description?: string;
};

const EXAMPLES: Example[] = [
  {
    id: 'Default',
    label: 'Two snap points',
    title: 'Two snap points',
    heights: [85, 50],
    description: 'Drag the handle to switch between the two heights.',
  },
  {
    id: 'Compact',
    label: 'Compact sheet',
    title: 'Compact sheet',
    heights: [40],
    description: 'A single height for a short message or a quick action.',
  },
  {
    id: 'NoBackdrop',
    label: 'Keep the page interactive',
    title: 'Interactive background',
    heights: [35],
    description: 'Try the item picker on the page behind this sheet.',
  },
  {
    id: 'Scroll',
    label: 'Scrolling body',
    title: 'Scrolling body',
    heights: [85],
  },
  {
    id: 'Form',
    label: 'With a text field',
    title: 'With a text field',
    heights: [95],
  },
];

const ROWS = Array.from({ length: 24 }, (_, index) => `Row ${index + 1}`);

function NameForm({ testID }: { testID: string }) {
  const skin = useSkin();
  const [name, setName] = useState('');
  return (
    <skin.TextField
      label="Name"
      placeholder="Ada Lovelace"
      value={name}
      onChangeText={setName}
      testID={testID}
    />
  );
}

export function ShowcaseSheetRows({ testID }: { testID: string }) {
  const skin = useSkin();
  return (
    <skin.InsetGroup surface="transparent" testID={`${testID}Rows`}>
      {ROWS.map((row) => (
        <skin.ListItem key={row} variant="grouped" testID={`${testID}Row-${row}`}>
          <skin.Text>{row}</skin.Text>
        </skin.ListItem>
      ))}
    </skin.InsetGroup>
  );
}

export function ShowcaseSheetBody({
  exampleId,
  description,
  testID,
}: {
  exampleId: Example['id'];
  description?: string;
  testID: string;
}) {
  const skin = useSkin();
  return (
    <skin.Stack paddingX="sm" paddingY="md">
      {exampleId === 'Form' ? (
        <NameForm testID={`${testID}Field`} />
      ) : (
        <skin.Text>{description}</skin.Text>
      )}
    </skin.Stack>
  );
}

function SkinSheetExample({ example, close }: { example: Example; close: () => void }) {
  const skin = useSkin();
  const compact = example.id === 'Compact';
  const keyboardOverlay = Platform.OS === 'ios' && example.id === 'Form';
  const testID = `ShowcaseSheet${example.id}`;

  return (
    <skin.Sheet
      open
      onOpenChange={(next) => !next && close()}
      snapPoints={example.heights}
      keyboardOverlay={keyboardOverlay}
      appearance={{ backdrop: example.id === 'NoBackdrop' ? 'none' : 'dim' }}
      handleLabel={compact ? 'Close the compact sheet' : undefined}
      testID={testID}
    >
      <skin.SheetHeader onClose={close} testID={`${testID}Header`}>
        <skin.Text variant="heading">{example.title}</skin.Text>
      </skin.SheetHeader>
      {example.id === 'Scroll' ? (
        <skin.SheetScroll testID={`${testID}Body`}>
          <ShowcaseSheetRows testID={testID} />
        </skin.SheetScroll>
      ) : keyboardOverlay ? (
        <skin.SheetScroll automaticallyAdjustKeyboardInsets>
          <ShowcaseSheetBody exampleId={example.id} description={example.description} testID={testID} />
        </skin.SheetScroll>
      ) : (
        <ShowcaseSheetBody exampleId={example.id} description={example.description} testID={testID} />
      )}
    </skin.Sheet>
  );
}

export function SheetExamples() {
  const skin = useSkin();
  const { skinLabel } = useShowcaseEnv();
  const [open, setOpen] = useState<Example | null>(null);

  return (
    <skin.Stack gap="md" padding="lg" grow testID="ShowcaseSheet">
      <skin.Text variant="muted" testID="ShowcaseSheet-SkinLabel">
        {skinLabel}
      </skin.Text>
      <skin.Stack gap="sm" testID="ShowcaseSheet-Skin">
        {EXAMPLES.map((example) => (
          <skin.Button
            key={example.id}
            emphasis="outline"
            label={example.label}
            testID={`ShowcaseSheetOpen${example.id}`}
            onPress={() => setOpen(example)}
          />
        ))}
      </skin.Stack>
      {open ? <SkinSheetExample key={open.id} example={open} close={() => setOpen(null)} /> : null}
    </skin.Stack>
  );
}
