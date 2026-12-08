import { queryOptions } from '@tanstack/react-query';

import { getJson, send } from './client';
import type { RecoveryCodes } from './generated/RecoveryCodes';
import type { TwoFactorChangeRequest } from './generated/TwoFactorChangeRequest';
import type { TwoFactorConfirmRequest } from './generated/TwoFactorConfirmRequest';
import type { TwoFactorPasswordRequest } from './generated/TwoFactorPasswordRequest';
import type { TwoFactorSettings } from './generated/TwoFactorSettings';
import type { TwoFactorSetup } from './generated/TwoFactorSetup';
import type { TwoFactorStatus } from './generated/TwoFactorStatus';

export const twoFactorQuery = queryOptions({
    queryKey: ['two-factor'],
    queryFn: ({ signal }) => getJson<TwoFactorStatus>('/account/two-factor', signal),
});

/** The owner's alone. */
export const twoFactorSettingsQuery = queryOptions({
    queryKey: ['two-factor-settings'],
    queryFn: ({ signal }) => getJson<TwoFactorSettings>('/settings/two-factor', signal),
});

export const startTwoFactor = (password: string) =>
    send<TwoFactorSetup>('POST', '/account/two-factor/setup', {
        password,
    } satisfies TwoFactorPasswordRequest);

export const confirmTwoFactor = (code: string) =>
    send<RecoveryCodes>('POST', '/account/two-factor/confirm', { code } satisfies TwoFactorConfirmRequest);

/** The password and a code: the password alone never stands for the phone. */
export const renewRecoveryCodes = (password: string, code: string) =>
    send<RecoveryCodes>('POST', '/account/two-factor/recovery-codes', {
        password,
        code,
    } satisfies TwoFactorChangeRequest);

export const disableTwoFactor = (password: string, code: string) =>
    send('POST', '/account/two-factor/disable', { password, code } satisfies TwoFactorChangeRequest);

export const requireTwoFactor = (required: boolean) =>
    send('PUT', '/settings/two-factor', { required } satisfies TwoFactorSettings);
