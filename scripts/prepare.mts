#!/usr/bin/env node
import { execSync } from 'node:child_process';

if (process.env.DOCKER_BUILD !== 'true') {
  execSync('lefthook install --force', { stdio: 'inherit' });
}
