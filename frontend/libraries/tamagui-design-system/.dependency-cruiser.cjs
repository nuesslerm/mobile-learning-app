const { component } = require('../../feature-kit/depcruise.presets.cjs');

module.exports = component({
  src: 'src',
  where: { theme: 'core/theme', primitives: 'core/primitives', icons: 'core/icons', lib: 'core/lib', ui: 'ui/ui', composites: 'ui/composites' },
});
