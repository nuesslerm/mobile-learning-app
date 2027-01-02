const { hexagonal } = require('../../feature-kit/depcruise.presets.cts');

module.exports = hexagonal({ core: [], ports: [], libraries: ['effects', 'tracing'] });
