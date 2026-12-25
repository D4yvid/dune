import { iconPaths } from '../icons/paths.ts';
import { type Mentionable, tokenOf } from './mentionables.ts';

const face = (m: Mentionable) => {
  if (m.picture) {
    const img = document.createElement('img');
    img.src = m.picture;
    img.alt = '';

    return img;
  }

  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  svg.setAttribute('viewBox', '0 0 24 24');
  svg.setAttribute('fill', 'currentColor');
  svg.setAttribute('aria-hidden', 'true');
  svg.innerHTML = iconPaths[m.icon];

  return svg;
};

/** A mention as a DOM chip (`.mention-ref`): a link when it has somewhere to go; it carries its token. */
export function mentionChip(m: Mentionable, link = true): HTMLElement {
  const el = document.createElement(link && m.href ? 'a' : 'span');
  el.className = 'mention-ref';
  el.title = m.detail ? `${m.label} · ${m.detail}` : m.label;
  el.dataset.token = tokenOf(m);

  if (el instanceof HTMLAnchorElement && m.href) el.href = m.href;

  const name = document.createElement('span');
  name.textContent = m.label;
  el.append(face(m), name);

  return el;
}
