import { expect, test } from 'vitest';
import type { DocEntry } from '../adapters/workspace.ts';
import { searchDocs } from './doc-search.ts';

const doc = (id: string, title: string, markdown: string): DocEntry => ({
  id,
  projectId: 'p',
  title,
  icon: 'file-text',
  markdown,
  approval: null,
  folder: null,
});

const docs = [
  doc('spec', 'spec: WA login', '# Spec\n\n- Tokens never on disk in clear.\n'),
  doc('log', 'logbook', '# Logbook\n\n- **16:30** Tony renamed the login classes.\n'),
];

test('matches title or body, ignoring case, titles first', () => {
  expect(searchDocs(docs, 'LOGIN').map((r) => r.doc.id)).toEqual(['spec', 'log']);
  expect(searchDocs(docs, 'keystore')).toEqual([]);
});

test('a body match carries a plain-text snippet around it', () => {
  const [hit] = searchDocs(docs, 'disk');

  expect(hit?.snippet).toBe('Tokens never on disk in clear.');
});

test('an empty query finds nothing', () => {
  expect(searchDocs(docs, '  ')).toEqual([]);
});
