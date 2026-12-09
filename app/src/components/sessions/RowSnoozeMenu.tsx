import { useEffect, useRef } from 'react';
import { useExit } from '../../hooks/useExit.ts';
import { clockTime } from '../../lib/format.ts';
import { IconButton } from '../ui/IconButton';

const ITEM = 'flex h-8 w-full items-center rounded-field px-2.5 text-left text-ink transition-colors duration-120 ease-settle hover:bg-surface';

interface RowSnoozeMenuProps {
  until: number | null;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onSnooze: (minutes: number) => void;
  onClear: () => void;
}

export function RowSnoozeMenu({ until, open, onOpenChange, onSnooze, onClear }: RowSnoozeMenuProps) {
  const menu = useRef<HTMLSpanElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const items = useRef<HTMLDivElement>(null);
  const shown = useExit(open);

  useEffect(() => {
    if (!open) return;
    items.current?.scrollIntoView({ block: 'nearest' });
    const closeOutside = (event: PointerEvent) => {
      if (!(event.target instanceof Node && menu.current?.contains(event.target))) onOpenChange(false);
    };
    window.addEventListener('pointerdown', closeOutside);
    return () => window.removeEventListener('pointerdown', closeOutside);
  }, [open, onOpenChange]);

  const choose = (action: () => void) => {
    onOpenChange(false);
    trigger.current?.focus();
    action();
  };

  return (
    <span
      ref={menu}
      className="relative"
      onKeyDown={(event) => {
        if (!open) return;
        if (event.key === 'Escape') {
          event.stopPropagation();
          onOpenChange(false);
          trigger.current?.focus();
        } else if (event.key === 'Tab') {
          onOpenChange(false);
        } else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
          event.preventDefault();
          const buttons = [...(items.current?.querySelectorAll('button') ?? [])];
          const step = event.key === 'ArrowDown' ? 1 : -1;
          const index = buttons.findIndex((button) => button === document.activeElement);
          buttons[index < 0 ? (step > 0 ? 0 : buttons.length - 1) : (index + step + buttons.length) % buttons.length]?.focus();
        }
      }}
    >
      <IconButton
        ref={trigger}
        icon={until === null ? 'bell' : 'bell-off'}
        title={until === null ? 'Snooze this session' : `Snoozed until ${clockTime(until)}`}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => onOpenChange(!open)}
        iconClassName={until === null ? '' : 'text-wip'}
      />
      {shown.mounted && (
        <div
          ref={items}
          role="menu"
          aria-label="Snooze this session"
          className={`absolute top-full right-0 z-30 mt-1 w-52 origin-top-right rounded-popover border border-line bg-raised p-1.5 text-secondary shadow-popover ${shown.leaving ? 'pointer-events-none animate-dismiss' : 'animate-appear'}`}
        >
          {[5, 15, 60].map((minutes) => (
            <button key={minutes} type="button" role="menuitem" onClick={() => choose(() => onSnooze(minutes))} className={ITEM}>
              Snooze for {minutes === 60 ? '1 hour' : `${minutes} minutes`}
            </button>
          ))}
          {until !== null && (
            <button type="button" role="menuitem" onClick={() => choose(onClear)} className={`${ITEM} mt-1 border-t border-line-soft`}>
              Clear snooze ({clockTime(until)})
            </button>
          )}
        </div>
      )}
    </span>
  );
}
