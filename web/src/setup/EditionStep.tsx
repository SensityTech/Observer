import { Check, Info } from 'lucide-react';
import type { ReactNode, Ref } from 'react';

import type { Edition } from '../api/generated/Edition';
import { EDITIONS, programOf } from '../artifacts/program';
import { Button } from '../components/Button';
import { Chip } from '../components/Chip';
import { Notice } from '../components/Notice';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { StepActions } from './StepActions';
import { StepPage } from './StepPage';
import '../i18n/en/serverSetup';

/**
 * The game the server runs, which decides its server program and its builds. A server that runs
 * now keeps its program: moving it to an edition of another one waits for it to stop.
 */
export function EditionStep({
    titleRef,
    banner,
    edition,
    running,
    onEdition,
    onContinue,
}: {
    titleRef: Ref<HTMLHeadingElement>;
    banner?: ReactNode;
    edition: Edition;
    /** The edition of the server running now, null while none runs. */
    running: Edition | null;
    onEdition: (edition: Edition) => void;
    onContinue: () => void;
}) {
    const { t } = useI18n();
    const words = t.serverSetup.edition;
    const blocked = running !== null && programOf(running) !== programOf(edition);
    return (
        <StepPage
            step="edition"
            titleRef={titleRef}
            title={t.serverSetup.headings.edition}
            lead={words.lead}
            banner={banner}
            actions={
                <StepActions>
                    <Button tone="ink" disabled={blocked} onClick={onContinue}>
                        {t.serverSetup.continue}
                    </Button>
                </StepActions>
            }
        >
            {blocked && (
                <div className="max-w-250">
                    <Notice tone="warning" live={false}>
                        {words.running(t.server.editions[running], t.server.editions[edition])}
                    </Notice>
                </div>
            )}
            <fieldset className="flex max-w-250 flex-col gap-3">
                <legend className="sr-only">{words.legend}</legend>
                <div className="grid gap-3 md:grid-cols-3">
                    {EDITIONS.map((each) => (
                        <EditionCard
                            key={each}
                            edition={each}
                            selected={each === edition}
                            onPick={() => onEdition(each)}
                        />
                    ))}
                </div>
            </fieldset>
            {edition === 'fivemEnhanced' && (
                <section className="flex max-w-250 flex-col gap-3">
                    <h2 className="eyebrow">{words.changes}</h2>
                    <div className="card p-0">
                        <dl className="grid gap-x-6 px-5 py-1 text-small md:grid-cols-[13rem_1fr] max-md:px-4">
                            {words.rows.map((row, index) => {
                                const last = index === words.rows.length - 1;
                                return (
                                    <div key={row.name} className="contents">
                                        <dt
                                            className={cn(
                                                'py-3 text-ink-2 max-md:pb-0.5',
                                                !last && 'border-b border-line max-md:border-0',
                                            )}
                                        >
                                            {row.name}
                                        </dt>
                                        <dd
                                            className={cn(
                                                'py-3 text-ink max-md:pt-0',
                                                !last && 'border-b border-line',
                                            )}
                                        >
                                            {row.text}
                                        </dd>
                                    </div>
                                );
                            })}
                        </dl>
                    </div>
                    <p className="flex items-start gap-2.5 rounded-box border border-line bg-surface-2 px-3.5 py-3 text-small text-ink-2">
                        <Info size={16} strokeWidth={1.75} className="mt-px flex-none" aria-hidden="true" />
                        <span>{words.access}</span>
                    </p>
                </section>
            )}
        </StepPage>
    );
}

function EditionCard({
    edition,
    selected,
    onPick,
}: {
    edition: Edition;
    selected: boolean;
    onPick: () => void;
}) {
    const { t } = useI18n();
    const words = t.serverSetup.edition;
    const program = programOf(edition) === 'cfxServer' ? 'cfx-server' : 'FXServer';
    return (
        <label
            className={cn(
                'card flex cursor-pointer flex-col gap-3.5 p-4.5 transition-[border-color,box-shadow] hover:border-line-strong has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-accent motion-reduce:transition-none',
                selected && 'border-accent ring-3 ring-focus-ring hover:border-accent',
            )}
        >
            <input
                type="radio"
                name="edition"
                value={edition}
                className="sr-only"
                checked={selected}
                onChange={onPick}
                // A radio already checked fires no change: clicking it is a choice all the same.
                onClick={selected ? onPick : undefined}
            />
            <span className="flex w-full items-start gap-3">
                <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                    <b className="text-card text-ink">{t.server.editions[edition]}</b>
                    <span className="text-small text-ink-3">{words.games[edition]}</span>
                </span>
                {selected && (
                    <span className="inline-flex h-6 flex-none items-center gap-1.5 rounded-pill bg-accent px-2.5 text-meta font-semibold text-on-accent">
                        <Check size={12} strokeWidth={3} aria-hidden="true" />
                        {words.selected}
                    </span>
                )}
            </span>
            <span className="text-small text-ink-2">{words.about[edition]}</span>
            <span className="flex flex-wrap gap-1.5">
                <Chip className="font-mono">{program}</Chip>
                <Chip>{words.onesync[edition]}</Chip>
                {edition === 'fivemEnhanced' && <Chip tone="warning">{words.earlyAccess}</Chip>}
            </span>
        </label>
    );
}
