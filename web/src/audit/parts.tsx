import { useQuery } from '@tanstack/react-query';
import { useNavigate } from '@tanstack/react-router';
import { ChevronDown } from 'lucide-react';
import { useId, type ReactNode } from 'react';

import { nodesQuery } from '../api/nodes';
import { inputClass } from '../components/Field';
import { Segmented } from '../components/Segmented';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';

export const OUTCOME_TONE = { success: 'success', failure: 'danger', denied: 'warning' } as const;

export function FilterField({
    label,
    className,
    children,
}: {
    label: string;
    className?: string;
    children: (id: string) => ReactNode;
}) {
    const id = useId();
    return (
        <div className={cn('flex min-w-0 flex-col gap-1.5', className)}>
            <label htmlFor={id} className="text-ui font-medium text-ink">
                {label}
            </label>
            {children(id)}
        </div>
    );
}

export function Select({
    id,
    value,
    options,
    onChange,
}: {
    id: string;
    value: string;
    options: [string, string][];
    onChange: (value: string) => void;
}) {
    return (
        <div className="relative">
            <select
                id={id}
                className={cn(inputClass, 'appearance-none pr-9')}
                value={value}
                onChange={(event) => onChange(event.target.value)}
            >
                {options.map(([option, label]) => (
                    <option key={option} value={option}>
                        {label}
                    </option>
                ))}
            </select>
            <ChevronDown
                size={16}
                strokeWidth={1.5}
                className="pointer-events-none absolute top-1/2 right-3 -translate-y-1/2 text-ink-3"
                aria-hidden="true"
            />
        </div>
    );
}

const SOURCES = ['here', 'nodes'] as const;

/** This Observer's audit log or its nodes', shown only where the hub runs. */
export function AuditSources({ shown }: { shown: Source }) {
    const hub = useQuery(nodesQuery).data;
    return hub === null || hub === undefined ? null : <SourceSwitch shown={shown} />;
}

type Source = (typeof SOURCES)[number];

function SourceSwitch({ shown }: { shown: Source }) {
    const { t } = useI18n();
    const navigate = useNavigate();
    return (
        <Segmented
            label={t.audit.logOfLabel}
            choices={SOURCES}
            value={shown}
            words={t.audit.logOf}
            onChange={(source) => void navigate({ to: source === 'nodes' ? '/audit/nodes' : '/audit' })}
        />
    );
}
