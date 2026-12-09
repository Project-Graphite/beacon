import type { ReactNode } from 'react';

export function EmptyState({ title, detail, children }: { title: string; detail: string; children?: ReactNode }) {
  return (
    <div className="flex animate-appear flex-col items-center justify-center gap-1 px-6 py-10 text-center">
      <p className="font-medium text-ink">{title}</p>
      <p className="text-secondary text-muted">{detail}</p>
      {children && <div className="mt-2">{children}</div>}
    </div>
  );
}
