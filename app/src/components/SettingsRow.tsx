import { useId, type ReactNode } from 'react';

export const FIELD =
  'h-7 rounded-field border border-line bg-raised px-2.5 text-secondary text-ink shadow-card transition-colors duration-150 ease-settle placeholder:text-faint disabled:opacity-45';

export interface Field {
  id: string;
  labelId: string;
  helpId: string | undefined;
}

interface SettingsRowProps {
  label: string;
  help?: string;
  disabled?: boolean;
  children: (field: Field) => ReactNode;
}

export function SettingsRow({ label, help, disabled, children }: SettingsRowProps) {
  const id = useId();
  const field = { id, labelId: `${id}label`, helpId: help && `${id}help` };
  return (
    <div title={help} className={`flex min-h-10 items-center justify-between gap-3 px-4 py-1.5 ${disabled ? 'opacity-50' : ''}`}>
      <label id={field.labelId} htmlFor={id} className="min-w-0 text-ink">
        {label}
      </label>
      {help && (
        <span id={field.helpId} hidden>
          {help}
        </span>
      )}
      {children(field)}
    </div>
  );
}
