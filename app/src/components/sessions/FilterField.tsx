import { useEffect, useRef, type KeyboardEvent } from 'react';
import { Collapse } from '../ui/Collapse';
import { Icon } from '../ui/Icon';
import { IconButton } from '../ui/IconButton';

export const FILTER_ID = 'session-filter';

interface FilterFieldProps {
  open: boolean;
  query: string;
  matches: number;
  onChange: (query: string) => void;
  onClose: () => void;
  onMove: (step: 1 | -1) => void;
  onSubmit: () => void;
}

function Field({ query, matches, onChange, onClose, onMove, onSubmit }: Omit<FilterFieldProps, 'open'>) {
  const input = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const field = input.current;
    field?.focus({ preventScroll: true });
    field?.setSelectionRange(field.value.length, field.value.length);
  }, []);

  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === 'Escape') {
      event.stopPropagation();
      onClose();
    } else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      onMove(event.key === 'ArrowDown' ? 1 : -1);
    } else if (event.key === 'Enter') {
      event.preventDefault();
      onSubmit();
    }
  };

  return (
    <div className="flex h-10 items-center gap-2 border-b border-line-soft bg-paper pr-2 pl-4">
      <Icon name="search" className="size-4 shrink-0 text-faint" />
      <input
        ref={input}
        id={FILTER_ID}
        type="text"
        role="searchbox"
        value={query}
        placeholder="Filter sessions"
        aria-label="Filter sessions"
        autoComplete="off"
        spellCheck={false}
        onChange={(event) => onChange(event.target.value)}
        onKeyDown={onKeyDown}
        className="min-w-0 flex-1 bg-transparent text-body text-ink outline-none placeholder:text-faint"
      />
      {query.trim() !== '' && (
        <span role="status" className="shrink-0 text-micro text-faint tabular-nums">
          {matches === 1 ? '1 match' : `${matches} matches`}
        </span>
      )}
      <IconButton icon="cross" title="Clear filter (Esc)" onClick={onClose} />
    </div>
  );
}

export function FilterField({ open, ...props }: FilterFieldProps) {
  return (
    <div className="sticky top-0 z-20 bg-paper">
      <Collapse open={open}>
        <Field {...props} />
      </Collapse>
    </div>
  );
}
