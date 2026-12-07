import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect, useRef } from 'react';

import { meQuery } from '../api/auth';
import { send } from '../api/client';
import type { Me } from '../api/generated/Me';
import { useI18n } from './context';
import type { Locale } from './locales';

/** Reads the panel in the signed-in account's language, once it has picked one. */
export function AccountLanguage() {
    const { setLocale } = useI18n();
    const me = useQuery({ ...meQuery, enabled: false });
    const language = me.data?.language ?? null;
    // Only the account's choice changing moves the panel: a choice made since in this browser stays.
    const applied = useRef<Locale | null>(null);

    useEffect(() => {
        if (language !== null && language !== applied.current) {
            applied.current = language;
            setLocale(language);
        }
    }, [language, setLocale]);

    return null;
}

/** Switches the panel at once, then keeps the choice for the account wherever it signs in. */
export function useChooseLanguage() {
    const { setLocale } = useI18n();
    const queryClient = useQueryClient();
    return async (language: Locale) => {
        setLocale(language);
        await send('PUT', '/account/language', { language });
        queryClient.setQueryData<Me | null>(meQuery.queryKey, (me) => (me ? { ...me, language } : me));
    };
}
