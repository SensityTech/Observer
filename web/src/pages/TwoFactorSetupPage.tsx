import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useNavigate } from '@tanstack/react-router';
import { ArrowRight } from 'lucide-react';
import { useState } from 'react';

import { meQuery, signOut } from '../api/auth';
import { landing, pendingStep } from '../auth/me';
import { Button } from '../components/Button';
import { useI18n } from '../i18n/I18nProvider';
import { SignInLayout } from '../signin/SignInLayout';
import { SetupDialog, refreshAccount } from '../twoFactor/SetupDialog';

/**
 * The owner asks for two-factor authentication: the API refuses the rest until it is set up, in
 * Discord for an account that signs in with it, which Observer reads at its next Discord sign-in.
 */
export function TwoFactorSetupPage() {
    const { t } = useI18n();
    const me = useQuery(meQuery).data;
    const queryClient = useQueryClient();
    const navigate = useNavigate();
    const [open, setOpen] = useState(false);
    const leave = () => void signOut(queryClient).finally(() => navigate({ to: '/login' }));

    if (me?.discord === true) {
        return (
            <SignInLayout
                eyebrow={t.twoFactorRequired.eyebrow}
                title={t.twoFactorRequired.title}
                tone={t.twoFactorRequired.tone}
                lead={t.twoFactorRequired.discordLead}
            >
                <div className="signin-form">
                    <Button tone="ink" className="h-11 w-full px-4.5 text-[15px]" onClick={leave}>
                        {t.twoFactorRequired.discordSignOut}
                    </Button>
                </div>
            </SignInLayout>
        );
    }

    return (
        <SignInLayout
            eyebrow={t.twoFactorRequired.eyebrow}
            title={t.twoFactorRequired.title}
            tone={t.twoFactorRequired.tone}
            lead={t.twoFactorRequired.lead}
        >
            <div className="signin-form">
                <Button tone="ink" className="h-11 w-full px-4.5 text-[15px]" onClick={() => setOpen(true)}>
                    {t.myAccount.twoFactor.setUp}
                    <ArrowRight size={16} strokeWidth={1.5} aria-hidden="true" />
                </Button>
            </div>
            <div className="flex flex-wrap items-center justify-end gap-2">
                <Button tone="ghost" size="sm" onClick={leave}>
                    {t.twoFactorRequired.signOut}
                </Button>
            </div>
            {open && (
                <SetupDialog
                    onClose={() => setOpen(false)}
                    onDone={async () => {
                        setOpen(false);
                        await refreshAccount(queryClient);
                        const now = await queryClient.fetchQuery(meQuery);
                        await navigate({ to: now === null ? '/login' : (pendingStep(now) ?? landing(now)) });
                    }}
                />
            )}
        </SignInLayout>
    );
}
