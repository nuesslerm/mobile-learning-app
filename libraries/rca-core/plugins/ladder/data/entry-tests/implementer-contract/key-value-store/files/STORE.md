# Key-value store

All methods are async.

1. `get(key)` returns the value last set, or `undefined` when there is none.
2. `set(key, value)` replaces an earlier value.
3. `delete(key)` returns `true` when the key was there and `false` when it was not; the key is gone afterwards.
4. `list(prefix)` returns the keys that start with `prefix`, sorted; `list('')` returns all of them.
5. A value is a copy: changing an object after `set`, or one that `get` returned, does not change what is stored.
