import { useContext, useLayoutEffect, useRef, type ReactNode } from 'react';
import { PanelFit } from '../hooks/usePanelHeight.ts';

export function Collapse({ id, open, children }: { id?: string; open: boolean; children: ReactNode }) {
  const fit = useContext(PanelFit);
  const frame = useRef<HTMLDivElement>(null);
  const inner = useRef<HTMLDivElement>(null);

  useLayoutEffect(() => {
    if (open && frame.current && inner.current) {
      const remaining = inner.current.offsetHeight - frame.current.offsetHeight;
      if (remaining > 0) void fit(remaining);
    }
  }, [open, fit]);

  return (
    <div
      id={id}
      ref={frame}
      inert={!open}
      className={`grid transition-[grid-template-rows] duration-160 ease-settle ${open ? 'grid-rows-[1fr]' : 'grid-rows-[0fr]'}`}
    >
      <div className="min-h-0 overflow-hidden">
        <div ref={inner}>{children}</div>
      </div>
    </div>
  );
}
