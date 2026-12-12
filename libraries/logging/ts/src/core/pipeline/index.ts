// Pipeline layer — composition of buffering + per-batch stages. The console and BetterStack adapters are in ../../adapters/pipeline.ts.

export { PipelineTransport } from './pipelineTransport.js';
export type { PipelineTransportOptions } from './pipelineTransport.js';
export type { Stage } from './stage.js';
export { toStoreLevel } from './levelMap.js';
export type { LogLayerLevel } from './levelMap.js';
