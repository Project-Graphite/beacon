import { useId } from 'react';
import type { Session, SessionDetail } from '../../beacon';
import { formatTokens } from '../../lib/format.ts';
import { textLines } from '../../lib/lines.ts';
import { Collapse } from '../ui/Collapse';
import { Icon } from '../ui/Icon';
import { LineClamp } from '../ui/LineClamp';
import { Markdown } from '../ui/Markdown';
import { TextButton } from '../ui/TextButton';

interface SessionDetailsProps {
  session: Session;
  detail: SessionDetail | null;
  open: boolean;
  onToggle: () => void;
}

export function SessionDetails({ session, detail, open, onToggle }: SessionDetailsProps) {
  const body = useId();
  const usage = session.usage;
  if (!detail?.last_message && usage?.status !== 'ok' && usage?.status !== 'unrecognized') return null;
  return (
    <section>
      <TextButton aria-expanded={open} aria-controls={body} onClick={onToggle}>
        <Icon name="chevron" className={`mr-1.5 size-3 transition-transform duration-160 ease-settle ${open ? 'rotate-90' : ''}`} />
        More
      </TextButton>
      <Collapse id={body} open={open}>
        <div className="space-y-4 pt-2.5">
          {detail?.last_message && (
            <div>
              <h3 className="mb-1.5 text-micro font-medium text-faint">Last message</h3>
              <LineClamp lines={textLines(detail.last_message)}>
                {(shown) => <Markdown source={shown.join('\n')} />}
              </LineClamp>
            </div>
          )}
          {usage?.status === 'ok' && (
            <div>
              <h3 className="mb-1.5 text-micro font-medium text-faint">Usage</h3>
              <dl className="grid grid-cols-2 gap-x-6 gap-y-0.5 text-secondary">
                {(
                  [
                    ['Input', usage.input_tokens],
                    ['Output', usage.output_tokens],
                    ['Cache write', usage.cache_creation_tokens],
                    ['Cache read', usage.cache_read_tokens],
                    ['Subagent', usage.subagent_tokens],
                    ['Context', usage.context_tokens],
                  ] as const
                ).map(([label, count]) => (
                  <div key={label} className="flex justify-between gap-2">
                    <dt className="text-muted">{label}</dt>
                    <dd className="text-ink tabular-nums">{formatTokens(count)}</dd>
                  </div>
                ))}
              </dl>
              {usage.reported_cost_usd !== null && (
                <p className="mt-1.5 text-micro text-muted">
                  Reported cost: ${usage.reported_cost_usd.toFixed(2)} (list price, from Claude Code)
                </p>
              )}
            </div>
          )}
          {usage?.status === 'unrecognized' && (
            <p className="text-micro text-muted">Usage unavailable: transcript format not recognised</p>
          )}
        </div>
      </Collapse>
    </section>
  );
}
