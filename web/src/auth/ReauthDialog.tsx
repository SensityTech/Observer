import { useQuery } from '@tanstack/react-query';
import { useEffect, useRef, useState } from 'react';

import { meQuery } from '../api/auth';
import { ApiError, configureSession, send } from '../api/client';
import { forgetDiscordReturn, readDiscordReturn, startDiscordReauth } from '../api/discord';
import { DiscordMark } from '../components/DiscordMark';
import { Notice } from '../components/Notice';
import { Button } from '../components/Button';
import { Dialog } from '../components/Dialog';
import { PasswordField } from '../components/Field';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { holdsUnsaved } from '../lib/leaving';
import { CodeField } from '../twoFactor/SetupDialog';

/**
 * Asks for the password when the API wants a recent one, then lets the refused request go again.
 * Requests refused at the same time share one prompt.
 */
export function ReauthDialog() {
    const [open, setOpen] = useState(false);
    const me = useQuery(meQuery);
    // Back from a confirmation Discord refused: the page says why, once. The sign-in page reads its own.
    const [refusal, setRefusal] = useState(() => {
        const back = window.location.pathname === '/login' ? null : readDiscordReturn();
        return back !== null && 'code' in back ? new ApiError(0, back.code, back.params) : null;
    });
    useEffect(() => {
        if (window.location.pathname !== '/login') {
            forgetDiscordReturn();
        }
    }, []);
    const prompt = useRef<{ answer: Promise<boolean>; resolve: (confirmed: boolean) => void } | null>(null);

    useEffect(() => {
        configureSession({
            reauthenticate: () => {
                if (prompt.current === null) {
                    let settle: ((confirmed: boolean) => void) | undefined;
                    const answer = new Promise<boolean>((done) => {
                        settle = done;
                    });
                    prompt.current = { answer, resolve: (confirmed) => settle?.(confirmed) };
                    setOpen(true);
                }
                return prompt.current.answer;
            },
        });
        return () => configureSession({ reauthenticate: async () => false });
    }, []);

    const finish = (confirmed: boolean) => {
        prompt.current?.resolve(confirmed);
        prompt.current = null;
        setOpen(false);
    };

    if (refusal !== null) {
        return <DiscordRefusal error={refusal} onClose={() => setRefusal(null)} />;
    }
    if (!open) {
        return null;
    }
    return me.data?.discord === true ? (
        <DiscordForm onDone={finish} />
    ) : (
        <ReauthForm twoFactor={me.data?.twoFactor === true} onDone={finish} />
    );
}

/** A Discord account has no password: it confirms who it is at Discord, and comes back here. */
function DiscordForm({ onDone }: { onDone: (confirmed: boolean) => void }) {
    const { t } = useI18n();
    const [error, setError] = useState<string | null>(null);
    const [pending, setPending] = useState(false);
    const unsaved = holdsUnsaved();

    const submit = async () => {
        setPending(true);
        try {
            const { url } = await startDiscordReauth(window.location.pathname + window.location.search);
            window.location.assign(url);
            // The browser asks before it leaves something unsaved, and may be told to stay.
            setPending(!unsaved);
        } catch (failure) {
            setError(errorMessage(t, failure));
            setPending(false);
        }
    };

    return (
        <Dialog
            title={t.reauth.discordTitle}
            onClose={() => onDone(false)}
            onSubmit={submit}
            footer={
                <>
                    <Button tone="ghost" onClick={() => onDone(false)}>
                        {t.common.cancel}
                    </Button>
                    <Button type="submit" tone="discord" pending={pending}>
                        {!pending && <DiscordMark />}
                        {t.reauth.discordSubmit}
                    </Button>
                </>
            }
        >
            {error !== null && <Notice tone="danger">{error}</Notice>}
            <p>{t.reauth.discordBody}</p>
            {unsaved && <Notice tone="warning">{t.reauth.discordUnsaved}</Notice>}
        </Dialog>
    );
}

function DiscordRefusal({ error, onClose }: { error: ApiError; onClose: () => void }) {
    const { t } = useI18n();
    return (
        <Dialog
            title={t.reauth.discordFailed}
            onClose={onClose}
            footer={
                <Button tone="ink" onClick={onClose}>
                    {t.common.close}
                </Button>
            }
        >
            <p>{errorMessage(t, error)}</p>
        </Dialog>
    );
}

/** The password again and, for an account with two-factor authentication on, a code from its app. */
function ReauthForm({ twoFactor, onDone }: { twoFactor: boolean; onDone: (confirmed: boolean) => void }) {
    const { t } = useI18n();
    const [password, setPassword] = useState('');
    const [code, setCode] = useState('');
    const [error, setError] = useState<string | null>(null);
    const [codeError, setCodeError] = useState<string | null>(null);
    const [pending, setPending] = useState(false);

    const submit = async () => {
        const blank = { password: password === '', code: twoFactor && code.trim() === '' };
        setError(blank.password ? t.validation.required : null);
        setCodeError(blank.code ? t.validation.required : null);
        if (blank.password || blank.code) {
            return;
        }
        setPending(true);
        try {
            await send('POST', '/auth/reauth', twoFactor ? { password, code } : { password });
            onDone(true);
        } catch (failure) {
            setPending(false);
            if (failure instanceof ApiError && failure.code === 'invalid_two_factor_code') {
                setCodeError(errorMessage(t, failure));
                setCode('');
                return;
            }
            setError(errorMessage(t, failure));
            setPassword('');
            setCode('');
        }
    };

    return (
        <Dialog
            title={twoFactor ? t.reauth.twoFactorTitle : t.reauth.title}
            onClose={() => onDone(false)}
            onSubmit={submit}
            closeOnBackdrop={password === ''}
            footer={
                <>
                    <Button tone="ghost" onClick={() => onDone(false)}>
                        {t.common.cancel}
                    </Button>
                    <Button type="submit" tone="ink" pending={pending}>
                        {t.reauth.submit}
                    </Button>
                </>
            }
        >
            <p>{twoFactor ? t.reauth.twoFactorBody : t.reauth.body}</p>
            <PasswordField
                label={t.reauth.password}
                autoComplete="current-password"
                value={password}
                error={error}
                onChange={(event) => {
                    setPassword(event.target.value);
                    setError(null);
                }}
            />
            {twoFactor && (
                <CodeField
                    label={t.reauth.code}
                    hint={t.reauth.codeHint}
                    value={code}
                    error={codeError}
                    onChange={(value) => {
                        setCode(value);
                        setCodeError(null);
                    }}
                />
            )}
        </Dialog>
    );
}
