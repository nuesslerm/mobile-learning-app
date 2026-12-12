const { hexagonal } = require('../../../frontend/feature-kit/depcruise.presets.cjs');

module.exports = hexagonal({ core: ['core'], ports: ['ports'], adapters: ['adapters'], testing: [], coreNpm: [] });
