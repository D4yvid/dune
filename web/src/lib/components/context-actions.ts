import type { Attachment } from 'svelte/attachments';
import type { IconName } from '../icons/paths.ts';

/** One entry of the app's right click menu. */
export type MenuAction = {
  label: string;
  icon?: IconName;
  /** A key hint shown on the right, such as Ctrl+C. */
  hint?: string;
  disabled?: boolean;
  run: () => void;
};

const providers = new WeakMap<Element, () => MenuAction[]>();

/**
 * Gives an element its own entries in the right click menu. A right click inside it lists these
 * first, then those of the elements around it, then the menu's own (copy, open link, back…).
 */
export const contextActions =
  (provide: () => MenuAction[]): Attachment<HTMLElement> =>
  (node) => {
    providers.set(node, provide);

    return () => providers.delete(node);
  };

/** The entries every element from `target` outward gives, innermost first, one group each. */
export function providedActions(target: Element): MenuAction[][] {
  const groups: MenuAction[][] = [];

  for (let el: Element | null = target; el; el = el.parentElement) {
    const actions = providers.get(el)?.();

    if (actions?.length) groups.push(actions);
  }

  return groups;
}

/** Puts text on the clipboard; outside a secure context (plain http) through a hidden field. */
export function copyText(text: string): void {
  if (window.isSecureContext && navigator.clipboard) {
    void navigator.clipboard.writeText(text);

    return;
  }

  copyThroughField(text);
}

/** A copy command on a hidden field holding `text`, which fires the page's copy event. */
function copyThroughField(text: string): void {
  const field = document.createElement('textarea');

  field.value = text;
  field.style.position = 'fixed';
  field.style.opacity = '0';
  document.body.append(field);
  field.select();
  document.execCommand('copy');
  field.remove();
}

/**
 * Puts a rich copy on the clipboard: `text` (with mention tokens, so a composer turns them back into
 * chips) and `html` (for apps that paste formatting). Goes through a copy event, which works on
 * plain http too.
 */
export function copyRich(text: string, html: string): void {
  const oncopy = (event: ClipboardEvent) => {
    event.preventDefault();
    event.clipboardData?.setData('text/plain', text);
    event.clipboardData?.setData('text/html', html);
  };

  document.addEventListener('copy', oncopy, { capture: true, once: true });
  copyThroughField(text);
  document.removeEventListener('copy', oncopy, { capture: true });
}
