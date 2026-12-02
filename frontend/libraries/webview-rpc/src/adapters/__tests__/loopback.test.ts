import { createLoopbackPair } from '../../testing';
import { rpcContract } from './contract';

rpcContract('the loopback double', createLoopbackPair);
