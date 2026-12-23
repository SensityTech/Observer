import { RotateCw } from 'lucide-react';
import type { ReactNode } from 'react';

import { useI18n } from '../i18n/I18nProvider';
import { Button } from './Button';

/** Why this page must be loaded again, with the button that does it. For the inside of a notice. */
export function LoadAgain({ children }: { children: ReactNode }) {
    const { t } = useI18n();
    return (
        <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
            <span className="min-w-0 flex-1 basis-64">{children}</span>
            <Button size="sm" icon={RotateCw} onClick={() => window.location.reload()}>
                {t.common.reload}
            </Button>
        </div>
    );
}
