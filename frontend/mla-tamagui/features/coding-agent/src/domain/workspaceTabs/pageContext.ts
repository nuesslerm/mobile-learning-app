import { z } from 'zod';

export const PageElement = z.object({
  route: z.string(),
  tag: z.string(),
  role: z.string().nullable().optional(),
  label: z.string().nullable().optional(),
  testId: z.string().nullable().optional(),
  text: z.string().optional(),
});
export type PageElement = z.infer<typeof PageElement>;

/** The short name a chip shows: what the element says or is called, then where it is. */
export function summarizePageElement(element: PageElement): string {
  const name = element.label || element.text || element.testId || element.tag;
  return `${element.tag} “${name}” on ${element.route}`;
}

/** The message with the tapped element named first, so the agent knows which part of the page is meant. */
export function withPageContext(text: string, element: PageElement | null): string {
  if (!element) return text;
  const ids = [element.testId && `testID ${element.testId}`, element.role && `role ${element.role}`].filter(Boolean).join(', ');
  return `[Page context: ${summarizePageElement(element)}${ids ? ` (${ids})` : ''}]\n${text}`;
}
