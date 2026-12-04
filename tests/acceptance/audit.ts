import type { Page } from '@playwright/test';

export interface ControlInfo {
  index: number; wrapped: boolean; html: string; tag: string; role: string | null; name: string; disabled: boolean;
  describedBy: string | null; active: boolean; text: string; type: string | null; checked: boolean | null;
}

const SELECTOR = 'button, a[href], input, select, textarea, summary, [role=button], [role=tab], [role=checkbox], [role=switch], [role=menuitem], [role=combobox], [role=option]';

/** Lists visible interactive controls with their computed accessible name. Marks each with data-audit-i. */
export async function listControls(page: Page, scope = 'body'): Promise<ControlInfo[]> {
  return page.evaluate(({ scope, selector }) => {
    const root = document.querySelector(scope) ?? document.body;
    const visible = (el: Element) => {
      const r = (el as HTMLElement).getBoundingClientRect();
      if (r.width === 0 || r.height === 0) return false;
      for (let n: Element | null = el; n; n = n.parentElement) {
        if (n.hasAttribute('hidden') || n.getAttribute('aria-hidden') === 'true' || n.hasAttribute('inert')) return false;
        const s = getComputedStyle(n);
        if (s.display === 'none' || s.visibility === 'hidden') return false;
      }
      return true;
    };
    const nameOf = (el: HTMLElement) => {
      const label = el.getAttribute('aria-label'); if (label?.trim()) return label.trim();
      const by = el.getAttribute('aria-labelledby');
      if (by) { const t = by.split(/\s+/).map(id => document.getElementById(id)?.textContent ?? '').join(' ').trim(); if (t) return t; }
      const labels = (el as HTMLInputElement).labels; if (labels?.length) { const t = [...labels].map(l => l.textContent ?? '').join(' ').trim(); if (t) return t; }
      const text = ((el.innerText || el.textContent) ?? '').trim(); if (text) return text;
      const img = el.querySelector('img[alt]'); if (img?.getAttribute('alt')?.trim()) return img.getAttribute('alt')!.trim();
      return (el.getAttribute('title') ?? '').trim();
    };
    const result: ControlInfo[] = [];
    [...root.querySelectorAll<HTMLElement>(selector)].filter(visible).forEach((el, index) => {
      el.setAttribute('data-audit-i', String(index));
      const inp = el as HTMLInputElement;
      result.push({
        index, tag: el.tagName.toLowerCase(), role: el.getAttribute('role'), name: nameOf(el),
        disabled: (el as HTMLButtonElement).disabled === true || el.getAttribute('aria-disabled') === 'true',
        wrapped: !!el.closest('.tooltip-trigger'), active: ['aria-current','aria-selected','aria-pressed'].some(a => { const v = el.getAttribute(a); return v !== null && v !== 'false'; }), describedBy: (() => { const id = el.getAttribute('aria-describedby'); return id ? (document.getElementById(id)?.textContent ?? null) : (el.getAttribute('title')); })(),
        text: (el.innerText ?? '').trim().slice(0, 60), html: el.outerHTML.slice(0, 140), type: el.getAttribute('type'),
        checked: ['checkbox', 'radio'].includes(inp.type) ? inp.checked : (el.getAttribute('aria-checked') ? el.getAttribute('aria-checked') === 'true' : null),
      });
    });
    return result;
  }, { scope, selector: SELECTOR });
}

/** Visible text problems that should never reach a user. */
export async function placeholderText(page: Page): Promise<string[]> {
  return page.evaluate(() => {
    const bad = /\b(undefined|NaN)\b|\[object |lorem ipsum|\bxxx\b|\{\{|\}\}/i; const marker = /\b(TODO|FIXME)\b/;
    const out: string[] = [];
    const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    for (let n = walker.nextNode(); n; n = walker.nextNode()) {
      const el = n.parentElement!;
      if (['SCRIPT', 'STYLE', 'NOSCRIPT'].includes(el.tagName)) continue;
      const r = el.getBoundingClientRect(); if (r.width === 0 || r.height === 0) continue;
      let hidden = false; for (let p: Element | null = el; p; p = p.parentElement) { if (p.hasAttribute('hidden') || getComputedStyle(p).display === 'none') { hidden = true; break; } }
      if (hidden) continue;
      const t = (n.textContent ?? '').trim(); if (t && (bad.test(t) || marker.test(t))) out.push(t.slice(0, 80));
    }
    return out;
  });
}

/** Empty boxes: visible bordered/background blocks with no text, media or controls inside. */
export async function emptyBoxes(page: Page): Promise<string[]> {
  return page.evaluate(() => {
    const out: string[] = [];
    document.querySelectorAll<HTMLElement>('section, article, aside, div, p, ul, ol, dl, li, h1, h2, h3, h4, label').forEach(el => {
      const r = el.getBoundingClientRect(); if (r.width < 4 || r.height < 4) return;
      let hidden = false; for (let p: Element | null = el; p; p = p.parentElement) { if (p.hasAttribute('hidden') || getComputedStyle(p).display === 'none' || getComputedStyle(p).visibility === 'hidden') { hidden = true; break; } }
      if (hidden) return;
      const s = getComputedStyle(el);
      const decorated = ['Top', 'Right', 'Bottom', 'Left'].some(side => parseFloat((s as unknown as Record<string, string>)[`border${side}Width`]) > 0 && (s as unknown as Record<string, string>)[`border${side}Style`] !== 'none') || (s.backgroundColor !== 'rgba(0, 0, 0, 0)' && s.backgroundColor !== 'transparent');
      const isHeading = /^H[1-4]$/.test(el.tagName);
      const empty = !(el.innerText ?? '').trim() && !el.querySelector('img,svg,canvas,input,select,textarea,button,video,iframe,table,hr');
      if (empty && (decorated || isHeading || el.tagName === 'LI')) out.push(`${el.tagName.toLowerCase()}.${(el.className?.toString() ?? '').slice(0, 40)}`);
    });
    return out;
  });
}

/** Same id used twice breaks labels, tooltips and tests. */
export async function duplicateIds(page: Page): Promise<string[]> {
  return page.evaluate(() => {
    const seen = new Map<string, number>(); document.querySelectorAll('[id]').forEach(e => seen.set(e.id, (seen.get(e.id) ?? 0) + 1));
    return [...seen].filter(([, n]) => n > 1).map(([id]) => id);
  });
}

export async function overflowX(page: Page): Promise<boolean> {
  return page.evaluate(() => document.documentElement.scrollWidth > innerWidth);
}
