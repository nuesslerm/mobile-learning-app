/**
 * Tells a text that comes back from React apart from one that comes from outside the editor.
 *
 * The editor reports every text it holds, and React renders each back as the screen's value. A render can arrive late: the editor
 * already holds "return 3" when the value "return " it reported a key earlier is rendered. Writing that value into the editor would
 * delete the "3". `pending` holds the texts the editor reported that React has not rendered back yet, oldest first.
 */
export type ValueEcho = {
  /** The value is new to the editor and has to be written into it. */
  write: boolean;
  /** The texts still expected back. */
  pending: string[];
  /** The last value React rendered back, to pass to the next call. */
  echoed: string | null;
};

/**
 * `echoed` is what the last call returned. A screen can render again while it still holds a text it has rendered back before and
 * the editor has reported a newer one since (a suggestion list opens between two keys): that text is behind the editor, not new to
 * it, and writing it would delete the key typed in between.
 */
export function valueEcho(value: string, editorText: string, pending: readonly string[], echoed: string | null = null): ValueEcho {
  if (value === editorText) return { write: false, pending: [], echoed: value };
  const at = pending.lastIndexOf(value);
  if (at >= 0) return { write: false, pending: pending.slice(at + 1), echoed: value };
  if (value === echoed && pending.length > 0) return { write: false, pending: [...pending], echoed };
  return { write: true, pending: [], echoed: null };
}
