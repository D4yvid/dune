import { selectionText } from '../components/rich-text.ts';

/**
 * Copying any part of the page that holds mention chips (a chat message, a comment) puts their tokens
 * in the text, so pasting into a composer brings the mentions back. The composer handles its own copies.
 */
export function installTokenCopy(): () => void {
  const oncopy = (event: ClipboardEvent) => {
    if (event.defaultPrevented || !event.clipboardData) return;

    const text = selectionText(document.getSelection());

    if (text === null) return;

    event.preventDefault();
    event.clipboardData.setData('text/plain', text);
  };

  document.addEventListener('copy', oncopy);

  return () => document.removeEventListener('copy', oncopy);
}
