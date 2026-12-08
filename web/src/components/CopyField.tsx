import { Check, Copy } from 'lucide-react';
import { useId, useRef } from 'react';

import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { useCopy } from '../lib/useCopy';
import { Button } from './Button';
import { inputClass } from './Field';

/**
 * A value to copy, such as a secret shown once: readable, selectable, and copied in one click where
 * the browser allows it. Without its own `label`, the field takes the `id` a row's label points at.
 * `wrapped` shows a long value, such as a command, on as many lines as it takes.
 */
export function CopyField({
    label,
    value,
    id: given,
    wrapped = false,
}: {
    label?: string;
    value: string;
    id?: string;
    wrapped?: boolean;
}) {
    const { t } = useI18n();
    const own = useId();
    const id = given ?? own;
    const field = useRef<HTMLInputElement | HTMLTextAreaElement | null>(null);
    const { state, copy } = useCopy({ kept: true });
    const keep = (node: HTMLInputElement | HTMLTextAreaElement | null) => {
        field.current = node;
    };
    const shared = {
        id,
        readOnly: true,
        value,
        spellCheck: false,
        onFocus: (event: { currentTarget: HTMLInputElement | HTMLTextAreaElement }) =>
            event.currentTarget.select(),
    };

    return (
        <div className="flex flex-col gap-1.5">
            {label !== undefined && (
                <label htmlFor={id} className="text-ui font-medium text-ink">
                    {label}
                </label>
            )}
            <div className={cn('flex gap-2', wrapped && 'flex-col items-start')}>
                {wrapped ? (
                    <textarea
                        {...shared}
                        ref={keep}
                        rows={3}
                        className={cn(
                            inputClass,
                            'h-auto resize-none py-2 font-mono text-ui leading-relaxed [field-sizing:content] [font-variant-ligatures:none] [overflow-wrap:anywhere] max-md:h-auto',
                        )}
                    />
                ) : (
                    <input
                        {...shared}
                        ref={keep}
                        className={cn(inputClass, 'min-w-0 font-mono text-ui [font-variant-ligatures:none]')}
                    />
                )}
                <Button
                    icon={state === 'copied' ? Check : Copy}
                    onClick={async () => {
                        // Where the browser refuses, the value is selected instead.
                        if (!(await copy(value))) {
                            field.current?.select();
                        }
                    }}
                >
                    {state === 'copied' ? t.common.copied : t.common.copy}
                </Button>
            </div>
            {state === 'blocked' && (
                <output className="block text-small text-ink-3">{t.common.copyBlocked}</output>
            )}
        </div>
    );
}
