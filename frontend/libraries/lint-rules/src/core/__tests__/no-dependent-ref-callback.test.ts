import { describe, it } from 'vitest';
import { RuleTester } from 'oxlint/plugins-dev';

import rule from '../rules/no-dependent-ref-callback.js';

RuleTester.describe = describe;
RuleTester.it = it;

const tester = new RuleTester();
const errors = [{ messageId: 'dependentRefCallback' }];

tester.run('no-dependent-ref-callback', rule as unknown as Parameters<typeof tester.run>[1], {
  valid: [
    {
      name: 'Given a callback with no dependencies, when it binds a ref, then the ref is allowed',
      code: "import { useCallback } from 'react'; const bind = useCallback(node => {}, []); <View ref={bind} />;",
      filename: 'stable.tsx',
    },
    {
      name: 'Given a dependent callback, when an event calls it, then the handler is allowed',
      code: "import { useCallback } from 'react'; const bind = useCallback(() => select(item), [item]); <View onPress={bind} />;",
      filename: 'handler.tsx',
    },
    {
      name: 'Given a shadowing parameter, when used as a ref, then the unrelated callback is ignored',
      code: "import { useCallback } from 'react'; const bind = useCallback(node => select(item), [item]); function Child({ bind }) { return <View ref={bind} />; }",
      filename: 'shadowed.tsx',
    },
    {
      name: 'Given a different callback library, when its callback binds a ref, then the ref is allowed',
      code: "import { useCallback } from 'other'; const bind = useCallback(node => select(item), [item]); <View ref={bind} />;",
      filename: 'other.tsx',
    },
  ],
  invalid: [
    {
      name: 'Given a named React callback with dependencies, when it binds a ref, then lint reports the site',
      code: "import { useCallback } from 'react'; const bind = useCallback(node => select(node, item), [item]); <View ref={bind} />;",
      filename: 'named.tsx',
      errors,
    },
    {
      name: 'Given an inline namespace React callback, when it binds a ref, then lint reports the site',
      code: "import * as R from 'react'; <View ref={R.useCallback(node => select(node, item), [item])} />;",
      filename: 'inline.tsx',
      errors,
    },
    {
      name: 'Given a callback alias, when used as a conditional ref, then lint reports the site',
      code: "import { useCallback as memo } from 'react'; const bind = memo(node => select(node, item), [item]); const ref = bind; <View ref={enabled ? ref : undefined} />;",
      filename: 'conditional.tsx',
      errors,
    },
  ],
});
