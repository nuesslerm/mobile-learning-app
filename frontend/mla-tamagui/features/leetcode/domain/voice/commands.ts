/** The edit commands a planner answers with, in the shape the server validates (`voice_dsl` in the agent service); the phone parses a reply with the schema generated from that type. */
export type EditCommand =
  | { type: 'insertAfterLine'; line: number; text: string }
  | { type: 'replaceLines'; startLine: number; endLine: number; newText: string }
  | { type: 'deleteLines'; startLine: number; endLine: number }
  | { type: 'replaceRange'; start: number; end: number; newText: string }
  | { type: 'insertAt'; position: number; text: string }
  | { type: 'deleteRange'; start: number; end: number }
  | { type: 'renameSymbol'; position: number; newName: string }
  | { type: 'moveRange'; start: number; end: number; insertAt: number }
  | { type: 'wrapWith'; start: number; end: number; before: string; after: string }
  | { type: 'extractBlock'; start: number; end: number; newName: string };

export type EditAlternative = {
  id: string;
  label: string;
  summary: string;
  confidence: number;
  valid?: boolean | null;
  invalidReason?: string | null;
  commands: EditCommand[];
};

export type VoiceEditResponse = { transcript: string; alternatives: EditAlternative[] };
