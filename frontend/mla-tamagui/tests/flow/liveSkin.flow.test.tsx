import { SkinRoot } from '@feature/shell';
import { Stack } from '@feature/shell/multiLayout';
import { Button, KeyboardToolbarScroll, KeyboardToolbarTarget, PlacedInput, PromptDialog, RootProvider, ScreenScroll, Text, ThemeProvider } from '@feature/shell/multiUi';
import { act, createFlowApp, routerHarness, screen } from '@lib/flow-test-harness';
import { ActiveSkinThemeProvider, SkinThemeBoundary, resetSkinSelection, switchAppSkin, useSkinTheme } from '@lib/skin';
import { useLocalSearchParams } from 'expo-router';
import { useState } from 'react';
import { afterEach, expect, it } from 'vitest';

function Draft() {
  const [text, setText] = useState('');
  const [renaming, setRenaming] = useState(false);
  const { appearanceName } = useSkinTheme();
  const { note } = useLocalSearchParams<{ note: string }>();
  return (
    <>
      <Text testID="DraftSkin">{appearanceName}</Text>
      <Text testID="DraftRoute">{note}</Text>
      <PlacedInput accessibilityLabel="Draft" testID="DraftInput" value={text} onChangeText={setText} />
      <Button testID="Rename" label="Rename" onPress={() => setRenaming(true)} />
      <PromptDialog open={renaming} onOpenChange={setRenaming} title="Rename draft" onSubmit={() => setRenaming(false)} testID="RenameDialog" />
    </>
  );
}

function DraftRoute() {
  return (
    <RootProvider>
      <SkinRoot>
        <ActiveSkinThemeProvider value={ThemeProvider}>
          <SkinThemeBoundary>
            <Stack fill surface="base">
              <ScreenScroll testID="DraftScroll">
                <KeyboardToolbarTarget testID="DraftKeyboardHost" keyboard={{ visible: false, height: 0 }} toolbar={() => null}>
                  <KeyboardToolbarScroll testID="DraftEditorScroll">
                    <Draft />
                  </KeyboardToolbarScroll>
                </KeyboardToolbarTarget>
              </ScreenScroll>
            </Stack>
          </SkinThemeBoundary>
        </ActiveSkinThemeProvider>
      </SkinRoot>
    </RootProvider>
  );
}

const app = createFlowApp({ routes: { './draft/[note].tsx': { default: DraftRoute } }, routesRoot: './' });

afterEach(() => act(() => resetSkinSelection()));

it('Given a focused draft on a scrolled route, when Buoy switches skins, then the route, draft, caret and scroll position survive', async () => {
  resetSkinSelection('tamagui');
  const session = await app.render('/draft/42');
  await session.type('DraftInput', 'Unsaved text');

  const input = screen.getByRole<HTMLInputElement>('textbox', { name: 'Draft' });
  const scroll = screen.getByTestId('DraftScroll');
  const navigation = routerHarness().calls();
  input.focus();
  input.setSelectionRange(2, 5);
  scroll.scrollTop = 40;

  await act(async () => { await switchAppSkin('rn'); });

  expect(screen.getByTestId('DraftSkin').textContent).toBe('React Native');
  expect(screen.getByTestId('DraftRoute').textContent).toBe('42');
  expect(routerHarness().calls()).toEqual(navigation);
  const draft = screen.getByRole<HTMLInputElement>('textbox', { name: 'Draft' });
  expect(draft.value).toBe('Unsaved text');
  expect(document.activeElement).toBe(draft);
  expect([draft.selectionStart, draft.selectionEnd]).toEqual([2, 5]);
  expect(screen.getByTestId('DraftScroll').scrollTop).toBe(40);
});

it('Given an open prompt with unsubmitted text, when the skin changes, then the prompt and its draft stay open', async () => {
  resetSkinSelection('tamagui');
  const session = await app.render('/draft/42');
  await session.tap('Rename');
  await session.type('RenameDialog-Input', 'Unsubmitted name');

  await act(async () => { await switchAppSkin('shadcn'); });

  expect(screen.getByTestId('RenameDialog-Title').textContent).toBe('Rename draft');
  expect(screen.getByTestId('RenameDialog-Input')).toHaveProperty('value', 'Unsubmitted name');
});
