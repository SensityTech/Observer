import { useQuery, useQueryClient } from '@tanstack/react-query';
import { ShieldCheck } from 'lucide-react';
import { useState } from 'react';

import { ApiError } from '../api/client';
import { disableTwoFactor, renewRecoveryCodes, twoFactorQuery } from '../api/twoFactor';
import { useMe } from '../auth/me';
import { Button } from '../components/Button';
import { Chip } from '../components/Chip';
import { Dialog } from '../components/Dialog';
import { PasswordField } from '../components/Field';
import { Notice } from '../components/Notice';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { CodeField, RecoveryCodesList, SetupDialog, refreshAccount } from './SetupDialog';

/** Below this many recovery codes, the card asks for new ones. */
const FEW_CODES = 3;

type Open = 'setup' | 'off' | 'codes' | null;

/** My account's two-factor authentication: set it up, renew the recovery codes, turn it off. */
export function TwoFactorCard({ id }: { id: string }) {
    const { t, format } = useI18n();
    const me = useMe();
    const queryClient = useQueryClient();
    const status = useQuery({ ...twoFactorQuery, enabled: !me.discord });
    const [open, setOpen] = useState<Open>(null);
    const [done, setDone] = useState<string | null>(null);

    const heading = (
        <div className="card-head wrap-push">
            <span className="grid size-6 place-items-center rounded-[6px] border border-line bg-surface-2 text-ink-2">
                <ShieldCheck size={14} strokeWidth={1.5} aria-hidden="true" />
            </span>
            <h3 id="account-two-factor" className="text-card text-ink">
                {t.myAccount.twoFactor.title}
            </h3>
            {status.data && (
                <span data-push>
                    <Chip tone={status.data.enabled ? 'success' : undefined}>
                        {status.data.enabled ? t.myAccount.twoFactor.on : t.myAccount.twoFactor.off}
                    </Chip>
                </span>
            )}
        </div>
    );

    if (me.discord) {
        return (
            <section id={id} className="card" aria-labelledby="account-two-factor">
                {heading}
                <p className="max-w-prose p-5 text-small text-ink-3 max-md:p-4">
                    {t.myAccount.twoFactor.discord}
                </p>
            </section>
        );
    }

    const data = status.data;
    return (
        <section id={id} className="card" aria-labelledby="account-two-factor">
            {heading}
            <div className="flex flex-col gap-3 p-5 max-md:p-4">
                {done !== null && <Notice tone="success">{done}</Notice>}
                {status.isPending && (
                    <div className="flex flex-col gap-3" aria-busy="true">
                        <span className="sr-only">{t.common.loading}</span>
                        <span className="skeleton w-2/3" />
                    </div>
                )}
                {status.isError && (
                    <Notice tone="danger">
                        {t.myAccount.twoFactor.loadFailed} {errorMessage(t, status.error)}
                    </Notice>
                )}
                {data && !data.enabled && (
                    <>
                        <p className="max-w-prose text-small text-ink-3">{t.myAccount.twoFactor.aboutOff}</p>
                        {data.required && <Notice tone="warning">{t.myAccount.twoFactor.required}</Notice>}
                        <Button
                            tone="ink"
                            className="self-start max-md:self-stretch"
                            onClick={() => {
                                setDone(null);
                                setOpen('setup');
                            }}
                        >
                            {t.myAccount.twoFactor.setUp}
                        </Button>
                    </>
                )}
                {data?.enabled && (
                    <>
                        <p className="max-w-prose text-small text-ink-3">
                            {data.enabledAt === null
                                ? t.myAccount.twoFactor.aboutOff
                                : t.myAccount.twoFactor.aboutOn(
                                      format.dateTime(new Date(data.enabledAt), { dateStyle: 'medium' }),
                                  )}
                        </p>
                        <p className="text-small text-ink">
                            {t.myAccount.twoFactor.codesLeft(data.recoveryCodesLeft)}
                        </p>
                        {data.recoveryCodesLeft < FEW_CODES && (
                            <Notice tone="warning">{t.myAccount.twoFactor.codesLow}</Notice>
                        )}
                        {data.required && (
                            <p className="text-small text-ink-3">{t.myAccount.twoFactor.required}</p>
                        )}
                        <div className="flex flex-wrap gap-2 max-md:flex-col">
                            <Button
                                onClick={() => {
                                    setDone(null);
                                    setOpen('codes');
                                }}
                            >
                                {t.myAccount.twoFactor.newCodes}
                            </Button>
                            {!data.required && (
                                <Button
                                    tone="ghost"
                                    onClick={() => {
                                        setDone(null);
                                        setOpen('off');
                                    }}
                                >
                                    {t.myAccount.twoFactor.turnOff}
                                </Button>
                            )}
                        </div>
                    </>
                )}
            </div>
            {open === 'setup' && (
                <SetupDialog
                    onClose={() => setOpen(null)}
                    onDone={() => {
                        setOpen(null);
                        setDone(t.myAccount.twoFactor.turnedOn);
                        void refreshAccount(queryClient);
                    }}
                />
            )}
            {open === 'off' && (
                <ProofDialog
                    title={t.myAccount.twoFactor.turnOffTitle}
                    body={t.myAccount.twoFactor.turnOffBody}
                    submit={t.myAccount.twoFactor.turnOff}
                    danger
                    onClose={() => setOpen(null)}
                    onConfirm={async (password, code) => {
                        await disableTwoFactor(password, code);
                        setOpen(null);
                        setDone(t.myAccount.twoFactor.turnedOff);
                        void refreshAccount(queryClient);
                    }}
                />
            )}
            {open === 'codes' && (
                <NewCodesDialog
                    onClose={() => {
                        setOpen(null);
                        void refreshAccount(queryClient);
                    }}
                    onRenewed={() => setDone(t.myAccount.twoFactor.renewed)}
                />
            )}
        </section>
    );
}

