import applicationExportsOnlyUseCases from '@/core/rules/application-exports-only-use-cases.js';
import noDependentRefCallback from '@/core/rules/no-dependent-ref-callback.js';
import noDirectScreenHeader from '@/core/rules/no-direct-screen-header.js';
import noHermesUnsupportedApi from '@/core/rules/no-hermes-unsupported-api.js';
import noReactEffectHooks from '@/core/rules/no-react-effect-hooks.js';
import noUnhandledCatch from '@/core/rules/no-unhandled-catch.js';
import noUntracedIo from '@/core/rules/no-untraced-io.js';
import { noDesignSystemOutsideASkin, noReactNativeControls, onlyRootNamesASkin } from '@/core/rules/skin-imports.js';
import useCaseRunsThroughItsBinding from '@/core/rules/use-case-runs-through-its-binding.js';
import type { Node } from 'estree';

export interface RuleMeta {
  type: 'problem' | 'suggestion' | 'layout';
  docs: {
    description: string;
  };
  schema: [];
  messages: Record<string, string>;
}

export interface RuleContext {
  report(
    diagnostic: {
      node: { range: [number, number] };
      messageId: string;
      data?: Record<string, string | number | boolean | null | undefined>;
    },
  ): void;
}

export interface Rule {
  meta: RuleMeta;
  create(context: RuleContext): { [key: string]: (node: Node) => void };
}

const rules: Record<string, Rule> = {
  'application-exports-only-use-cases': applicationExportsOnlyUseCases,
  'no-direct-screen-header': noDirectScreenHeader,
  'no-dependent-ref-callback': noDependentRefCallback,
  'no-hermes-unsupported-api': noHermesUnsupportedApi,
  'no-react-effect-hooks': noReactEffectHooks,
  'no-unhandled-catch': noUnhandledCatch,
  'no-untraced-io': noUntracedIo,
  'no-design-system-outside-a-skin': noDesignSystemOutsideASkin,
  'no-react-native-controls': noReactNativeControls,
  'only-root-names-a-skin': onlyRootNamesASkin,
  'use-case-runs-through-its-binding': useCaseRunsThroughItsBinding,
};

export default rules;
