import { iconPaths } from '../icons/paths.ts';
import { identicon, paintIdenticon } from './identicon.ts';
import { type Mentionable, tokenOf } from './mentionables.ts';

const face = (m: Mentionable) => {
  if (m.picture) {
    const img = document.createElement('img');
    img.src = m.picture;
    img.alt = '';

    return img;
  }

  if (m.kind === 'agent') {
    // No picture: the agent's identicon, on a dark shade of its colour, as Avatar draws it.
    const canvas = document.createElement('canvas');
    canvas.width = 8;
    canvas.height = 8;
    canvas.className = 'mention-face';
    canvas.style.setProperty('--face', identicon(m.label).color);
    canvas.dataset.face = m.label;
    paintIdenticon(canvas, m.label);

    return canvas;
  }

  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  svg.setAttribute('viewBox', '0 0 24 24');
  svg.setAttribute('fill', 'currentColor');
  svg.setAttribute('aria-hidden', 'true');

  if (m.tone) svg.style.color = m.tone;

  svg.innerHTML = iconPaths[m.icon];

  return svg;
};

/** A mention as a DOM chip (`.mention-ref`): a link when it has somewhere to go; it carries its token. */
export function mentionChip(m: Mentionable, link = true): HTMLElement {
  const el = document.createElement(link && m.href && !m.missing ? 'a' : 'span');
  el.className = m.missing ? 'mention-ref missing' : 'mention-ref';
  el.dataset.tooltip = m.missing
    ? `${m.label} · not found`
    : m.detail
      ? `${m.label} · ${m.detail}`
      : m.label;

  el.dataset.token = tokenOf(m);

  if (el instanceof HTMLAnchorElement && m.href) el.href = m.href;

  const name = document.createElement('span');
  name.textContent = m.label;
  el.append(face(m), name);

  return el;
}

/** Chips that went through HTML text lose their drawn faces; this draws them again. */
export function paintFaces(root: ParentNode): void {
  for (const canvas of root.querySelectorAll<HTMLCanvasElement>('canvas[data-face]'))
    paintIdenticon(canvas, canvas.dataset.face ?? '');
}
