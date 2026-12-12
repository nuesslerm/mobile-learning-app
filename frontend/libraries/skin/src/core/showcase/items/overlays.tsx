import { useState } from 'react';

import { useSkin } from '../../SkinContext';
import { ShowcaseCompare } from '../showcaseEnv';

export function AlertDialogItem() {
  const skin = useSkin();
  const [open, setOpen] = useState(false);
  return (
    <ShowcaseCompare
      itemId="alert-dialog"
      testID="ShowcaseAlertDialog"
      preview={
        <>
          <skin.Button
            tone="danger"
            icon="trash-2"
            label="Open AlertDialog"
            testID="ShowcaseDestructive"
            onPress={() => setOpen(true)}
          />
          <skin.AlertDialog
            open={open}
            onOpenChange={setOpen}
            title="Delete everything?"
            description="This confirms the dialog renders through the skin wrapper."
            confirmLabel="Delete"
            destructive
            onConfirm={() => setOpen(false)}
            testID="ShowcaseAlert"
          />
        </>
      }
    />
  );
}

export function PromptDialogItem() {
  const skin = useSkin();
  const [open, setOpen] = useState(false);
  const [value, setValue] = useState('');
  return (
    <ShowcaseCompare
      itemId="prompt-dialog"
      testID="ShowcasePromptDialog"
      preview={
        <>
          <skin.Button
            emphasis="outline"
            label="Open PromptDialog"
            testID="ShowcasePromptOpen"
            onPress={() => setOpen(true)}
          />
          <skin.Text variant="muted" testID="ShowcasePromptValue">
            {value === '' ? 'Nothing entered yet.' : `Entered: ${value}`}
          </skin.Text>
          <skin.PromptDialog
            open={open}
            onOpenChange={setOpen}
            title="Rename"
            description="The prompt returns the typed value."
            placeholder="New name"
            confirmLabel="Save"
            onSubmit={(next) => {
              setValue(next);
              setOpen(false);
            }}
            testID="ShowcasePrompt"
          />
        </>
      }
    />
  );
}
