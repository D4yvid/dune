import { mentionChip } from './mention-chip.ts';
import { parseDirectives } from './directives.ts';
import { linkMentions, type Mentionable, resolveDirective } from './mentionables.ts';
import { findQuery } from './mentions.ts';

/** Keeps a line break at the very end visible; never part of the text. */
const FILLER = '​';

/** The field's text: chips as their tokens, breaks as newlines. */
/** Elements that sit in a line of text; any other element starts a line of its own. */
const INLINE = new Set([
  'SPAN',
  'A',
  'B',
  'I',
  'EM',
  'STRONG',
  'CODE',
  'MARK',
  'S',
  'U',
  'SMALL',
  'SUB',
  'SUP',
  'TIME',
]);

/** One node as text: a chip as its token, a break as a newline, a block on a line of its own. */
function nodeText(node: Node, before: string): string {
  if (node instanceof Text) return node.data;

  if (!(node instanceof HTMLElement)) return '';

  if (node.dataset.token) return node.dataset.token;

  if (node instanceof HTMLBRElement) return '\n';

  if (INLINE.has(node.tagName)) return serialize(node);

  return (before && !before.endsWith('\n') ? '\n' : '') + serialize(node);
}

export function serialize(root: Node): string {
  let out = '';

  for (const node of root.childNodes) out += nodeText(node, out);

  return out.replaceAll(FILLER, '');
}

export type RichQuery = { node: Text; start: number; end: number; query: string };

/** The `@word` ending at the caret, when the caret sits in the field's text. */
export function queryAt(root: HTMLElement): RichQuery | null {
  const selection = root.ownerDocument.getSelection();
  const node = selection?.anchorNode;

  if (!selection?.isCollapsed || !(node instanceof Text) || !root.contains(node)) return null;

  const end = selection.anchorOffset;
  // The filler counts as a space, so a line it starts still opens the picker and offsets stay put.
  const found = findQuery(node.data.slice(0, end).replaceAll(FILLER, ' '), end);

  return found ? { node, start: found.start, end, query: found.query } : null;
}

const caretAfter = (node: Node) => {
  const selection = node.ownerDocument?.getSelection();
  const range = node.ownerDocument?.createRange();

  if (!selection || !range) return;

  range.setStartAfter(node);
  range.collapse(true);
  selection.removeAllRanges();
  selection.addRange(range);
};

/** Replaces the `@word` with the mention's chip and a space, the caret after them. */
export function insertChip(q: RichQuery, mention: Mentionable): void {
  const range = q.node.ownerDocument.createRange();
  range.setStart(q.node, q.start);
  range.setEnd(q.node, q.end);
  range.deleteContents();
  const chip = mentionChip(mention, false);
  chip.setAttribute('contenteditable', 'false');
  const space = q.node.ownerDocument.createTextNode(' ');
  range.insertNode(space);
  range.insertNode(chip);
  caretAfter(space);
}

/** Types text at the caret (a pasted string, a Shift+Enter break), or at the end without one. */
export function insertText(root: HTMLElement, text: string): void {
  const selection = root.ownerDocument.getSelection();
  const inside = selection?.rangeCount && root.contains(selection.getRangeAt(0).startContainer);
  const range = inside && selection ? selection.getRangeAt(0) : root.ownerDocument.createRange();

  if (!inside) {
    range.selectNodeContents(root);
    range.collapse(false);
  }

  range.deleteContents();
  const node = root.ownerDocument.createTextNode(text);
  range.insertNode(node);

  if (text.endsWith('\n') && !node.nextSibling)
    node.after(root.ownerDocument.createTextNode(FILLER));

  caretAfter(node);
}

/** Puts the caret at `offset` in a text node. */
export function caretAt(node: Text, offset: number): void {
  const selection = node.ownerDocument.getSelection();
  const range = node.ownerDocument.createRange();
  range.setStart(node, offset);
  range.collapse(true);
  selection?.removeAllRanges();
  selection?.addRange(range);
}

/** Puts the caret at the end of the field. */
export function caretToEnd(root: HTMLElement): void {
  const selection = root.ownerDocument.getSelection();
  const range = root.ownerDocument.createRange();
  range.selectNodeContents(root);
  range.collapse(false);
  selection?.removeAllRanges();
  selection?.addRange(range);
}

/** Pastes text at the caret, turning each mention in it (`@Tony`, `@work:CLUB-28`) back into a chip. */
export function insertRich(root: HTMLElement, text: string, mentionables: Mentionable[]): void {
  const doc = root.ownerDocument;
  const fragment = doc.createDocumentFragment();

  for (const segment of linkMentions(text, mentionables)) {
    if ('text' in segment) fragment.append(segment.text);
    else {
      const chip = mentionChip(segment.mention, false);
      chip.setAttribute('contenteditable', 'false');
      fragment.append(chip);
    }
  }

  const last = fragment.lastChild;
  const selection = doc.getSelection();
  const inside = selection?.rangeCount && root.contains(selection.getRangeAt(0).startContainer);
  const range = inside && selection ? selection.getRangeAt(0) : doc.createRange();

  if (!inside) {
    range.selectNodeContents(root);
    range.collapse(false);
  }

  range.deleteContents();
  range.insertNode(fragment);

  if (last) caretAfter(last);
}

/** The selected part of the page as text, with chips as their tokens; null when nothing has a token. */
export function selectionText(selection: Selection | null): string | null {
  if (!selection || selection.isCollapsed || selection.rangeCount === 0) return null;

  const fragment = selection.getRangeAt(0).cloneContents();

  return fragment.querySelector('[data-token]') ? serialize(fragment) : null;
}

/**
 * A directive typed by hand (`{!@work-item(id: "CLUB-28")!}`) turns into its chip the moment its
 * closing `!}` lands at the caret, when it cites something known. Whether one did.
 */
export function chipTypedDirective(root: HTMLElement, mentionables: Mentionable[]): boolean {
  const selection = root.ownerDocument.getSelection();
  const node = selection?.anchorNode;

  if (!selection?.isCollapsed || !(node instanceof Text) || !root.contains(node)) return false;

  const end = selection.anchorOffset;
  const start = node.data.lastIndexOf('{!@', end);
  const typed = node.data.slice(start, end);
  const [only, extra] = start < 0 || node.data[start - 1] === '\\' ? [] : parseDirectives(typed);
  const mention =
    only && !extra && 'directive' in only && only.raw === typed
      ? resolveDirective(only.directive, mentionables)
      : null;

  if (!mention) return false;

  const range = root.ownerDocument.createRange();
  range.setStart(node, start);
  range.setEnd(node, end);
  range.deleteContents();
  const chip = mentionChip(mention, false);
  chip.setAttribute('contenteditable', 'false');
  range.insertNode(chip);
  caretAfter(chip);

  return true;
}

/** A mention at the end of the field, with a space after it, the caret after that. */
export function appendChip(root: HTMLElement, mention: Mentionable): void {
  root.focus();
  caretToEnd(root);
  const range = root.ownerDocument.getSelection()?.getRangeAt(0);

  if (!range) return;

  const chip = mentionChip(mention, false);
  chip.setAttribute('contenteditable', 'false');
  const space = root.ownerDocument.createTextNode(' ');
  range.insertNode(space);
  range.insertNode(chip);
  caretAfter(space);
}

/** Copies the selection with chips as their tokens, so pasting brings the mentions back. */
export function copySelection(event: ClipboardEvent): boolean {
  const text = selectionText(document.getSelection());

  if (text === null || !event.clipboardData) return false;

  event.preventDefault();
  event.clipboardData.setData('text/plain', text);

  return true;
}
