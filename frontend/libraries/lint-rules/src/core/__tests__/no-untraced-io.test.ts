import { describe, it } from 'vitest';
import { RuleTester } from 'oxlint/plugins-dev';

import rule from '../rules/no-untraced-io.js';

RuleTester.describe = describe;
RuleTester.it = it;

new RuleTester().run('no-untraced-io', rule as unknown as Parameters<RuleTester['run']>[1], {
  valid: [
    { code: 'const response = await tracedFetch(url, init);', filename: 'valid-traced-fetch.ts' },
    { code: 'const response = await tracedFetchInternal(url);', filename: 'valid-traced-fetch-internal.ts' },
    { code: 'persist(fn, { storage: createJSONStorage(() => tracedPort(AsyncStorage, "plan")) });', filename: 'valid-traced-storage.ts' },
    { code: 'persist(fn, { storage: createJSONStorage(() => createWritingStorage(storage)) });', filename: 'valid-adapter-storage.ts' },
    { code: 'client.fetch(url); store.fetch();', filename: 'valid-method-named-fetch.ts' },
  ],
  invalid: [
    { code: 'const response = await fetch(url);', filename: 'invalid-fetch.ts', errors: [{ messageId: 'untracedFetch' }] },
    { code: 'const request = new XMLHttpRequest();', filename: 'invalid-xhr.ts', errors: [{ messageId: 'untracedRequest' }] },
    { code: "import axios from 'axios';", filename: 'invalid-axios.ts', errors: [{ messageId: 'untracedRequest' }] },
    { code: 'persist(fn, { storage: createJSONStorage(() => AsyncStorage) });', filename: 'invalid-raw-async-storage.ts', errors: [{ messageId: 'untracedStorage' }] },
    { code: 'persist(fn, { storage: createJSONStorage(() => localStorage) });', filename: 'invalid-raw-local-storage.ts', errors: [{ messageId: 'untracedStorage' }] },
  ],
});
