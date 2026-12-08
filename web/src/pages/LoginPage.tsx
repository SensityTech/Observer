import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useNavigate } from '@tanstack/react-router';
import { ArrowRight, KeyRound, Shield, X } from 'lucide-react';
import { useEffect, useRef, useState, type FormEvent } from 'react';

import { signIn } from '../api/auth';
import { ApiError, send } from '../api/client';
import {
    discordSignInQuery,
    finishDiscordSignIn,
    forgetDiscordReturn,
    readDiscordReturn,
    rememberAcrossDiscord,
    rememberedAcrossDiscord,
    startDiscordSignIn,
} from '../api/discord';
import type { LoginRequest } from '../api/generated/LoginRequest';
import type { LoginResponse } from '../api/generated/LoginResponse';
import { landing, pendingStep } from '../auth/me';
import { Button } from '../components/Button';
import { Checkbox } from '../components/Checkbox';
import { DiscordMark } from '../components/DiscordMark';
import { PasswordField, TextField } from '../components/Field';
import { Notice } from '../components/Notice';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { numberParam, stringParam } from '../i18n/params';
import { SignInLayout } from '../signin/SignInLayout';
import { useCountdown } from '../signin/useCountdown';
import { CodeField } from '../twoFactor/SetupDialog';

// The refusal shows under the username and describes the password too.
const USERNAME_ID = 'login-username';
const REFUSAL_ID = `${USERNAME_ID}-error`;
const HELP_ID = 'login-forgot';
const REMEMBER_ID = 'login-remember';

