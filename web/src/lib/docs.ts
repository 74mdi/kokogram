import { marked } from 'marked';

const files = import.meta.glob('../../docs/*.md', { query: '?raw', import: 'default', eager: true }) as Record<string, string>;

export const order = ['self-hosting', 'clients', 'free-hosting', 'build', 'configuration', 'api', 'faq', 'privacy'];
export const titles: Record<string, string> = { 'self-hosting': 'Self-hosting', clients: 'Clients', 'free-hosting': 'Free hosting', build: 'Build from source', configuration: 'Configuration', api: 'API', faq: 'FAQ', privacy: 'Privacy' };

/** Markdown comes from this repository at build time, never from users, so rendering it as HTML is safe. */
export function render(slug: string): string | undefined {
  const raw = files[`../../docs/${slug}.md`];
  return raw === undefined ? undefined : labelCells(marked.parse(raw, { async: false }) as string);
}

const text = (h: string) => h.replace(/<[^>]*>/g, '').replace(/&amp;/g, '&').replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '').trim();
const attr = (v: string) => v.replace(/&/g, '&amp;').replace(/"/g, '&quot;').replace(/</g, '&lt;');

/** Copies each header into its cells as data-label, so a phone layout can stack a row and still say which column a value is. */
export function labelCells(html: string): string {
  return html.replace(/<table>[\s\S]*?<\/table>/g, (table) => {
    const heads = [...table.matchAll(/<th[^>]*>([\s\S]*?)<\/th>/g)].map((m) => text(m[1]!));
    if (heads.length === 0) return table;
    return table.replace(/<tr>[\s\S]*?<\/tr>/g, (row) => {
      if (row.includes('<th')) return row;
      let i = 0;
      return row.replace(/<td([^>]*)>/g, (_, a: string) => `<td${a} data-label="${attr(heads[i++] ?? '')}">`);
    });
  });
}
