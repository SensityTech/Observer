import { Bell, Eye } from 'lucide-react';

import type { ClothingProjectView } from '../api/generated/clothing/ClothingProjectView';
import type { Edit } from '../api/generated/clothing/Edit';
import type { Issue } from '../api/generated/clothing/Issue';
import { Button } from '../components/Button';
import { useI18n } from '../i18n/I18nProvider';

/**
 * The checks a resource leaves out: each turned off everywhere, or let pass for some garments, and
 * turned back on from here. Errors are never left out.
 */
export function RulesSection({
    view,
    manage,
    onEdit,
}: {
    view: ClothingProjectView;
    manage: boolean;
    onEdit: (edits: Edit[]) => void;
}) {
    const { t } = useI18n();
    const words = t.clothing.rules;
    const { disabled, waivers } = view.project.rules;
    const titleOf = (code: string) => t.clothing.issues[code as Issue['code']]?.title ?? code;
    const labelOf = (id: string) => view.project.items.find((item) => item.id === id)?.label ?? id;
    const waived = [...new Set(waivers.map((waiver) => waiver.code))].map((code) => ({
        code,
        ids: waivers.filter((waiver) => waiver.code === code).map((waiver) => waiver.itemId),
    }));
    return (
        <section aria-label={words.title} className="card flex flex-col gap-3.5 p-4.5 max-md:p-4">
            <h2 className="card-title">{words.title}</h2>
            <p className="text-ui text-pretty text-ink-2">{words.about}</p>
            {disabled.length === 0 && waived.length === 0 ? (
                <p className="text-small text-ink-3">{words.none}</p>
            ) : (
                <ul className="flex flex-col">
                    {disabled.map((code) => (
                        <li
                            key={`off-${code}`}
                            className="flex flex-wrap items-center gap-x-3 gap-y-1.5 border-t border-line py-2.5 first:border-t-0"
                        >
                            <span className="flex min-w-0 flex-1 flex-col">
                                <span className="text-ui font-medium">{titleOf(code)}</span>
                                <span className="text-small text-ink-3">{words.off}</span>
                            </span>
                            {manage && (
                                <Button
                                    size="sm"
                                    tone="ghost"
                                    icon={Bell}
                                    onClick={() =>
                                        onEdit([
                                            {
                                                kind: 'setDisabledRules',
                                                codes: disabled.filter((other) => other !== code),
                                            },
                                        ])
                                    }
                                >
                                    {words.turnOn}
                                </Button>
                            )}
                        </li>
                    ))}
                    {waived.map(({ code, ids }) => (
                        <li
                            key={`waived-${code}`}
                            className="flex flex-wrap items-center gap-x-3 gap-y-1.5 border-t border-line py-2.5 first:border-t-0"
                        >
                            <span className="flex min-w-0 flex-1 flex-col">
                                <span className="text-ui font-medium">{titleOf(code)}</span>
                                <span className="text-small text-pretty text-ink-3">
                                    {words.waived(ids.map(labelOf))}
                                </span>
                            </span>
                            {manage && (
                                <Button
                                    size="sm"
                                    tone="ghost"
                                    icon={Eye}
                                    onClick={() => onEdit([{ kind: 'setWaiver', code, ids, waived: false }])}
                                >
                                    {words.checkAgain}
                                </Button>
                            )}
                        </li>
                    ))}
                </ul>
            )}
        </section>
    );
}
