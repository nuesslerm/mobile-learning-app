import { act, fireEvent, renderScreen, waitFor } from '@lib/flow-test-harness';
import { Sheet } from '@lib/tamagui-design-system/organisms/sheet';
import { Keyboard, Platform, TextInput } from 'react-native';
import { useState } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';

/**
 * The design-system Sheet forks on Platform.OS twice (device-lab spec U5): on web it blurs the focused element when it
 * opens and gives the pan handler a vertical activation window; on a phone it does neither. react-native-web reports
 * 'web', so the native branch is run by naming the platform.
 */
const realOS = Platform.OS;

function setPlatform(os: 'web' | 'ios') {
  (Platform as { OS: string }).OS = os;
}

const Scene = ({ open }: { open: boolean }) => (
  <>
    <TextInput testID="Field" />
    <Sheet open={open} onOpenChange={() => {}} testID="TheSheet">
      <></>
    </Sheet>
  </>
);

async function openSheetBesideFocusedInput() {
  // oxlint-disable-next-line no-restricted-properties -- spy on the React Native Keyboard module, not a project module
  const dismiss = vi.spyOn(Keyboard, 'dismiss').mockImplementation(() => {});
  const view = renderScreen(<Scene open={false} />);
  const field = view.getByTestId('Field') as HTMLInputElement;
  field.focus();
  expect(document.activeElement).toBe(field);
  view.rerender(<Scene open />);
  const sheet = await waitFor(() => {
    const el = document.querySelector('[data-sheet="true"]');
    if (!el) throw new Error('the sheet has not mounted');
    return el;
  });
  return { field, sheet, dismiss };
}

