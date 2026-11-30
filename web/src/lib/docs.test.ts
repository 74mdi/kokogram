import { describe, expect, it } from 'vitest';
import { labelCells, render } from './docs';

describe('labelCells', () => {
  it('copies headers into cells', () => {
    const html = '<table><thead><tr><th>Variable</th><th>Default</th></tr></thead><tbody><tr><td><code>A</code></td><td>off</td></tr></tbody></table>';
    expect(labelCells(html)).toBe('<table><thead><tr><th>Variable</th><th>Default</th></tr></thead><tbody><tr><td data-label="Variable"><code>A</code></td><td data-label="Default">off</td></tr></tbody></table>');
  });
  it('leaves tables without headers and plain html alone', () => {
    expect(labelCells('<p>hi</p>')).toBe('<p>hi</p>');
    const t = '<table><tbody><tr><td>x</td></tr></tbody></table>';
    expect(labelCells(t)).toBe(t);
  });
  it('labels every table in the real docs', () => {
    const out = render('configuration')!;
    expect(out).toContain('data-label="Variable"');
    expect(out.match(/<td(?![^>]*data-label)/g)).toBeNull();
  });
});
