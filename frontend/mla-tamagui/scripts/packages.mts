/** The package manager, for scripts: each answers the arguments of `spawn` and `spawnSync`. Only this file names it. */
type Command = [program: string, args: string[]];

/** The script `name` of the package in the working folder, or of the workspace's package `of`. */
export const script = (name: string, of?: string): Command => ['pnpm', [...(of ? ['--filter', of] : []), 'run', name]];

/** A program of a published package that the workspace does not install. */
export const published = (name: string, args: string[]): Command => ['npx', [name, ...args]];