describe('Sheet platform branches', () => {
  afterEach(() => {
    setPlatform(realOS as 'web');
    vi.restoreAllMocks();
    document.body.innerHTML = '';
  });

  it('Given the web branch, When the sheet opens over a focused field, Then the field is blurred and the pan handler has its vertical window', async () => {
    // Given the browser render and a focused field
    setPlatform('web');

    // When the sheet opens
    const { field, sheet, dismiss } = await openSheetBesideFocusedInput();

    // Then the keyboard was put away, focus left the field, and the web-only activation window is set
    await waitFor(() => expect(document.activeElement).not.toBe(field));
    expect(dismiss).toHaveBeenCalled();
    expect(sheet.getAttribute('data-active-offset-y')).toBe('[-15,15]');
  });

  it('Given the web branch, When a field inside the opening sheet autofocuses, Then it keeps focus', async () => {
    setPlatform('web');
    const view = renderScreen(
      <Sheet open onOpenChange={() => {}} testID="TheSheet">
        <TextInput autoFocus testID="SheetField" />
      </Sheet>
    );

    const field = await waitFor(() => view.getByTestId('SheetField'));
    expect(document.activeElement).toBe(field);
  });

  it('Given the native branch, When the sheet opens over a focused field, Then only Keyboard.dismiss runs and no web window is set', async () => {
    // Given a phone
    setPlatform('ios');

    // When the sheet opens
    const { field, sheet, dismiss } = await openSheetBesideFocusedInput();

    // Then the OS keyboard is dismissed through Keyboard.dismiss, with no DOM blur and no web-only prop
    await waitFor(() => expect(dismiss).toHaveBeenCalled());
    expect(document.activeElement).toBe(field);
    expect(sheet.getAttribute('data-active-offset-y')).toBeNull();
  });

  it('Given a sheet with no new props, When it opens, Then it has a backdrop and the container passes no touch rule', async () => {
    renderScreen(<Scene open />);

    const sheet = await waitFor(() => {
      const el = document.querySelector('[data-sheet="true"]');
      if (!el) throw new Error('the sheet has not mounted');
      return el;
    });

    expect(sheet.getAttribute('data-backdrop')).toBe('true');
    expect(sheet.getAttribute('data-container-pointer-events')).toBeNull();
    expect(document.querySelector('[data-testid="TheSheetHandle"]')).toBeNull();
  });

  it('Given backdrop none, When it opens, Then there is no backdrop and the container lets touches through', async () => {
    renderScreen(
      <Sheet open onOpenChange={() => {}} backdrop="none" testID="TheSheet">
        <></>
      </Sheet>
    );

    const sheet = await waitFor(() => {
      const el = document.querySelector('[data-sheet="true"]');
      if (!el) throw new Error('the sheet has not mounted');
      return el;
    });

    expect(sheet.getAttribute('data-backdrop')).toBe('false');
    expect(sheet.getAttribute('data-container-pointer-events')).toBe('box-none');
  });

  it('Given a handle label, When the handle is pressed, Then it is a labelled button that asks the sheet to close', async () => {
    const onOpenChange = vi.fn();
    const view = renderScreen(
      <Sheet open onOpenChange={onOpenChange} handleLabel="Close console" testID="ConsoleSheet">
        <></>
      </Sheet>
    );

    const handle = await waitFor(() => view.getByTestId('ConsoleSheetHandle'));
    expect(handle.getAttribute('aria-label')).toBe('Close console');
    expect(handle.getAttribute('role')).toBe('button');
    fireEvent.click(handle);

    expect(onOpenChange).toHaveBeenCalledWith(false);
  });

  it('Given a finger down on the handle, When the screen behind the sheet re-renders before it lifts, Then the same handle takes the press and the sheet is asked to close', async () => {
    // Given an open sheet whose caller passes a new callback on every render, as a screen does
    const closed = vi.fn();
    const Scene = ({ tick }: { tick: number }) => (
      <Sheet open onOpenChange={(open) => closed(open, tick)} handleLabel="Close console" testID="ConsoleSheet">
        <></>
      </Sheet>
    );
    const view = renderScreen(<Scene tick={1} />);
    const handle = await waitFor(() => view.getByTestId('ConsoleSheetHandle'));

    // When the screen re-renders while the finger is still down
    view.rerender(<Scene tick={2} />);

    // Then the handle was not replaced under the finger, and lifting it closes the sheet with the current callback
    expect(view.getByTestId('ConsoleSheetHandle')).toBe(handle);
    fireEvent.click(handle);
    expect(closed).toHaveBeenCalledWith(false, 2);
  });

  describe('the way down', () => {
    type SheetDouble = { hold: boolean; swipeDown: () => void; landed: () => void };
    const sheetDouble = () => (globalThis as unknown as { __flowSheet: SheetDouble }).__flowSheet;
    const sheetOnScreen = () => document.querySelector('[data-sheet="true"]');

    // What a screen keeps under a sheet: hidden while the screen believes the sheet is open.
    function Screen() {
      const [open, setOpen] = useState(true);
      return (
        <>
          {open ? null : <TextInput testID="BarUnderTheSheet" />}
          <Sheet open={open} onOpenChange={setOpen} handleLabel="Close" testID="TheSheet">
            <></>
          </Sheet>
        </>
      );
    }

    afterEach(() => {
      sheetDouble().hold = false;
    });

    it('Given an open sheet, When the person swipes it down, Then the screen has its bar back while the sheet is still on its way', async () => {
      sheetDouble().hold = true;
      const view = renderScreen(<Screen />);
      await waitFor(() => expect(sheetOnScreen()).not.toBeNull());

      act(() => sheetDouble().swipeDown());

      expect(view.getByTestId('BarUnderTheSheet')).toBeTruthy();
      expect(sheetOnScreen()).not.toBeNull();

      act(() => sheetDouble().landed());
      expect(sheetOnScreen()).toBeNull();
    });

    it('Given an open sheet, When its handle is tapped, Then the screen has its bar back and the sheet stays mounted until it lands', async () => {
      sheetDouble().hold = true;
      const view = renderScreen(<Screen />);
      await waitFor(() => expect(sheetOnScreen()).not.toBeNull());

      fireEvent.click(view.getByTestId('TheSheetHandle'));

      expect(view.getByTestId('BarUnderTheSheet')).toBeTruthy();
      expect(sheetOnScreen()).not.toBeNull();

      act(() => sheetDouble().landed());
      expect(sheetOnScreen()).toBeNull();
    });

    it('Given a sheet on its way down, When the screen opens it again, Then it is open and the late landing of the first way down is not a close', async () => {
      sheetDouble().hold = true;
      const reopened = { open: true };
      function Reopening() {
        const [open, setOpen] = useState(true);
        reopened.open = open;
        return (
          <>
            <TextInput testID="Reopen" onFocus={() => setOpen(true)} />
            <Sheet open={open} onOpenChange={setOpen} testID="TheSheet">
              <></>
            </Sheet>
          </>
        );
      }
      const view = renderScreen(<Reopening />);
      await waitFor(() => expect(sheetOnScreen()).not.toBeNull());

      act(() => sheetDouble().swipeDown());
      expect(reopened.open).toBe(false);
      act(() => view.getByTestId('Reopen').focus());

      expect(reopened.open).toBe(true);
      expect(sheetOnScreen()).not.toBeNull();
    });
  });
});
