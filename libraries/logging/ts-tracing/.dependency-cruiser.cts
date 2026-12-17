const { hexagonal } = require('../../../frontend/feature-kit/depcruise.presets.cts');

module.exports = hexagonal({ core: ['core'], ports: ['ports'], adapters: ['adapters'], testing: [], coreNpm: [] });
