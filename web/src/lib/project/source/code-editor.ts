import { bracketMatching, codeFolding, foldGutter, indentUnit } from '@codemirror/language';
import { highlightSelectionMatches, search, searchKeymap } from '@codemirror/search';
import { Compartment, EditorState, type Extension, RangeSet, type Text } from '@codemirror/state';
import {
  Decoration,
  drawSelection,
  EditorView,
  GutterMarker,
  gutterLineClass,
  highlightSpecialChars,
  keymap,
  lineNumbers,
} from '@codemirror/view';
import { indentationMarkers } from '@replit/codemirror-indentation-markers';
import { type IconName, iconPaths } from '../../icons/paths.ts';
import { codeTheme } from './code-theme.ts';
import { detectIndent } from './indent.ts';
import { languageFor } from './languages.ts';

/** A pixelarticon as a DOM node, for CodeMirror's gutters (they take elements, not components). */
const pixelIcon = (name: IconName) => {
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  svg.setAttribute('viewBox', '0 0 24 24');
  svg.setAttribute('width', '18');
  svg.setAttribute('height', '18');
  svg.setAttribute('fill', 'currentColor');
  svg.setAttribute('shape-rendering', 'crispEdges');
  svg.setAttribute('aria-hidden', 'true');
  svg.innerHTML = iconPaths[name];
  const box = document.createElement('span');
  box.className = 'cm-pixel-icon';
  box.append(svg);

  return box;
};

class TargetGutter extends GutterMarker {
  override elementClass = 'cm-target-gutter';
}

const targetGutter = new TargetGutter();

/** The compartment that lights the line in view (`#L12`); swapped without rebuilding the editor. */
export const target = new Compartment();

/** Read-only now; the same editor turns editable when the owner (or an agent) writes. */
export const editing = new Compartment();

/** No caret while read-only: there is nowhere to type. It comes back with `editing`. */
const noCursor = EditorView.theme({ '.cm-cursorLayer': { display: 'none' } });

export const readOnly: Extension = [
  EditorState.readOnly.of(true),
  EditorView.editable.of(false),
  noCursor,
];

/** Lights line `n` in the text and its number in the gutter; nothing when it is out of range. */
export const targetLine = (doc: Text, n: number | undefined): Extension => {
  if (!n || n < 1 || n > doc.lines) return [];

  const from = doc.line(n).from;

  return [
    EditorView.decorations.of(
      Decoration.set([Decoration.line({ class: 'cm-target-line' }).range(from)]),
    ),
    gutterLineClass.of(RangeSet.of([targetGutter.range(from)])),
  ];
};

export type CodeStateOptions = {
  text: string;
  path: string;
  line?: number;
  label: string;
  onlinepick?: (line: number) => void;
};

export function codeState({ text, path, line, label, onlinepick }: CodeStateOptions): EditorState {
  const doc = EditorState.create({ doc: text }).doc;
  const indent = detectIndent(text);

  return EditorState.create({
    doc,
    extensions: [
      lineNumbers({
        domEventHandlers: {
          click: (view, block) => {
            onlinepick?.(view.state.doc.lineAt(block.from).number);

            return true;
          },
        },
      }),
      foldGutter({ markerDOM: (open) => pixelIcon(open ? 'chevron-down' : 'chevron-right') }),
      codeFolding(),
      indentUnit.of(indent.unit),
      EditorState.tabSize.of(indent.size),
      indentationMarkers({
        thickness: 1,
        hideFirstIndent: true,
        // The lit block follows the caret, and a read-only view has none.
        highlightActiveBlock: false,
        colors: {
          light: 'var(--bg3)',
          dark: 'var(--bg3)',
        },
      }),
      highlightSpecialChars(),
      drawSelection(),
      bracketMatching(),
      highlightSelectionMatches(),
      search({ top: true }),
      keymap.of(searchKeymap),
      EditorView.contentAttributes.of({
        'aria-label': label,
        'aria-readonly': 'true',
        tabindex: '0',
      }),
      languageFor(path).extension(),
      codeTheme,
      editing.of(readOnly),
      target.of(targetLine(doc, line)),
    ],
  });
}

/** Scrolls line `n` to the middle of the view. */
export const revealLine = (view: EditorView, n: number | undefined) => {
  if (!n || n < 1 || n > view.state.doc.lines) return;

  view.dispatch({
    effects: EditorView.scrollIntoView(view.state.doc.line(n).from, { y: 'center' }),
  });
};
