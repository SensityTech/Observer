import { RotateCw } from 'lucide-react';
import { useId } from 'react';

import { Button } from '../components/Button';
import { useI18n } from '../i18n/I18nProvider';

/** A chart card's shape while its code loads. */
export function ChartPlaceholder({ label, height }: { label: string; height: string }) {
    return (
        <section className="card flex-1" aria-busy="true" aria-label={label}>
            <div className="card-head">
                <span className="skeleton h-3 w-40" />
            </div>
            <div className="card-body">
                <div className={`skeleton ${height} w-full max-md:h-[200px]`} />
            </div>
        </section>
    );
}

/** A chart card when its code could not be loaded, or it could not be drawn: the rest stays. */
export function ChartFailed({ title, text }: { title: string; text: string }) {
    const { t } = useI18n();
    const titleId = useId();
    return (
        <section className="card flex-1" aria-labelledby={titleId}>
            <div className="card-head">
                <h2 id={titleId} className="card-title">
                    {title}
                </h2>
            </div>
            <div className="card-body flex flex-col items-start gap-3">
                <p className="text-ui text-ink-3">{text}</p>
                <Button icon={RotateCw} onClick={() => window.location.reload()}>
                    {t.common.reload}
                </Button>
            </div>
        </section>
    );
}
