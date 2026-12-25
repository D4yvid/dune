import type { Attachment } from 'svelte/attachments';

/** `text` cut to `room` characters with an ellipsis in the middle, keeping both ends. */
export function middleTruncate(text: string, room: number): string {
  if (text.length <= room) return text;

  if (room <= 1) return '…';

  const head = Math.ceil((room - 1) / 2);

  return `${text.slice(0, head)}…${text.slice(text.length - (room - 1 - head))}`;
}

/**
 * Keeps `full` on one line inside the element's parent, cut in the middle when it does not fit
 * (paths keep their start and their file name). The font is monospace, so a character's width is
 * the full text's width over its length.
 */
export const middleEllipsis =
  (full: string): Attachment<HTMLElement> =>
  (node) => {
    const line = node.parentElement;

    if (!line) return;

    const fit = () => {
      node.textContent = full;
      const over = line.scrollWidth - line.clientWidth;

      if (over <= 0 || full.length === 0) return;

      const perChar = node.getBoundingClientRect().width / full.length;

      if (perChar <= 0) return;

      node.textContent = middleTruncate(
        full,
        Math.floor((node.getBoundingClientRect().width - over) / perChar),
      );
    };

    const observer = new ResizeObserver(fit);

    observer.observe(line);
    fit();

    return () => observer.disconnect();
  };
