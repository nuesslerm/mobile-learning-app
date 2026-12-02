const { hexagonal } = require('../../feature-kit/depcruise.presets.cjs');

module.exports = hexagonal({ core: ['core'], ports: [], adapters: ['adapters'], testing: [], coreNpm: ['loglayer', '@loglayer/transport'] });
