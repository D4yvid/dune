import { render } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import CodeView from './CodeView.svelte';

const text = 'package club\n\nfun main() {\n    println("hi")\n}\n';

describe('CodeView', () => {
  it('shows the file read-only, labelled by its path', () => {
    const { container } = render(CodeView, { text, path: 'Main.kt' });
    const content = container.querySelector('.cm-content');

    expect(content?.getAttribute('aria-label')).toBe('Main.kt');
    expect(content?.getAttribute('aria-readonly')).toBe('true');
    expect(content?.getAttribute('contenteditable')).toBe('false');
    expect(container.textContent).toContain('println("hi")');
  });

  it('lights the line in view', () => {
    const { container } = render(CodeView, { text, path: 'Main.kt', line: 3 });

    expect(container.querySelector('.cm-target-line')?.textContent).toBe('fun main() {');
  });
});
