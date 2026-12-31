import { normalizeText, type EditorClient, type Range, type Revision, type Step } from '@lib/code-editor-api';
import type { EditAlternative, EditCommand } from '../voice/commands';
import { applyCommands, clampCommand, snapCommand } from '../voice/executor';
import { resolveLineCommands, type OffsetCommand } from '../voice/lineCommands';
import { planWrite } from './documentWrite';

/** The editor as a plan was made for it: what the planner was shown, and the revision and instance an apply is made at. */
export type EditBasis = { readonly text: string; readonly revision: Revision; readonly instance: string };

export type PlannedEdit = {
  readonly basis: EditBasis;
  readonly steps: readonly Step[];
  /** The text the steps make; null when only the engine can say (a rename or an extraction is planned over the syntax tree), then it is read after the edit lands. */
  readonly modifiedText: string | null;
  readonly label: string;
};

export const EDITOR_NOT_READY = 'The editor is not ready. Try again.';
export const STALE_EDIT = 'The code changed while the edit was being planned. Say it again.';

export type EditRefusal = 'stale' | 'invalid-plan' | 'not-ready' | 'failed';

export type EditOutcome =
  | { readonly ok: true; readonly modifiedText: string; readonly landed: Range | null; readonly revision: Revision }
  | { readonly ok: false; readonly reason: EditRefusal; readonly code: string; readonly message?: string };

export type PlanResult = { readonly ok: true; readonly edit: PlannedEdit } | Extract<EditOutcome, { ok: false }>;

/** What a hook needs of the editor to plan and apply an edit: the handle of the editor view satisfies it. */
export type EditTarget = {
  basis(): Promise<EditBasis | null>;
  applyEdit(edit: PlannedEdit): Promise<EditOutcome>;
};

/** The instance comes first: a page that restarts between the two reads then fails the apply as an instance mismatch. */
export async function readBasis(client: EditorClient): Promise<EditBasis | null> {
  const hello = await client.hello();
  if (!hello.ok || !hello.value.ready) return null;
  const read = await client.getText();
  if (!read.ok) return null;
  return { text: read.value.text, revision: read.revision, instance: hello.value.instance };
}

const isSemantic = (command: EditCommand) => command.type === 'renameSymbol' || command.type === 'extractBlock';

/** One offset command as steps in the frame of the basis text, which every command of an alternative is written in, so the engine applies them together. */
function stepsOf(command: OffsetCommand): Step[] {
  switch (command.type) {
    case 'replaceRange':
      return [{ op: 'replace', range: { from: command.start, to: command.end }, text: command.newText }];
    case 'insertAt':
      return [{ op: 'replace', range: { from: command.position, to: command.position }, text: command.text }];
    case 'deleteRange':
      return [{ op: 'replace', range: { from: command.start, to: command.end }, text: '' }];
    case 'moveRange':
      return [{ op: 'move', range: { from: command.start, to: command.end }, to: command.insertAt }];
    case 'wrapWith':
      return [
        { op: 'replace', range: { from: command.start, to: command.start }, text: command.before },
        { op: 'replace', range: { from: command.end, to: command.end }, text: command.after },
      ];
    case 'renameSymbol':
      return [{ op: 'renameSymbol', at: command.position, to: command.newName }];
    case 'extractBlock':
      return [{ op: 'extractNode', node: { from: command.start, to: command.end }, name: command.newName }];
  }
}

function planSemantic(basis: EditBasis, commands: readonly EditCommand[], label: string): PlanResult {
  let offsets: OffsetCommand[];
  try {
    offsets = resolveLineCommands(basis.text, [...commands]).map((command) => snapCommand(basis.text, clampCommand(basis.text, command)));
  } catch (error) {
    return { ok: false, reason: 'invalid-plan', code: 'invalid-plan', message: error instanceof Error ? error.message : String(error) };
  }
  return { ok: true, edit: { basis, steps: offsets.flatMap(stepsOf), modifiedText: null, label } };
}

/**
 * The edit an alternative makes to the basis text. The commands' offsets are in the basis text, which is what the planner was shown.
 * A rename or an extraction is planned by the engine over the syntax tree (a name in a string or a comment is not renamed, and the
 * extracted function is written in the document's language), so an alternative holding one becomes one step per command, applied
 * together; any other alternative is the one hunk the commands make, so a keystroke elsewhere, the undo history and the marks survive.
 * A command set that cannot be applied (two edits over the same span) is a refusal, not a throw.
 */
export function planVoiceEdit(basis: EditBasis, alternative: Pick<EditAlternative, 'commands'>, label = 'voice-edit'): PlanResult {
  if (alternative.commands.some(isSemantic)) return planSemantic(basis, alternative.commands, label);
  let applied: ReturnType<typeof applyCommands>;
  try {
    applied = applyCommands(basis.text, [...alternative.commands]);
  } catch (error) {
    return { ok: false, reason: 'invalid-plan', code: 'invalid-plan', message: error instanceof Error ? error.message : String(error) };
  }
  const selection = alternative.commands.length > 0 ? applied.selection : undefined;
  return { ok: true, edit: { basis, steps: planWrite(basis.text, applied.text, selection), modifiedText: normalizeText(applied.text), label } };
}

const STALE_CODES: ReadonlySet<string> = new Set(['stale', 'instance-mismatch']);

/** One call at the basis revision and instance: a keystroke or a restart since the basis was read refuses it, with nothing applied and no undo step. */
export async function applyPlannedEdit(client: EditorClient, edit: PlannedEdit): Promise<EditOutcome> {
  const reply = await client.transact(edit.steps, { at: edit.basis.revision, instance: edit.basis.instance, stale: 'reject', label: edit.label });
  if (!reply.ok) {
    const code = reply.error.code;
    return { ok: false, reason: STALE_CODES.has(code) ? 'stale' : code === 'not-ready' ? 'not-ready' : 'failed', code, message: reply.error.message };
  }
  const first = edit.steps[0];
  let modifiedText = edit.modifiedText;
  if (modifiedText === null) {
    const read = await client.getText();
    modifiedText = read.ok ? read.value.text : '';
  }
  return { ok: true, modifiedText, landed: first?.op === 'replace' ? (reply.value.landed[0] ?? null) : null, revision: reply.revision };
}