export function LoginPage() {
    const { t } = useI18n();
    const queryClient = useQueryClient();
    const navigate = useNavigate();
    const usernameInput = useRef<HTMLInputElement>(null);
    const passwordInput = useRef<HTMLInputElement>(null);
    const helpToggle = useRef<HTMLButtonElement>(null);
    const [username, setUsername] = useState('');
    const [password, setPassword] = useState('');
    // Unchecked, the cookie ends with the browser: a shared computer forgets the session.
    const [remember, setRemember] = useState(false);
    const [missing, setMissing] = useState({ username: false, password: false });
    // One message for both fields, which never says which one was wrong.
    const [refusal, setRefusal] = useState<string | null>(null);
    // Back from Discord: a grant to collect, or why it failed.
    const [back] = useState(readDiscordReturn);
    const [failure, setFailure] = useState<string | null>(() =>
        back !== null && 'code' in back ? errorMessage(t, new ApiError(0, back.code, back.params)) : null,
    );
    const [pending, setPending] = useState(false);
    // The password was right and the account asks for a code from its authenticator app.
    const [second, setSecond] = useState(false);
    const [code, setCode] = useState('');
    const [codeProblem, setCodeProblem] = useState<string | null>(null);
    const codeInput = useRef<HTMLInputElement>(null);
    const [helpOpen, setHelpOpen] = useState(false);
    const pause = useCountdown();
    const discord = useQuery(discordSignInQuery);
    const [discordPending, setDiscordPending] = useState(back !== null && 'grant' in back);
    // The panel's address for Discord, when this page was opened at another one.
    const [elsewhere, setElsewhere] = useState<string | null>(null);

    useEffect(() => usernameInput.current?.focus(), []);

    // A grant works once: the second run of an effect in development must not spend it again.
    const collecting = useRef(false);
    useEffect(() => {
        forgetDiscordReturn();
        if (back === null || !('grant' in back) || collecting.current) {
            return;
        }
        collecting.current = true;
        finishDiscordSignIn(back.grant, rememberedAcrossDiscord())
            .then(async (response) => {
                signIn(queryClient, response);
                await navigate({ to: pendingStep(response.me) ?? landing(response.me) });
            })
            .catch((error: unknown) => {
                setDiscordPending(false);
                setFailure(errorMessage(t, error));
            });
    }, [back, t, queryClient, navigate]);

    const withDiscord = async () => {
        const address = discord.data?.panelAddress ?? null;
        if (address !== null && address.toLowerCase() !== window.location.origin.toLowerCase()) {
            setElsewhere(address);
            return;
        }
        setDiscordPending(true);
        setFailure(null);
        setElsewhere(null);
        try {
            rememberAcrossDiscord(remember);
            const { url } = await startDiscordSignIn();
            window.location.assign(url);
        } catch (error) {
            setDiscordPending(false);
            if (error instanceof ApiError && error.code === 'discord_wrong_address') {
                setElsewhere(stringParam(error.params, 'address'));
            } else {
                setFailure(errorMessage(t, error));
            }
        }
    };
    const offersDiscord = discord.data?.enabled === true;

    const backToPassword = () => {
        setSecond(false);
        setCode('');
        setCodeProblem(null);
        setPassword('');
    };

    const submit = async (event: FormEvent) => {
        event.preventDefault();
        if (pending || pause.seconds > 0) {
            return;
        }
        const blank = { username: username === '', password: password === '' };
        setMissing(blank);
        if (blank.username || blank.password) {
            return;
        }
        if (second && code.trim() === '') {
            setCodeProblem(t.validation.required);
            return;
        }
        setPending(true);
        setRefusal(null);
        setFailure(null);
        try {
            const response = await send<LoginResponse>('POST', '/auth/login', {
                username,
                password,
                remember,
                ...(second ? { code } : {}),
            } satisfies LoginRequest);
            signIn(queryClient, response);
            await navigate({ to: pendingStep(response.me) ?? landing(response.me) });
        } catch (error) {
            setPending(false);
            const reason = error instanceof ApiError ? error.code : null;
            if (reason === 'two_factor_required') {
                setSecond(true);
                setCode('');
                setCodeProblem(null);
                return;
            }
            if (reason === 'invalid_two_factor_code') {
                setCode('');
                setCodeProblem(errorMessage(t, error));
                codeInput.current?.focus();
                return;
            }
            if (reason === 'too_many_attempts' && error instanceof ApiError) {
                pause.start(numberParam(error.params, 'retryAfter'));
                if (!second) {
                    setPassword('');
                }
                return;
            }
            backToPassword();
            if (reason === 'invalid_credentials' || reason === 'temporary_password_expired') {
                setRefusal(errorMessage(t, error));
                passwordInput.current?.focus();
            } else {
                setFailure(errorMessage(t, error));
            }
        }
    };

    useEffect(() => {
        if (second) {
            codeInput.current?.focus();
        }
    }, [second]);

    if (second) {
        return (
            <SignInLayout
                eyebrow={t.login.second.eyebrow}
                title={t.login.second.title}
                tone={t.login.second.tone}
                lead={t.login.second.lead}
            >
                <form className="signin-form" aria-label={t.login.second.form} onSubmit={submit} noValidate>
                    {pause.seconds > 0 && <Notice tone="warning">{t.login.throttled(pause.seconds)}</Notice>}
                    {failure && <Notice tone="danger">{failure}</Notice>}
                    <CodeField
                        inputRef={codeInput}
                        label={t.login.second.code}
                        hint={t.login.second.codeHint}
                        inputClassName="h-11 font-mono tracking-[0.12em]"
                        value={code}
                        error={codeProblem}
                        onChange={(value) => {
                            setCode(value);
                            setCodeProblem(null);
                        }}
                    />
                    <Button
                        type="submit"
                        tone="ink"
                        pending={pending}
                        disabled={pause.seconds > 0}
                        className="h-11 w-full px-4.5 text-[15px]"
                    >
                        {pause.seconds > 0 ? t.login.wait(pause.seconds) : t.login.second.submit}
                        {!pending && pause.seconds === 0 && (
                            <ArrowRight size={16} strokeWidth={1.5} aria-hidden="true" />
                        )}
                    </Button>
                    <Button tone="ghost" className="h-11 w-full" onClick={backToPassword}>
                        {t.login.second.back}
                    </Button>
                </form>
                <div className="flex flex-col gap-2.5 text-ink-3">
                    <p className="signin-xs signin-guard">
                        <Shield size={14} strokeWidth={1.5} aria-hidden="true" />
                        <span>{t.login.guard}</span>
                    </p>
                </div>
            </SignInLayout>
        );
    }

    return (
        <SignInLayout eyebrow={t.login.eyebrow} title={t.login.title} tone={t.login.tone} lead={t.login.lead}>
            {offersDiscord && (
                <div className="flex flex-col gap-4">
                    {failure && <Notice tone="danger">{failure}</Notice>}
                    {elsewhere !== null && (
                        <Notice tone="warning">
                            {t.login.discordElsewhere}{' '}
                            <a
                                className="font-medium underline underline-offset-2"
                                href={`${elsewhere}/login`}
                            >
                                {t.login.discordOpen(elsewhere)}
                            </a>
                        </Notice>
                    )}
                    <Button
                        tone="discord"
                        pending={discordPending}
                        className="h-11 w-full px-4.5 text-[15px]"
                        onClick={() => void withDiscord()}
                    >
                        {!discordPending && <DiscordMark size={18} />}
                        {t.login.discord}
                    </Button>
                    <p className="flex items-center gap-3 text-meta text-ink-3 before:h-px before:flex-1 before:bg-line-strong after:h-px after:flex-1 after:bg-line-strong">
                        {t.login.discordOr}
                    </p>
                </div>
            )}
            <form className="signin-form" aria-label={t.login.form} onSubmit={submit} noValidate>
                {pause.seconds > 0 && <Notice tone="warning">{t.login.throttled(pause.seconds)}</Notice>}
                {failure && !offersDiscord && <Notice tone="danger">{failure}</Notice>}

                <TextField
                    ref={usernameInput}
                    id={USERNAME_ID}
                    label={t.login.username}
                    name="username"
                    autoComplete="username"
                    autoCapitalize="none"
                    spellCheck={false}
                    inputClassName="h-11"
                    value={username}
                    error={refusal ?? (missing.username ? t.validation.required : undefined)}
                    onChange={(event) => {
                        setUsername(event.target.value);
                        setMissing((current) => ({ ...current, username: false }));
                    }}
                />

                <PasswordField
                    ref={passwordInput}
                    label={t.login.password}
                    labelAside={
                        <button
                            ref={helpToggle}
                            type="button"
                            className="signin-forgot"
                            aria-expanded={helpOpen}
                            aria-controls={HELP_ID}
                            onClick={() => setHelpOpen((open) => !open)}
                        >
                            {t.login.forgot}
                        </button>
                    }
                    name="password"
                    autoComplete="current-password"
                    inputClassName="h-11"
                    value={password}
                    aria-invalid={refusal !== null}
                    describedBy={refusal ? REFUSAL_ID : undefined}
                    error={missing.password ? t.validation.required : undefined}
                    onChange={(event) => {
                        setPassword(event.target.value);
                        setMissing((current) => ({ ...current, password: false }));
                    }}
                    below={
                        <ForgotHelp
                            open={helpOpen}
                            onClose={() => {
                                setHelpOpen(false);
                                helpToggle.current?.focus();
                            }}
                        />
                    }
                />

                <label className="signin-remember" htmlFor={REMEMBER_ID}>
                    <Checkbox
                        id={REMEMBER_ID}
                        name="remember"
                        checked={remember}
                        onChange={(event) => setRemember(event.target.checked)}
                    />
                    <span>{t.login.remember}</span>
                </label>

                <Button
                    type="submit"
                    tone="ink"
                    pending={pending}
                    disabled={pause.seconds > 0}
                    className="h-11 w-full px-4.5 text-[15px]"
                >
                    {pause.seconds > 0 ? t.login.wait(pause.seconds) : t.login.submit}
                    {!pending && pause.seconds === 0 && (
                        <ArrowRight size={16} strokeWidth={1.5} aria-hidden="true" />
                    )}
                </Button>
            </form>

            <div className="flex flex-col gap-2.5 text-ink-3">
                <p className="signin-small">{t.login.noSignUp}</p>
                <p className="signin-xs signin-guard">
                    <Shield size={14} strokeWidth={1.5} aria-hidden="true" />
                    <span>{t.login.guard}</span>
                </p>
            </div>
        </SignInLayout>
    );
}

