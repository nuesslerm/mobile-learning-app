const ids = new WeakMap<object, number>();
let next = 0;

export function queryIdentity(owner: object): number {
  const known = ids.get(owner);
  if (known !== undefined) return known;
  const id = next++;
  ids.set(owner, id);
  return id;
}
