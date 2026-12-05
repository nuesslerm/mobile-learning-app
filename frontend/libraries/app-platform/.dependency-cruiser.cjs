const { hexagonal } = require('../../feature-kit/depcruise.presets.cjs');

module.exports = hexagonal({ core: [], ports: [], libraries: ['effects', 'tracing'] });
