import { adbSources } from './source-seed-adb.ts';
import { appSources } from './source-seed-app.ts';
import { miscSources } from './source-seed-misc.ts';
import { parseMachine } from './machine-format.ts';
import { clubMachineDocs } from './state-machines-seed.ts';

/** Reads a project's files. Local until the daemon serves the checkout. */
export type SourceFilesAdapter = {
  /** The text of the file, or undefined when it is not there. */
  read(projectId: string, path: string): string | undefined;
};

/** Each machine's state type as the code declares it, at the line its doc points to. */
const declared = Object.fromEntries(
  clubMachineDocs.map((d) => {
    const m = parseMachine(d.markdown, { id: d.id, projectId: d.projectId, docId: d.id });
    const pkg = m.file.split('/java/')[1]?.split('/').slice(0, -1).join('.') ?? 'club';
    const names = m.states.map((st) => `    ${st.name.toUpperCase()},`);

    return [
      m.file,
      [`package ${pkg}`, '', `enum class ${m.typeName} {`, ...names, '}', ''].join('\n'),
    ];
  }),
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
