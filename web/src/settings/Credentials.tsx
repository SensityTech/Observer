import { KeyRound } from 'lucide-react';

import { Button } from '../components/Button';
import { Chip } from '../components/Chip';
import { inputClass } from '../components/Field';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';

type FieldProps = {
    id: string;
    about: string;
    error: string | null;
};

/** A field of an outside service's settings, such as an id or an address, with its error under it. */
export function CredentialText({
    id,
    about,
    value,
    onChange,
    error,
    mono = false,
}: FieldProps & { value: string; onChange: (value: string) => void; mono?: boolean }) {
    return (
        <>
            <input
                id={id}
                className={cn(inputClass, mono && 'font-mono text-ui', error !== null && 'border-danger')}
                aria-describedby={error !== null ? `${about} ${id}-error` : about}
                aria-invalid={error !== null || undefined}
                autoComplete="off"
                spellCheck={false}
                value={value}
                onChange={(event) => onChange(event.target.value)}
            />
            {error !== null && (
                <p id={`${id}-error`} className="text-meta text-danger-ink">
                    {error}
                </p>
            )}
        </>
    );
}

/**
 * A secret Observer keeps: said saved, and replaced only when the owner types a new one. `null`
 * keeps the stored one; a string replaces it.
 */
export function CredentialSecret({
    id,
    about,
    name,
    value,
    onChange,
    error,
}: FieldProps & { name: string; value: string | null; onChange: (value: string | null) => void }) {
    const { t } = useI18n();
    const words = t.settings.secret;
    if (value === null) {
        return (
            <div className="flex flex-wrap items-center gap-2">
                <Chip icon={KeyRound}>{words.saved}</Chip>
                <Button
                    id={id}
                    size="sm"
                    aria-label={words.replaceThe(name)}
                    aria-describedby={about}
                    onClick={() => onChange('')}
                >
                    {words.replace}
                </Button>
            </div>
        );
    }
    return (
        <>
            <input
                id={id}
                type="password"
                className={cn(inputClass, 'font-mono text-ui', error !== null && 'border-danger')}
                aria-describedby={error !== null ? `${about} ${id}-error` : about}
                aria-invalid={error !== null || undefined}
                autoComplete="new-password"
                spellCheck={false}
                value={value}
                onChange={(event) => onChange(event.target.value)}
            />
            {error !== null && (
                <p id={`${id}-error`} className="text-meta text-danger-ink">
                    {error}
                </p>
            )}
        </>
    );
}
