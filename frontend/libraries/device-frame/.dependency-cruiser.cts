const { hexagonal } = require('../../feature-kit/depcruise.presets.cts');

module.exports = hexagonal({ core: ['core'], ports: [], adapters: ['adapters'], testing: [], libraries: ['mock-keyboard'] });
