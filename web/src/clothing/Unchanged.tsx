import type { UnchangedCause } from '../api/generated/clothing/UnchangedCause';
import { useI18n } from '../i18n/I18nProvider';

/** Why a model or a texture was left as it was, in the reader's language, OpenRage's words beside. */
export function Unchanged({ cause, reason }: { cause: UnchangedCause; reason: string }) {
    const { t } = useI18n();
    return (
        <>
            {t.clothing.unchanged[cause]} <span className="text-ink-3">({reason})</span>
        </>
    );
}
