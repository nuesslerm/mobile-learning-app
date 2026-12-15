const { component } = require('../../feature-kit/depcruise.presets.cjs');

module.exports = component({
  src: 'src',
  where: { theme: 'core/theme', primitives: 'core/primitives', icons: 'core/icons', lib: 'core/lib', atoms: 'atoms', molecules: 'molecules', organisms: 'organisms' },
});
