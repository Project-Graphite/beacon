import { useEffect, useState } from 'react';
import { ringFraction, usageLevel, type UsageLevel } from '../../lib/account.ts';

const RADIUS = 5.5;
const CIRCUMFERENCE = 2 * Math.PI * RADIUS;

const LEVEL_CLASSES: Record<UsageLevel, string> = {
  normal: 'text-muted',
  warning: 'text-wip',
  critical: 'animate-pulse text-danger',
};

export function UsageRing({ percent }: { percent: number }) {
  const [drawn, setDrawn] = useState(false);
  useEffect(() => {
    const frame = requestAnimationFrame(() => setDrawn(true));
    return () => cancelAnimationFrame(frame);
  }, []);
  return (
    <svg
      aria-hidden="true"
      viewBox="0 0 14 14"
      className={`size-3.5 shrink-0 -rotate-90 transition-colors duration-300 ease-settle ${LEVEL_CLASSES[usageLevel(percent)]}`}
    >
      <circle cx="7" cy="7" r={RADIUS} fill="none" stroke="currentColor" strokeOpacity="0.25" strokeWidth="2" />
      <circle
        cx="7"
        cy="7"
        r={RADIUS}
        fill="none"
        stroke="currentColor"
        strokeWidth="2"
        strokeLinecap="round"
        strokeDasharray={CIRCUMFERENCE}
        strokeDashoffset={CIRCUMFERENCE * (1 - (drawn ? ringFraction(percent) : 0))}
        className="transition-[stroke-dashoffset] duration-700 ease-settle"
      />
    </svg>
  );
}
