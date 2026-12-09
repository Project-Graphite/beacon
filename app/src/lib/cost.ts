import type { Session } from '../beacon';
import { PROVIDER_LABELS } from './sessions.ts';

export interface CostLine {
  label: string;
  cost: number;
}

export interface CostSummary {
  total: number;
  lines: CostLine[];
}

export const formatCost = (usd: number) => (usd > 0 && usd < 0.01 ? '<$0.01' : `$${usd.toFixed(2)}`);

export function dayCost(sessions: Session[], now: number): CostSummary | null {
  const dayStart = new Date(now).setHours(0, 0, 0, 0);
  const byLabel = new Map<string, number>();
  for (const { usage, project, provider } of sessions) {
    if (!usage || usage.reported_cost_usd === null || usage.updated_ms < dayStart) continue;
    const label = `${project ?? 'No project'} · ${provider === 'external' ? 'External agent' : PROVIDER_LABELS[provider]}`;
    byLabel.set(label, (byLabel.get(label) ?? 0) + usage.reported_cost_usd);
  }
  const lines = [...byLabel].map(([label, cost]) => ({ label, cost })).sort((a, b) => b.cost - a.cost || a.label.localeCompare(b.label));
  return lines.length === 0 ? null : { total: lines.reduce((sum, line) => sum + line.cost, 0), lines };
}

export const costTitle = ({ total, lines }: CostSummary) =>
  [`Reported cost today: ${formatCost(total)}`, ...lines.map(({ label, cost }) => `${label}  ${formatCost(cost)}`)].join('\n');
