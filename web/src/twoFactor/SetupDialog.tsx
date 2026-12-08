import { useQueryClient } from '@tanstack/react-query';
import { Check, Copy } from 'lucide-react';
import { useState } from 'react';

import { meQuery } from '../api/auth';
import { ApiError } from '../api/client';
import type { QrCode } from '../api/generated/QrCode';
import type { TwoFactorSetup } from '../api/generated/TwoFactorSetup';
import { confirmTwoFactor, startTwoFactor, twoFactorQuery } from '../api/twoFactor';
import { Button } from '../components/Button';
import { CopyField } from '../components/CopyField';
import { PasswordField, TextField } from '../components/Field';
import { Dialog } from '../components/Dialog';
import { Notice } from '../components/Notice';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { useCopy } from '../lib/useCopy';

type Step =
    { step: 'password' } | { step: 'scan'; setup: TwoFactorSetup } | { step: 'codes'; codes: string[] };

/**
 * Sets two-factor authentication up: the password again, the key to scan or type, a first code
 * from the app, then the recovery codes, shown once. Closed before the code, nothing is on.
 */
export function SetupDialog({ onClose, onDone }: { onClose: () => void; onDone: () => void }) {
    const { t } = useI18n();
    const queryClient = useQueryClient();
    const [state, setState] = useState<Step>({ step: 'password' });
    const [password, setPassword] = useState('');
    const [code, setCode] = useState('');
    const [problem, setProblem] = useState<string | null>(null);
    const [failure, setFailure] = useState<string | null>(null);
    const [pending, setPending] = useState(false);

    const fail = (error: unknown, field: string) => {
        setPending(false);
        if (error instanceof ApiError && error.code === field) {
            setProblem(errorMessage(t, error));
        } else {
            setFailure(errorMessage(t, error));
        }
    };

    if (state.step === 'codes') {
        return (
            <Dialog
                title={t.twoFactorSetup.codesTitle}
                onClose={onDone}
                closeOnBackdrop={false}
                dismissible={false}
                footer={
                    <Button tone="ink" onClick={onDone}>
                        {t.twoFactorSetup.saved}
                    </Button>
                }
            >
                <RecoveryCodesList codes={state.codes} />
            </Dialog>
        );
    }

    if (state.step === 'scan') {
        const confirm = async () => {
            if (code.trim() === '') {
                setProblem(t.validation.required);
                return;
            }
            setPending(true);
            setFailure(null);
            try {
                const { codes } = await confirmTwoFactor(code);
                await queryClient.invalidateQueries({ queryKey: twoFactorQuery.queryKey });
                setPending(false);
                setState({ step: 'codes', codes });
            } catch (error) {
                setCode('');
                fail(error, 'invalid_two_factor_code');
            }
        };
        return (
            <Dialog
                title={t.twoFactorSetup.title}
                onClose={onClose}
                onSubmit={() => void confirm()}
                closeOnBackdrop={false}
                footer={
                    <>
                        <Button tone="ghost" onClick={onClose}>
                            {t.common.cancel}
                        </Button>
                        <Button type="submit" tone="ink" pending={pending}>
                            {t.twoFactorSetup.verify}
                        </Button>
                    </>
                }
            >
                {failure !== null && <Notice tone="danger">{failure}</Notice>}
                <p>{t.twoFactorSetup.scan}</p>
                <QrImage qr={state.setup.qr} label={t.twoFactorSetup.qr} />
                <p className="text-small text-ink-3">{t.twoFactorSetup.manual}</p>
                <CopyField label={t.twoFactorSetup.key} value={spaced(state.setup.secret)} />
                <CodeField
                    label={t.twoFactorSetup.code}
                    hint={t.twoFactorSetup.codeHint}
                    value={code}
                    error={problem}
                    onChange={(value) => {
                        setCode(value);
                        setProblem(null);
                    }}
                />
            </Dialog>
        );
    }

    const begin = async () => {
        if (password === '') {
            setProblem(t.validation.required);
            return;
        }
        setPending(true);
        setFailure(null);
        try {
            const setup = await startTwoFactor(password);
            setPending(false);
            setProblem(null);
            setState({ step: 'scan', setup });
        } catch (error) {
            setPassword('');
            fail(error, 'wrong_password');
        }
    };
    return (
        <Dialog
            title={t.twoFactorSetup.title}
            onClose={onClose}
            onSubmit={() => void begin()}
            closeOnBackdrop={password === ''}
            footer={
                <>
                    <Button tone="ghost" onClick={onClose}>
                        {t.common.cancel}
                    </Button>
                    <Button type="submit" tone="ink" pending={pending}>
                        {t.twoFactorSetup.continue}
                    </Button>
                </>
            }
        >
            {failure !== null && <Notice tone="danger">{failure}</Notice>}
            <p>{t.twoFactorSetup.passwordBody}</p>
            <PasswordField
                label={t.twoFactorSetup.password}
                autoComplete="current-password"
                value={password}
                error={problem}
                onChange={(event) => {
                    setPassword(event.target.value);
                    setProblem(null);
                }}
            />
        </Dialog>
    );
}