function NewCodesDialog({ onClose, onRenewed }: { onClose: () => void; onRenewed: () => void }) {
    const { t } = useI18n();
    const [codes, setCodes] = useState<string[] | null>(null);

    if (codes !== null) {
        return (
            <Dialog
                title={t.twoFactorSetup.codesTitle}
                onClose={onClose}
                closeOnBackdrop={false}
                dismissible={false}
                footer={
                    <Button tone="ink" onClick={onClose}>
                        {t.twoFactorSetup.saved}
                    </Button>
                }
            >
                <RecoveryCodesList codes={codes} />
            </Dialog>
        );
    }
    return (
        <ProofDialog
            title={t.myAccount.twoFactor.newCodesTitle}
            body={t.myAccount.twoFactor.newCodesBody}
            submit={t.myAccount.twoFactor.newCodesSubmit}
            onClose={onClose}
            onConfirm={async (password, code) => {
                const renewed = await renewRecoveryCodes(password, code);
                onRenewed();
                setCodes(renewed.codes);
            }}
        />
    );
}

/**
 * The password and a code from the app, or a recovery code, asked again before a change to two-factor
 * authentication: the password alone never stands for the phone.
 */
function ProofDialog({
    title,
    body,
    submit,
    danger = false,
    onClose,
    onConfirm,
}: {
    title: string;
    body: string;
    submit: string;
    danger?: boolean;
    onClose: () => void;
    onConfirm: (password: string, code: string) => Promise<void>;
}) {
    const { t } = useI18n();
    const [password, setPassword] = useState('');
    const [code, setCode] = useState('');
    const [problems, setProblems] = useState<{ password: string | null; code: string | null }>({
        password: null,
        code: null,
    });
    const [failure, setFailure] = useState<string | null>(null);
    const [pending, setPending] = useState(false);

    const confirm = async () => {
        const blank = { password: password === '', code: code.trim() === '' };
        setProblems({
            password: blank.password ? t.validation.required : null,
            code: blank.code ? t.validation.required : null,
        });
        if (blank.password || blank.code) {
            return;
        }
        setPending(true);
        setFailure(null);
        try {
            await onConfirm(password, code);
        } catch (error) {
            setPending(false);
            setCode('');
            const reason = error instanceof ApiError ? error.code : null;
            if (reason === 'invalid_two_factor_code') {
                setProblems({ password: null, code: errorMessage(t, error) });
            } else if (reason === 'wrong_password') {
                setPassword('');
                setProblems({ password: errorMessage(t, error), code: null });
            } else {
                setPassword('');
                setFailure(errorMessage(t, error));
            }
        }
    };

    return (
        <Dialog
            title={title}
            onClose={onClose}
            onSubmit={() => void confirm()}
            closeOnBackdrop={password === '' && code === ''}
            footer={
                <>
                    <Button tone="ghost" onClick={onClose}>
                        {t.common.cancel}
                    </Button>
                    <Button type="submit" tone={danger ? 'danger' : 'ink'} pending={pending}>
                        {submit}
                    </Button>
                </>
            }
        >
            {failure !== null && <Notice tone="danger">{failure}</Notice>}
            <p>{body}</p>
            <PasswordField
                label={t.myAccount.twoFactor.password}
                autoComplete="current-password"
                value={password}
                error={problems.password}
                onChange={(event) => {
                    setPassword(event.target.value);
                    setProblems((found) => ({ ...found, password: null }));
                }}
            />
            <CodeField
                label={t.reauth.code}
                hint={t.reauth.codeHint}
                value={code}
                error={problems.code}
                onChange={(value) => {
                    setCode(value);
                    setProblems((found) => ({ ...found, code: null }));
                }}
            />
        </Dialog>
    );
}