/** The note "Forgot your password?" folds open: 250 ms on height and padding. */
function ForgotHelp({ open, onClose }: { open: boolean; onClose: () => void }) {
    const { t } = useI18n();
    const note = useRef<HTMLDivElement>(null);
    const shown = useRef(open);

    useEffect(() => {
        const element = note.current;
        if (element === null || shown.current === open) {
            return;
        }
        shown.current = open;
        element.getAnimations().forEach((animation) => animation.cancel());
        if (matchMedia('(prefers-reduced-motion: reduce)').matches) {
            element.hidden = !open;
            return;
        }
        element.hidden = false;
        const style = getComputedStyle(element);
        const full = {
            height: `${element.offsetHeight}px`,
            paddingTop: style.paddingTop,
            paddingBottom: style.paddingBottom,
            marginTop: style.marginTop,
        };
        const shut = { height: '0px', paddingTop: '0px', paddingBottom: '0px', marginTop: '0px' };
        element.style.overflow = 'hidden';
        const animation = element.animate(open ? [shut, full] : [full, shut], {
            duration: 250,
            easing: 'cubic-bezier(.4, 0, .2, 1)',
        });
        animation.onfinish = () => {
            element.style.overflow = '';
            element.hidden = !open;
        };
    }, [open]);

    return (
        <div ref={note} id={HELP_ID} className="signin-note" role="note" hidden>
            <span className="signin-note-icon">
                <KeyRound size={16} strokeWidth={1.5} aria-hidden="true" />
            </span>
            <div className="flex min-w-0 flex-1 flex-col gap-1">
                <p className="signin-small font-semibold text-ink">{t.login.forgotTitle}</p>
                <p className="signin-small text-ink-3">
                    {t.login.forgotBody.before}
                    <code className="signin-code">{t.login.forgotBody.code}</code>
                    {t.login.forgotBody.after}
                </p>
                <p className="signin-small text-ink-3">{t.login.forgotAfter}</p>
            </div>
            <Button tone="ghost" size="icon-sm" icon={X} aria-label={t.login.closeHelp} onClick={onClose} />
        </div>
    );
}
