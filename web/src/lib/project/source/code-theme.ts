import { HighlightStyle, syntaxHighlighting } from '@codemirror/language';
import { EditorView } from '@codemirror/view';
import { tags as t } from '@lezer/highlight';

/** Gruvbox Material through the app's tokens: the editor never names a color itself. */
const highlight = HighlightStyle.define([
  {
    tag: [t.keyword, t.controlKeyword, t.moduleKeyword, t.definitionKeyword],
    color: 'var(--red)',
    fontStyle: 'italic',
  },
  { tag: [t.typeName, t.className, t.namespace], color: 'var(--yellow)' },
  { tag: [t.function(t.variableName), t.function(t.propertyName)], color: 'var(--green)' },
  { tag: [t.string, t.special(t.string), t.regexp], color: 'var(--aqua)' },
  { tag: [t.number, t.bool, t.null, t.atom], color: 'var(--purple)' },
  { tag: [t.operator, t.punctuation, t.bracket], color: 'var(--orange)' },
  {
    tag: [t.comment, t.lineComment, t.blockComment, t.docComment],
    color: 'var(--grey)',
    fontStyle: 'italic',
  },
  { tag: [t.meta, t.annotation, t.processingInstruction], color: 'var(--aqua)' },
  { tag: [t.propertyName, t.attributeName], color: 'var(--blue)' },
  { tag: [t.tagName], color: 'var(--orange)' },
  { tag: [t.heading], color: 'var(--orange)', fontWeight: 'bold' },
  { tag: [t.link, t.url], color: 'var(--blue)', textDecoration: 'underline' },
  { tag: [t.emphasis], fontStyle: 'italic' },
  { tag: [t.strong], fontWeight: 'bold' },
  { tag: [t.monospace], color: 'var(--aqua)' },
  { tag: [t.invalid], color: 'var(--red)' },
]);

const chrome = EditorView.theme(
  {
    '&': {
      height: '100%',
      color: 'var(--fg)',
      backgroundColor: 'var(--bg0)',
      fontSize: 'var(--text)',
    },
    '&.cm-focused': { outline: 'none' },
    '.cm-scroller': { fontFamily: 'var(--font-mono)', lineHeight: '1.45' },
    '.cm-content': { padding: 'var(--space-3) 0', caretColor: 'var(--fg-bright)' },
    '.cm-line': { padding: '0 var(--space-6) 0 var(--space-3)' },
    '.cm-gutters': {
      backgroundColor: 'var(--bg0)',
      color: 'var(--grey-dim)',
      border: 'none',
      borderRight: '1px solid var(--bg3)',
    },
    '.cm-lineNumbers .cm-gutterElement': {
      padding: '0 var(--space-3) 0 var(--space-5)',
      cursor: 'pointer',
    },
    '.cm-lineNumbers .cm-gutterElement:hover': { color: 'var(--fg)' },
    '.cm-activeLineGutter, .cm-activeLine': { backgroundColor: 'transparent' },
    '.cm-target-line': { backgroundColor: 'var(--bg-purple)' },
    '.cm-target-gutter': { color: 'var(--purple)' },
    '.cm-foldGutter .cm-gutterElement': { color: 'var(--grey-dim)', cursor: 'pointer' },
    '.cm-foldPlaceholder': {
      backgroundColor: 'var(--bg1)',
      border: '1px solid var(--bg3)',
      borderRadius: '0',
      color: 'var(--grey)',
    },
    '&.cm-focused .cm-selectionBackground, .cm-selectionBackground, ::selection': {
      backgroundColor: 'var(--bg3)',
    },
    '.cm-searchMatch': { backgroundColor: 'var(--bg1)', outline: '1px solid var(--yellow)' },
    '.cm-searchMatch-selected': { backgroundColor: 'var(--bg3)' },
    '.cm-panels': {
      backgroundColor: 'var(--bg-dim)',
      color: 'var(--fg)',
      borderColor: 'var(--bg3)',
    },
  },
  { dark: true },
);

export const codeTheme = [chrome, syntaxHighlighting(highlight)];
