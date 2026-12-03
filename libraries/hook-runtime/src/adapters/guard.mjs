import { execFileSync, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, realpathSync, unlinkSync } from 'node:fs';
import { dirname, isAbsolute, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { basename, commandsIn, splitCommands, stripWrappers } from '../core/commands.mjs';

export { splitCommands, stripWrappers };

const DENY_FILE = join(dirname(fileURLToPath(import.meta.url)), '..', 'deny.json');
export const APPROVE_FILE = '.agent-guard-approve';

const RULE_KEYS = new Set(['command', 'args_sequential', 'args_any_of', 'file_path', 'condition', 'ask', 'reason']);

/** Returns `{ rules }` or `{ error }`; an unusable list must fail closed for Bash. */
export function loadRules(path = DENY_FILE) {
  let rules;
  try {
    rules = JSON.parse(readFileSync(path, 'utf8')).rules;
  } catch (error) {
    return { error: `${path}: ${error instanceof Error ? error.message : String(error)}` };
  }
  if (!Array.isArray(rules)) return { error: `${path}: "rules" must be an array` };
  const problems = rules.flatMap((rule, i) => ruleProblems(rule).map((p) => `rules[${i}]: ${p}`));
  return problems.length > 0 ? { error: `${path}: ${problems.join('; ')}` } : { rules };
}

function ruleProblems(rule) {
  if (rule === null || typeof rule !== 'object') return ['not an object'];
  const problems = Object.keys(rule).filter((k) => !RULE_KEYS.has(k)).map((k) => `unknown key "${k}"`);
  if (typeof rule.reason !== 'string' || rule.reason.length === 0) problems.push('"reason" must be a non-empty string');
  if ((typeof rule.command === 'string') === (typeof rule.file_path === 'string')) {
    problems.push('exactly one of "command" or "file_path" is required');
  }
  const patterns = [rule.command, rule.file_path, ...(rule.args_sequential ?? []), ...(rule.args_any_of ?? [])];
  for (const p of patterns.filter((x) => x !== undefined)) {
    try {
      new RegExp(p);
    } catch {
      problems.push(`invalid regex ${JSON.stringify(p)}`);
    }
  }
  return problems;
}

const normalizeArg = (arg) => (arg.startsWith('./') ? arg.slice(2) : arg);
const compile = (pattern) => new RegExp(normalizeArg(pattern));

function argsMatch(rule, args) {
  const norm = args.map(normalizeArg);
  if (rule.args_any_of && !rule.args_any_of.some((p) => norm.some((a) => compile(p).test(a)))) return false;
  let at = 0;
  for (const p of rule.args_sequential ?? []) {
    const re = compile(p);
    while (at < norm.length && !re.test(norm[at])) at++;
    if (at++ >= norm.length) return false;
  }
  return true;
}

function commandRuleMatches(rule, tokens) {
  if (typeof rule.command !== 'string') return false;
  return new RegExp(`^(?:${rule.command})$`).test(basename(tokens[0])) && argsMatch(rule, tokens.slice(1));
}

/** Runs a rule's `condition` script; exit 0 means the rule applies. */
export function runCondition(script, command, tokens, root) {
  const env = { ...process.env, GUARD_COMMAND: command };
  tokens.forEach((t, i) => (env[`GUARD_ARG_${i}`] = t));
  return spawnSync(process.execPath, [resolve(root, script)], { env, stdio: 'ignore' }).status === 0;
}

/** First rule hit across the command's simple commands, honouring each rule's condition. */
export function matchCommand(command, rules, { root, condition = runCondition } = {}) {
  for (const { raw, tokens } of commandsIn(command)) {
    const rule = rules.find(
      (r) => commandRuleMatches(r, tokens) && (!r.condition || condition(r.condition, command, tokens, root))
    );
    if (rule) return { rule, segment: raw.join(' ') };
  }
  return null;
}

function matchFile(filePath, rules, root) {
  const rel = repoRelative(filePath, root);
  return rules.find((r) => typeof r.file_path === 'string' && new RegExp(r.file_path).test(rel)) ?? null;
}

function repoRelative(filePath, root) {
  if (!isAbsolute(filePath)) return filePath;
  const canonical = realpathOfNearest(filePath);
  const inRoot = relative(realpathOfNearest(root), canonical);
  if (!inRoot.startsWith('..') && !isAbsolute(inRoot)) return inRoot;
  try {
    const top = execFileSync('git', ['-C', nearestDir(filePath), 'rev-parse', '--show-toplevel'], {
      encoding: 'utf8',
      stdio: ['ignore', 'pipe', 'ignore'],
    }).trim();
    return relative(realpathOfNearest(top), canonical);
  } catch {
    return filePath;
  }
}

function nearestDir(p) {
  let dir = dirname(p);
  while (!existsSync(dir) && dir !== dirname(dir)) dir = dirname(dir);
  return dir;
}

function realpathOfNearest(p) {
  let tail = '';
  let at = p;
  while (!existsSync(at) && at !== dirname(at)) {
    tail = join(at.slice(dirname(at).length + 1), tail);
    at = dirname(at);
  }
  try {
    return join(realpathSync(at), tail);
  } catch {
    return p;
  }
}

export const commandToken = (segment) => createHash('sha256').update(segment).digest('hex').slice(0, 16);

function approvalMessage(reason, command, segment, approveFile) {
  return [
    `APPROVAL REQUIRED — ${reason}`,
    `Command: ${command}`,
    '',
    'STOP. Ask the user (question tool: "Allow this command to run?", Yes/No) and wait.',
    'If YES, make two separate Bash calls, no && or pipes:',
    `  1. printf '${commandToken(segment)}' > ${approveFile}`,
    `  2. ${command}`,
    'If NO, do nothing. Each approval is one-time only.',
  ].join('\n');
}

/**
 * The PreToolUse decision for one payload: a deny reason, or null to let it through.
 * Edit/Write never fail closed: they are how a broken deny list gets fixed.
 */
export function decide(payload, { root, loaded = loadRules(), condition } = {}) {
  const tool = payload?.tool_name;
  const input = payload?.tool_input ?? {};
  if (tool === 'Edit' || tool === 'Write') {
    if (loaded.error || typeof input.file_path !== 'string') return null;
    const rule = matchFile(input.file_path, loaded.rules, root);
    return rule ? `BLOCKED by approve guard: ${rule.reason}\nFile: ${input.file_path}` : null;
  }
  if (tool !== 'Bash' || typeof input.command !== 'string') return null;
  if (loaded.error) {
    return `BLOCKED by approve guard: its deny list is invalid, so every Bash call is refused.\n${loaded.error}\nFix it with Edit, then retry.`;
  }
  const missing = condition === undefined ? loaded.rules.filter((r) => r.condition && !existsSync(resolve(root, r.condition))) : [];
  if (missing.length > 0) {
    return `BLOCKED by approve guard: a rule's condition script does not exist, so every Bash call is refused.\n${missing.map((r) => r.condition).join(', ')}\nRestore the script or fix the deny list with Edit, then retry.`;
  }
  const hit = matchCommand(input.command, loaded.rules, { root, condition });
  if (!hit) return null;
  if (!hit.rule.ask) return `BLOCKED by approve guard: ${hit.rule.reason}\nCommand: ${input.command}`;
  const approveFile = join(root, APPROVE_FILE);
  try {
    if (readFileSync(approveFile, 'utf8').trim() === commandToken(hit.segment)) {
      unlinkSync(approveFile);
      return null;
    }
  } catch {
    // no approval on file
  }
  return approvalMessage(hit.rule.reason, input.command, hit.segment, approveFile);
}

export const denyOutput = (reason) =>
  JSON.stringify({
    hookSpecificOutput: { hookEventName: 'PreToolUse', permissionDecision: 'deny', permissionDecisionReason: reason },
  });
