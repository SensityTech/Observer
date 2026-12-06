import { Button } from '../components/Button';
import { Dialog } from '../components/Dialog';
import { useI18n } from '../i18n/I18nProvider';

/** The clothing pages' keys, as Vestium has them, listed by where they work. Opened by `?`. */
export function ShortcutsDialog({ onClose }: { onClose: () => void }) {
    const { t } = useI18n();
    const words = t.clothing.shortcuts;
    return (
        <Dialog
            title={words.title}
            onClose={onClose}
            footer={
                <Button tone="ghost" onClick={onClose}>
                    {t.common.close}
                </Button>
            }
        >
            <div className="grid grid-cols-2 gap-x-7 max-md:grid-cols-1">
                {words.groups.map((group) => (
                    <section key={group.title}>
                        <h3 className="pt-3 pb-1 font-mono text-eyebrow font-semibold tracking-label text-ink-3 uppercase">
                            {group.title}
                        </h3>
                        <dl>
                            {group.keys.map(([keys, what]) => (
                                <div
                                    key={what}
                                    className="flex items-center justify-between gap-3 border-b border-line py-1.5 text-ui text-ink-2"
                                >
                                    <dt>{what}</dt>
                                    <dd className="flex gap-1">
                                        {keys.map((key) => (
                                            <kbd key={key} className="kbd">
                                                {key}
                                            </kbd>
                                        ))}
                                    </dd>
                                </div>
                            ))}
                        </dl>
                    </section>
                ))}
            </div>
        </Dialog>
    );
}