/** Once the recovery codes are saved: the account now reads with two-factor authentication on. */
export const refreshAccount = (queryClient: ReturnType<typeof useQueryClient>) =>
    Promise.all([
        queryClient.invalidateQueries({ queryKey: meQuery.queryKey }),
        queryClient.invalidateQueries({ queryKey: twoFactorQuery.queryKey }),
    ]);

/** The key in groups of four, as apps that take it typed show it. */
const spaced = (secret: string) => secret.replace(/(.{4})(?=.)/g, '$1 ');

/** Dark modules on white whatever the theme, with the quiet zone scanners need around them. */
export function QrImage({ qr, label }: { qr: QrCode; label: string }) {
    const quiet = 4;
    const side = qr.size + quiet * 2;
    const svg =
        `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${-quiet} ${-quiet} ${side} ${side}" shape-rendering="crispEdges">` +
        `<rect x="${-quiet}" y="${-quiet}" width="${side}" height="${side}" fill="#fff"/>` +
        `<path d="${qr.path}" fill="#000"/></svg>`;
    return (
        <img
            src={`data:image/svg+xml,${encodeURIComponent(svg)}`}
            alt={label}
            width={192}
            height={192}
            className="size-48 flex-none self-center rounded-control border border-line"
        />
    );
}

/** A code from an authenticator app, or a recovery code: the browser may offer one it received. */
export function CodeField({
    label,
    hint,
    value,
    error,
    onChange,
    inputClassName,
    inputRef,
}: {
    label: string;
    hint?: string;
    value: string;
    error?: string | null;
    onChange: (value: string) => void;
    inputClassName?: string;
    inputRef?: React.Ref<HTMLInputElement>;
}) {
    return (
        <TextField
            ref={inputRef}
            label={label}
            hint={hint}
            name="code"
            autoComplete="one-time-code"
            autoCapitalize="none"
            spellCheck={false}
            maxLength={16}
            inputClassName={inputClassName ?? 'font-mono tracking-[0.12em]'}
            value={value}
            error={error ?? undefined}
            onChange={(event) => onChange(event.target.value)}
        />
    );
}

export function RecoveryCodesList({ codes }: { codes: string[] }) {
    const { t } = useI18n();
    const { state, copy } = useCopy();
    return (
        <>
            <p>{t.twoFactorSetup.codesBody}</p>
            <ul
                aria-label={t.twoFactorSetup.codesLabel}
                className="grid grid-cols-2 gap-x-6 gap-y-1.5 rounded-control border border-line bg-surface-2 px-4 py-3 font-mono text-body text-ink [font-variant-ligatures:none] max-md:gap-x-4"
            >
                {codes.map((code) => (
                    <li key={code} className="select-all">
                        {code}
                    </li>
                ))}
            </ul>
            <Button
                icon={state === 'copied' ? Check : Copy}
                className="self-start"
                onClick={() => void copy(codes.join('\n'))}
            >
                {state === 'copied' ? t.twoFactorSetup.copied : t.twoFactorSetup.copy}
            </Button>
        </>
    );
}
