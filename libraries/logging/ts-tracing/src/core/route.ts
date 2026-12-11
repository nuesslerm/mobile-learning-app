/** The path of a URL with anything that looks like an identifier or a credential replaced by `{id}`, and no host or query:
 *  a span name stays low in cardinality and never carries a secret. The Rust `route_of` of service-kit does the same. */
export function routeOf(url: string): string {
  const path = url.replace(/^[a-z][a-z0-9+.-]*:\/\/[^/?#]*/i, '').split(/[?#]/)[0] ?? '';
  const segments = path.split('/').filter((part) => part !== '').map((part) => {
    const allDigits = /^\d+$/.test(part);
    const opaque = part.length >= 16 && /^[A-Za-z0-9_-]+$/.test(part) && /\d/.test(part);
    return allDigits || opaque ? '{id}' : part;
  });
  return `/${segments.join('/')}`;
}
