import { Link } from '@tanstack/react-router';
import { ArrowRight } from 'lucide-react';
import { useState } from 'react';

import { Button } from '../components/Button';
import { Dialog } from '../components/Dialog';
import { anchorOf } from '../docs/model';
import { Segmented } from '../components/Segmented';
import { useI18n } from '../i18n/I18nProvider';

export type HelpPart = 'guide' | 'keys';

/**
 * The clothing pages' help: how a resource works, each part with the page that shows it, and the
 * keys as Vestium has them, listed by where they work. Opened by its button, or by `?` on the keys.
 */
export function HelpDialog({
    id,
    start,
    onClose,
}: {
    /** The resource the help's links open. */
    id: string;
    start: HelpPart;
    onClose: () => void;
}) {
    const { t } = useI18n();
    const words = t.clothing.help;
    const [part, setPart] = useState<HelpPart>(start);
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
            <div className="flex flex-col gap-3">
                <Segmented
                    label={words.parts}
                    choices={['guide', 'keys'] as const}
                    value={part}
                    words={words.views}
                    onChange={setPart}
                />
                {part === 'guide' ? <Guide id={id} onClose={onClose} /> : <Keys />}
            </div>
        </Dialog>
    );
}

function Guide({ id, onClose }: { id: string; onClose: () => void }) {
    const { t } = useI18n();
    const words = t.clothing.help;
    return (
        <dl className="flex flex-col">
            {words.topics.map((topic) => (
                <div
                    key={topic.title}
                    className="flex flex-col gap-1 border-b border-line py-2.5 last:border-b-0"
                >
                    <dt className="text-ui font-semibold text-ink">{topic.title}</dt>
                    <dd className="text-ui text-pretty text-ink-2">{topic.about}</dd>
                    {topic.tab === 'docs' && (
                        <dd>
                            <Link
                                to="/docs"
                                hash={anchorOf('Clothing resources')}
                                onClick={onClose}
                                className="inline-flex items-center gap-1 rounded-xs text-small font-medium text-accent-ink hover:underline"
                            >
                                {words.docs}
                                <ArrowRight size={13} aria-hidden="true" />
                            </Link>
                        </dd>
                    )}
                    {topic.tab !== null && topic.tab !== 'docs' && (
                        <dd>
                            <Link
                                to="/clothing/$id"
                                params={{ id }}
                                search={{ tab: topic.tab }}
                                onClick={onClose}
                                className="inline-flex items-center gap-1 rounded-xs text-small font-medium text-accent-ink hover:underline"
                            >
                                {words.go(t.clothing.project.tabs[topic.tab])}
                                <ArrowRight size={13} aria-hidden="true" />
                            </Link>
                        </dd>
                    )}
                </div>
            ))}
        </dl>
    );
}

function Keys() {
    const { t } = useI18n();
    const words = t.clothing.shortcuts;
    return (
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
    );
}
