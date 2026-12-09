import { useContext, useId, useLayoutEffect, useState, type ReactNode } from 'react';
import { PanelFit } from '../../hooks/usePanelHeight.ts';
import { clampLines } from '../../lib/lines.ts';

export function LineClamp<T>({ lines, children }: { lines: T[]; children: (shown: T[]) => ReactNode }) {
  const fit = useContext(PanelFit);
  const body = useId();
  const [expanded, setExpanded] = useState(false);
  const preview = clampLines(lines, false);

  useLayoutEffect(() => {
    if (expanded) void fit();
  }, [expanded, fit]);

  return (
    <div className="flow-root">
      <div id={body}>{children(expanded ? lines : preview)}</div>
      {preview.length < lines.length && (
        <button
          type="button"
          aria-expanded={expanded}
          aria-controls={body}
          className="press mt-1 min-h-7 rounded-field text-secondary text-muted hover:text-ink"
          onClick={() => setExpanded((open) => !open)}
        >
          {expanded ? 'Show fewer lines' : `Show all (${lines.length} lines)`}
        </button>
      )}
    </div>
  );
}
