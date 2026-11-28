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
};

export function valueEcho(value: string, editorText: string, pending: readonly string[]): ValueEcho {
  if (value === editorText) return { write: false, pending: [] };
  const echoed = pending.lastIndexOf(value);
  if (echoed >= 0) return { write: false, pending: pending.slice(echoed + 1) };
  return { write: true, pending: [] };
}
