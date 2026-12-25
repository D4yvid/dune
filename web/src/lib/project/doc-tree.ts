import type { DocEntry } from '../adapters/workspace.ts';

export type DocFolder = { name: string; path: string; folders: DocFolder[]; docs: DocEntry[] };

const byName = (a: { name: string }, b: { name: string }) => a.name.localeCompare(b.name);

/** Every folder a doc sits in, outermost first: 'specs/auth' → ['specs', 'specs/auth']. */
export function folderOf(doc: DocEntry): string[] {
  if (!doc.folder) return [];

  const parts = doc.folder.split('/').filter(Boolean);

  return parts.map((_, i) => parts.slice(0, i + 1).join('/'));
}

/** The docs as a folder tree: folders sorted by name, loose docs kept at the root. */
export function docTree(docs: DocEntry[]): DocFolder {
  const root: DocFolder = { name: '', path: '', folders: [], docs: [] };

  for (const doc of docs) {
    let node = root;

    for (const path of folderOf(doc)) {
      let next = node.folders.find((f) => f.path === path);

      if (!next) {
        next = { name: path.split('/').at(-1) ?? path, path, folders: [], docs: [] };
        node.folders.push(next);
        node.folders.sort(byName);
      }

      node = next;
    }

    node.docs.push(doc);
  }

  return root;
}

/** What the well-known folders are called; any other folder shows its own name. */
const FOLDER_LABELS: Record<string, string> = {
  plans: 'Plans',
  machines: 'State machines',
  specs: 'Development specs',
  design: 'Design',
  decisions: 'Decisions',
  adr: 'Decisions',
  research: 'Research',
  runbooks: 'Runbooks',
  reviews: 'Reviews',
  reports: 'Reports',
  notes: 'Notes',
  guides: 'Guides',
};

export const folderLabel = (name: string): string => FOLDER_LABELS[name] ?? name;
