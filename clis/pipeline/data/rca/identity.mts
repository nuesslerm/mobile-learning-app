export const groupName = (r) =>
  [
    r.sample?.experiment || 'Reader journeys',
    r.sample?.revision
      ? 'RCA ' + r.sample.revision.slice(0, 9)
      : r.sha
        ? 'Harness ' + r.sha.slice(0, 9)
        : 'Unknown revision',
  ].join(' · ');
