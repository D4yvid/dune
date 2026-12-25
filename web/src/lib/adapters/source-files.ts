import { adbSources } from './source-seed-adb.ts';
import { appSources } from './source-seed-app.ts';
import { miscSources } from './source-seed-misc.ts';
import { clubStateMachines } from './state-machines-seed.ts';

/** Reads a project's files. Local until the daemon serves the checkout. */
export type SourceFilesAdapter = {
  /** The text of the file, or undefined when it is not there. */
  read(projectId: string, path: string): string | undefined;
};

const declared = Object.fromEntries(
  clubStateMachines.map((m) => [
    m.file,
    `// ${m.owner}: its states, in dune's state syntax\n\n${m.definition}\n`,
  ]),
);

export const clubSources: Record<string, string> = {
  ...appSources,
  ...adbSources,
  ...miscSources,
  ...declared,
};

/** The 1-based line of the first occurrence of `needle`, for seeds that point into the code. */
export const lineOf = (sources: Record<string, string>, path: string, needle: string) => {
  const index = (sources[path] ?? '').split('\n').findIndex((line) => line.includes(needle));

  return index + 1;
};

export const localSourceFiles = (): SourceFilesAdapter => ({
  read: (projectId, path) => (projectId === 'club-device' ? clubSources[path] : undefined),
});
