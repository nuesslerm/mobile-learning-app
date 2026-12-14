export type ReplayStatus = 'inferred' | 'observed' | 'replay-verified' | 'deviating';
export type ActionMatch = { candidate: string; status: ReplayStatus };
export type Screen = {
  fingerprint: string;
  route: string | null;
  images: { artifact: string; member: string; sha256: string }[];
};
export type RecordedStep = {
  action: string;
  control: { selector: string; verb: string } | null;
  before: Screen;
  after: Screen;
  staticActions: ActionMatch[];
};
export type RecordedPath = {
  id: string;
  crawl: string;
  verdict: string;
  verified: boolean;
  steps: RecordedStep[];
  recordings: { file: string; bundle?: string | null }[];
};
export type ReplayLinks = {
  schema: 'fuzzer-replay-links/1';
  paths: RecordedPath[];
  actions: Record<string, { run: string; position: number; status: ReplayStatus }[]>;
  previews: string[];
};

export function readReplayLinks(value: unknown): ReplayLinks {
  const data = value as Partial<ReplayLinks> | null;
  if (data?.schema !== 'fuzzer-replay-links/1' || !Array.isArray(data.paths) || !data.actions) {
    throw new Error('The deployment does not contain a valid replay index.');
  }
  const previews = Array.isArray(data.previews) ? data.previews.filter(item => /^[a-f0-9]{64}$/.test(item)) : [];
  return { schema: data.schema, paths: data.paths, actions: data.actions, previews };
}

