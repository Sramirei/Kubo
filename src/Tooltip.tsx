import { cloneElement, useEffect, useId, useLayoutEffect, useRef, useState } from 'react';
import type { ReactElement } from 'react';
import { createPortal } from 'react-dom';

type TriggerProps = { 'aria-describedby'?: string; disabled?: boolean };

export function Tooltip({ content, children, placement = 'bottom', className = '', as = 'span' }: {
  content: string;
  children: ReactElement<TriggerProps>;
  placement?: 'bottom' | 'right';
  className?: string;
  as?: 'span' | 'summary';
}) {
  const id = useId();
  const trigger = useRef<HTMLSpanElement>(null);
  const popup = useRef<HTMLSpanElement>(null);
  const closeTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const [open, setOpen] = useState(false);
  const [position, setPosition] = useState({ left: 0, top: 0 });

  function show() {
    clearTimeout(closeTimer.current);
    window.dispatchEvent(new CustomEvent('kubo:tooltip-open', { detail: id }));
    setOpen(true);
  }
  function hide() {
    clearTimeout(closeTimer.current);
    closeTimer.current = setTimeout(() => setOpen(false), 120);
  }

  useLayoutEffect(() => {
    if (!open || !trigger.current || !popup.current) return;
    const anchor = trigger.current.getBoundingClientRect();
    const tip = popup.current.getBoundingClientRect();
    let left = placement === 'right' ? anchor.right + 8 : anchor.left + (anchor.width - tip.width) / 2;
    let top = placement === 'right' ? anchor.top + (anchor.height - tip.height) / 2 : anchor.bottom + 8;
    if (top + tip.height > window.innerHeight - 8) top = anchor.top - tip.height - 8;
    left = Math.max(8, Math.min(left, window.innerWidth - tip.width - 8));
    top = Math.max(8, Math.min(top, window.innerHeight - tip.height - 8));
    setPosition({ left, top });
  }, [open, placement, content]);

  useEffect(() => {
    if (!open) return;
    const dismiss = () => { clearTimeout(closeTimer.current); setOpen(false); };
    const onKey = (event: KeyboardEvent) => { if (event.key === 'Escape') dismiss(); };
    const onOtherTooltip = (event: Event) => { if ((event as CustomEvent<string>).detail !== id) dismiss(); };
    window.addEventListener('keydown', onKey);
    window.addEventListener('kubo:tooltip-open', onOtherTooltip);
    window.addEventListener('resize', dismiss);
    window.addEventListener('scroll', dismiss, true);
    return () => {
      window.removeEventListener('keydown', onKey);
      window.removeEventListener('kubo:tooltip-open', onOtherTooltip);
      window.removeEventListener('resize', dismiss);
      window.removeEventListener('scroll', dismiss, true);
    };
  }, [open, id]);
  useEffect(() => () => clearTimeout(closeTimer.current), []);

  const Trigger = as;
  return <Trigger ref={trigger} className={`tooltip-trigger ${as === 'summary' ? 'tooltip-summary' : ''} ${className}`}
    tabIndex={children.props.disabled ? 0 : undefined}
    aria-describedby={(children.props.disabled || as === 'summary') && open ? id : undefined}
    onMouseEnter={show} onMouseLeave={hide} onFocus={show} onBlur={hide}
    onClick={() => setOpen(false)}>
    {cloneElement(children, { 'aria-describedby': [children.props['aria-describedby'], open ? id : undefined].filter(Boolean).join(' ') || undefined })}
    {open && createPortal(<span ref={popup} id={id} role="tooltip" className="tooltip" style={position}
      onMouseEnter={show} onMouseLeave={hide}>{content}</span>, document.body)}
  </Trigger>;
}
