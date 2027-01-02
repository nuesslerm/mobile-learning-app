/** `condition` of a deny rule: exit 0 when the command runs a whole build, suite or check, which `wf run` replays. */
const CARGO_OPTION = String.raw`(-p|--package|--test|--bin|--example|--features|--manifest-path|--target|--target-dir|--profile|-j|--jobs|--exclude|--color) \S+`;
const CARGO_TEST_WITHOUT_A_NAME = String.raw`(test|t)( ${CARGO_OPTION}| (?!-- )-\S+)*( --(?!.*(--ignored|--exact|--list))( -\S+( \d+)?)*)?$`;
const VITEST_OPTION = String.raw`(-c|--config|-r|--root|--dir|--project|--reporter|--exclude|--pool|--maxWorkers) \S+`;

const WHOLE: Record<string, RegExp> = {
  nx: /^/,
  cargo: new RegExp(String.raw`^(\+\S+ )?((build|b|check|c|clippy|nextest)( |$)|${CARGO_TEST_WITHOUT_A_NAME})`),
  vitest: new RegExp(String.raw`^(run|watch|dev)?( ?${VITEST_OPTION}| ?-\S+)*$`),
  tsc: /^(?!.*(--version|--showConfig|--init))/,
  depcruise: /^(?!.*(--version|--init|--output-type))/,
  oxlint: /^(?!.*(--version|--rules|--fix))/,
};
const SCRIPT = /^(test|lint|typecheck|build)(:\S+)?$/;
const OPTIONS_WITH_VALUE = new Set(['-C', '--dir', '-F', '--filter', '-p', '--package']);

function afterOptions(args: string[]): string[] {
  let at = 0;
  while (args[at]?.startsWith('-')) at += OPTIONS_WITH_VALUE.has(args[at]) ? 2 : 1;
  return args.slice(at);
}

function runsWholeSuite([command = '', ...args]: string[]): boolean {
  const tool = command.split('/').pop() ?? command;
  if (tool === 'npx') return runsWholeSuite(afterOptions(args));
  if (tool === 'pnpm') {
    const [verb = '', ...rest] = afterOptions(args);
    if (verb === 'exec') return runsWholeSuite(afterOptions(rest));
    if (verb === 'run') return SCRIPT.test(rest.join(' '));
    return SCRIPT.test([verb, ...rest].join(' ')) || runsWholeSuite([verb, ...rest]);
  }
  return Object.hasOwn(WHOLE, tool) && WHOLE[tool].test(args.join(' '));
}

const tokens: string[] = [];
for (let i = 0; process.env[`GUARD_ARG_${i}`] !== undefined; i++) tokens.push(process.env[`GUARD_ARG_${i}`] ?? '');
process.exitCode = runsWholeSuite(tokens) ? 0 : 1;
