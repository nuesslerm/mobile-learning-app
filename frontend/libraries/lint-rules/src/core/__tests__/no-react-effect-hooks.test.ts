import { describe, it } from 'vitest';
import { RuleTester } from 'oxlint/plugins-dev';

import rule from '../rules/no-react-effect-hooks.js';

RuleTester.describe = describe;
RuleTester.it = it;

const ruleTester = new RuleTester();

ruleTester.run('no-react-effect-hooks', rule as unknown as Parameters<typeof ruleTester.run>[1], {
  valid: [
    { code: "import { useState, useSyncExternalStore } from 'react';", filename: 'a.tsx' },
    { code: "import { useEffect } from 'some-other-lib';", filename: 'b.tsx' },
    { code: "import * as React from 'react'; const x = React.useMemo(() => 1, []);", filename: 'c.tsx' },
  ],
  invalid: [
    { code: "import { useEffect } from 'react';", filename: 'd.tsx', errors: [{ messageId: 'noReactEffectHooks' }] },
    { code: "import { useLayoutEffect as use } from 'react';", filename: 'e.tsx', errors: [{ messageId: 'noReactEffectHooks' }] },
    { code: "import React from 'react'; React.useEffect(() => {}, []);", filename: 'f.tsx', errors: [{ messageId: 'noReactEffectHooks' }] },
  ],
});
