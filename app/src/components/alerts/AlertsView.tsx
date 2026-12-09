import type { AlertEntry } from '../../beacon';
import { alertKey, alertTarget, alertTime, alertTone } from '../../lib/alerts.ts';
import { TONE_CLASSES } from '../../lib/sessions.ts';
import { EmptyState } from '../ui/EmptyState';
import { TextButton } from '../ui/TextButton';

interface AlertsViewProps {
  alerts: AlertEntry[] | null;
  known: ReadonlySet<string>;
  now: number;
  onOpen: (sessionId: string) => void;
  onClear: () => void;
}

export function AlertsView({ alerts, known, now, onOpen, onClear }: AlertsViewProps) {
  if (alerts === null) return <p className="animate-appear px-4 py-6 text-center text-secondary text-muted">Loading alerts</p>;
  if (alerts.length === 0) return <EmptyState title="No alerts yet" detail="Sessions that need you, finish or fail appear here." />;
  return (
    <section aria-label="Recent alerts">
      <div className="flex min-h-9 items-center justify-between border-b border-line-soft px-4">
        <h2 className="font-medium text-ink">Recent alerts</h2>
        <TextButton onClick={onClear}>Clear</TextButton>
      </div>
      <ul>
        {alerts.map((alert) => {
          const target = alertTarget(alert, known);
          const Row = target ? 'button' : 'div';
          return (
            <li key={alertKey(alert)} className="animate-appear border-t border-line-soft first:border-t-0">
              <Row
                type={target ? 'button' : undefined}
                onClick={target ? () => onOpen(target) : undefined}
                className={`flex min-h-12 w-full items-center gap-3 px-4 py-2 text-left transition-colors duration-150 ease-settle -outline-offset-2 ${target ? 'press hover:bg-surface' : 'opacity-60'}`}
              >
                <span aria-hidden="true" className={`size-2 shrink-0 rounded-full bg-current ${TONE_CLASSES[alertTone(alert.kind)]}`} />
                <span className="min-w-0 flex-1">
                  <span className="flex items-baseline gap-1.5">
                    <span className="min-w-0 truncate font-medium text-ink">{alert.session}</span>
                    <span className={`shrink-0 text-secondary ${TONE_CLASSES[alertTone(alert.kind)]}`}>{alert.what}</span>
                  </span>
                  {alert.detail && <span className="block truncate text-secondary text-muted">{alert.detail}</span>}
                </span>
                <time dateTime={new Date(alert.t_ms).toISOString()} className="shrink-0 text-micro text-faint tabular-nums">
                  {alertTime(alert, now)}
                </time>
              </Row>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
