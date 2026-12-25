import { expect, test } from 'vitest';
import type { DocEntry } from '../adapters/workspace.ts';
import { docTree, folderOf } from './doc-tree.ts';

const doc = (id: string, folder: string | null): DocEntry => ({
  id,
  projectId: 'p',
  title: id,
  icon: 'file-text',
  markdown: '',
  approval: null,
  folder,
});

test('folders nest by path, sorted, with loose docs at the root', () => {
  const tree = docTree([
    doc('log', null),
    doc('b', 'specs/auth'),
    doc('a', 'specs'),
    doc('plan', 'plans'),
  ]);

  expect(tree.docs.map((d) => d.id)).toEqual(['log']);
  expect(tree.folders.map((f) => f.path)).toEqual(['plans', 'specs']);
  const specs = tree.folders[1];

  expect(specs?.docs.map((d) => d.id)).toEqual(['a']);
  expect(specs?.folders.map((f) => [f.name, f.path])).toEqual([['auth', 'specs/auth']]);
});

test('folderOf lists every folder a doc sits in, outermost first', () => {
  expect(folderOf(doc('b', 'specs/auth'))).toEqual(['specs', 'specs/auth']);
  expect(folderOf(doc('log', null))).toEqual([]);
});
