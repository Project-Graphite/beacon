import { useId, type ReactNode } from 'react';
import { Collapse } from '../ui/Collapse';
import { Icon } from '../ui/Icon';

interface FoldedGroupProps {
  motionId: string;
  label: string;
  open: boolean;
  onToggle: () => void;
  action?: ReactNode;
  children: ReactNode;
}

export function FoldedGroup({ motionId, label, open, onToggle, action, children }: FoldedGroupProps) {
  const body = useId();
  return (
    <li data-motion={motionId}>
      <div className="relative">
        <button
          type="button"
          aria-expanded={open}
          aria-controls={body}
          onClick={onToggle}
          className="flex h-10 w-full items-center gap-2 px-4 text-secondary text-faint transition-colors duration-120 ease-settle -outline-offset-2 hover:bg-surface hover:text-muted"
        >
          <Icon name="chevron" className={`size-3 transition-transform duration-160 ease-settle ${open ? 'rotate-90' : ''}`} />
          {label}
        </button>
        {action && <span className="absolute inset-y-0 right-4 flex items-center">{action}</span>}
      </div>
      <Collapse id={body} open={open}>
        <ul className="session-list border-t border-line-soft">{children}</ul>
      </Collapse>
    </li>
  );
}
