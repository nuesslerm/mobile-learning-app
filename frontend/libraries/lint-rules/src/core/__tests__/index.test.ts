import { describe, it, expect } from 'vitest';
import rules from '../rules/index.js';

describe('eslint-plugin ("./src/index.ts")', () => {
  const ruleKeys = [
    'application-exports-only-use-cases',
    'use-case-runs-through-its-binding',
    'no-direct-screen-header',
    'no-dependent-ref-callback',
    'no-hermes-unsupported-api',
    'no-react-effect-hooks',
    'no-unhandled-catch',
    'no-untraced-io',
    'no-design-system-outside-a-skin',
    'no-react-native-controls',
    'only-root-names-a-skin',
  ];
  const eslintPluginRuleKeys = Object.keys(rules);

  it('exports all available rules', () => {
    expect([...eslintPluginRuleKeys].sort()).toEqual([...ruleKeys].sort());
  });
});
