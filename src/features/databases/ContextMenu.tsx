import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import type { MouseEvent as ReactMouseEvent } from 'react';
export interface MenuItem { label: string; action(): void; disabled?: boolean; danger?: boolean }
interface MenuState { label: string; items: MenuItem[]; x: number; y: number; trigger: HTMLElement }
export function useContextMenu() {
  const [menu, setMenu] = useState<MenuState | null>(null);
  function open(event: ReactMouseEvent<HTMLElement>, label: string, items: MenuItem[], pointer = false) {
    event.preventDefault(); event.stopPropagation();
    const rect = event.currentTarget.getBoundingClientRect();
    setMenu({ label, items, x: pointer && (event.clientX || event.clientY) ? event.clientX : rect.left, y: pointer && (event.clientX || event.clientY) ? event.clientY : rect.bottom + 4, trigger: event.currentTarget.tabIndex >= 0 ? event.currentTarget : event.currentTarget.querySelector<HTMLButtonElement>('button') ?? event.currentTarget });
  }
  return { open, popup: menu ? <ContextMenu menu={menu} onClose={() => setMenu(null)} /> : null };
}
function ContextMenu({ menu, onClose }: { menu: MenuState; onClose(): void }) {
  const ref = useRef<HTMLDivElement>(null);
  const [position, setPosition] = useState({ left: menu.x, top: menu.y });
  useLayoutEffect(() => {
    window.dispatchEvent(new CustomEvent('kubo:tooltip-open', { detail: 'context-menu' }));
    const node = ref.current;
    if (!node) return;
    const rect = node.getBoundingClientRect();
    setPosition({ left: Math.max(8, Math.min(menu.x, window.innerWidth - rect.width - 8)), top: Math.max(8, Math.min(menu.y, window.innerHeight - rect.height - 8)) });
    (node.querySelector<HTMLButtonElement>('button:not(:disabled)') ?? node).focus();
  }, [menu]);
  useEffect(() => {
    function dismiss(event: Event) { if (!ref.current?.contains(event.target as Node)) onClose(); }
    document.addEventListener('pointerdown', dismiss, true);
    window.addEventListener('resize', onClose);
    return () => { document.removeEventListener('pointerdown', dismiss, true); window.removeEventListener('resize', onClose); };
  }, [onClose]);
  function close() { onClose(); if (menu.trigger.isConnected) menu.trigger.focus(); }
  return createPortal(<div ref={ref} role="menu" tabIndex={-1} aria-label={menu.label} className="db-context-menu" style={position} onContextMenu={event => event.preventDefault()} onKeyDown={event => {
    const buttons = Array.from(ref.current?.querySelectorAll<HTMLButtonElement>('button:not(:disabled)') ?? []);
    const index = buttons.indexOf(document.activeElement as HTMLButtonElement);
    if (event.key === 'Escape' || event.key === 'Tab') { if (event.key === 'Escape') event.preventDefault(); close(); }
    if (['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) {
      event.preventDefault();
      const next = event.key === 'Home' ? 0 : event.key === 'End' ? buttons.length - 1 : (index + (event.key === 'ArrowDown' ? 1 : -1) + buttons.length) % buttons.length;
      buttons[next]?.focus();
    }
  }}>{menu.items.map(item => <button key={item.label} role="menuitem" type="button" tabIndex={-1} disabled={item.disabled} className={item.danger ? 'danger' : ''} onClick={() => { close(); item.action(); }}>{item.label}</button>)}</div>, document.body);
}
