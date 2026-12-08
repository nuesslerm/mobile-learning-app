// A stub's keys must exist on the real module, so a renamed or removed export fails typecheck here.
export type StubOf<M> = { [K in keyof M]?: unknown };
