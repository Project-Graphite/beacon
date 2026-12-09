import { useEffect, useRef, useState, type MouseEvent } from 'react';
import { snooze, unsnooze } from '../../beacon';
import { useExit } from '../../hooks/useExit.ts';
import { clockTime } from '../../lib/format.ts';
import { Icon } from '../ui/Icon';
import { OutlineButton } from '../ui/OutlineButton';

const ITEM = 'flex h-8 w-full items-center rounded-field px-2.5 text-left text-ink transition-colors duration-120 ease-settle hover:bg-surface';

interface SnoozeMenuProps {
  snoozedUntil: number | null;
  soundsEnabled: boolean;
  onToggleSounds: () => void;
  run: (action: Promise<unknown>) => void;
}

export function SnoozeMenu({ snoozedUntil, soundsEnabled, onToggleSounds, run }: SnoozeMenuProps) {
  const [open, setOpen] = useState(false);
  const menu = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const items = useRef<HTMLDivElement>(null);
  const shown = useExit(open);

  useEffect(() => {
    if (!open) return;
    const closeOutside = (event: PointerEvent) => {
      if (!(event.target instanceof Node && menu.current?.contains(event.target))) setOpen(false);
    };
    window.addEventListener('pointerdown', closeOutside);
    return () => window.removeEventListener('pointerdown', closeOutside);
  }, [open]);

  const choose = (event: MouseEvent, action: Promise<unknown>) => {
    setOpen(false);
    if (event.detail === 0) trigger.current?.focus();
    run(action);
  };

  return (
    <div
      ref={menu}
      className="relative"
      onKeyDown={(event) => {
        if (event.key === 'Escape' && open) {
          event.stopPropagation();
          setOpen(false);
          trigger.current?.focus();
        } else if (event.key === 'Tab' && open) {
          setOpen(false);
        } else if ((event.key === 'ArrowDown' || event.key === 'ArrowUp') && open) {
          event.preventDefault();
          const buttons = [...(items.current?.querySelectorAll('button') ?? [])];
          const step = event.key === 'ArrowDown' ? 1 : -1;
          const index = buttons.findIndex((button) => button === document.activeElement);
          buttons[index < 0 ? (step > 0 ? 0 : buttons.length - 1) : (index + step + buttons.length) % buttons.length]?.focus();
        }
      }}
    >
      <button
        ref={trigger}
        type="button"
        aria-label="Snooze and sounds"
        title={snoozedUntil === null ? 'Snooze and sounds' : `Snoozed until ${clockTime(snoozedUntil)}`}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        className={`press grid size-7 place-items-center rounded-field hover:bg-surface hover:text-ink ${snoozedUntil === null ? 'text-muted' : 'text-ink'}`}
      >
        <Icon name={snoozedUntil === null ? 'bell' : 'bell-off'} />
      </button>
      {shown.mounted && (
        <div
          ref={items}
          role="menu"
          aria-label="Snooze and sounds"
          className={`absolute top-full right-0 z-20 mt-1.5 w-60 origin-top-right rounded-popover border border-line bg-raised p-1.5 text-secondary shadow-popover ${shown.leaving ? 'pointer-events-none animate-dismiss' : 'animate-appear'}`}
        >
          {[5, 15, 60].map((minutes) => (
            <button key={minutes} type="button" role="menuitem" onClick={(event) => choose(event, snooze(null, minutes))} className={ITEM}>
              Snooze for {minutes === 60 ? '1 hour' : `${minutes} minutes`}
            </button>
          ))}
          {snoozedUntil !== null && (
            <div className="mt-1.5 flex items-center justify-between gap-2 border-t border-line-soft px-2.5 pt-2 pb-1">
              <span className="text-muted">Snoozed until {clockTime(snoozedUntil)}</span>
              <OutlineButton role="menuitem" onClick={(event) => choose(event, unsnooze(null))}>
                End snooze
              </OutlineButton>
            </div>
          )}
          <div className="mt-1.5 border-t border-line-soft pt-1.5">
            <button
              type="button"
              role="menuitemcheckbox"
              aria-checked={soundsEnabled}
              onClick={onToggleSounds}
              className={`${ITEM} justify-between`}
            >
              Sounds
              {soundsEnabled && <Icon name="check" className="size-3.5 text-ink" />}
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
