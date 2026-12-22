import { useQuery } from '@tanstack/react-query';
import { useEffect, useId, useRef, useState, type FormEvent } from 'react';

import { Permission } from '../api/generated/Permission';
import { playersFoundQuery } from '../api/players';
import { allows, useMe } from '../auth/me';
import { Button } from '../components/Button';
import { inputClass } from '../components/Field';
import { useI18n } from '../i18n/I18nProvider';

const LICENSE = /^license:[0-9a-z]+$/i;
/** The players a search offers, at most. */
const OFFERED = 6;

/**
 * Picks the player whose lines the page shows: a licence pasted as it is, or a name the players
 * know, for who sees them. It sits in the page's flow under the filters: a card would clip a list.
 */
export function PlayerFilter({ onPick }: { onPick: (license: string) => void }) {
    const { t } = useI18n();
    const me = useMe();
    const id = useId();
    const input = useRef<HTMLInputElement>(null);
    const [typed, setTyped] = useState('');
    // Opened by the Player button: the field takes the keyboard at once.
    useEffect(() => input.current?.focus(), []);
    const text = typed.trim();
    const licence = LICENSE.test(text);
    const canSearch = allows(me, Permission.PlayersView);
    const found = useQuery({
        ...playersFoundQuery(text),
        enabled: canSearch && !licence && text.length >= 2,
    });
    const players = found.data?.players.slice(0, OFFERED) ?? [];

    const submit = (event: FormEvent) => {
        event.preventDefault();
        if (licence) {
            onPick(text.toLowerCase());
        } else if (players[0] !== undefined) {
            onPick(players[0].license);
        }
    };

    return (
        <form className="flex flex-col gap-2 border-b border-line bg-bg-subtle px-3 py-3" onSubmit={submit}>
            <label htmlFor={id} className="text-ui font-medium text-ink">
                {t.logs.playerTitle}
            </label>
            <div className="flex flex-wrap gap-2">
                <input
                    id={id}
                    className={`${inputClass} flex-[1_1_16rem] font-mono text-ui`}
                    value={typed}
                    placeholder={t.logs.playerPlaceholder}
                    autoComplete="off"
                    spellCheck={false}
                    aria-describedby={`${id}-hint`}
                    ref={input}
                    onChange={(event) => setTyped(event.target.value)}
                />
                <Button type="submit" size="sm" tone="secondary" className="h-9.5">
                    {t.logs.playerPick}
                </Button>
            </div>
            <p id={`${id}-hint`} className="text-meta text-ink-3">
                {t.logs.playerHint}
            </p>
            {canSearch && !licence && text.length >= 2 && found.isSuccess && (
                <ul className="flex flex-col gap-px">
                    {players.length === 0 && <li className="text-meta text-ink-3">{t.logs.playerNone}</li>}
                    {players.map((player) => (
                        <li key={player.id}>
                            <button
                                type="button"
                                className="flex h-8 w-full items-center gap-2 rounded-sm px-2 text-left text-ui text-ink hover:bg-hover max-md:h-11"
                                onClick={() => onPick(player.license)}
                            >
                                <span className="truncate">{player.label?.name ?? player.name}</span>
                                {player.former !== null && (
                                    <span className="truncate text-meta text-ink-3">
                                        {t.players.formerly(player.former)}
                                    </span>
                                )}
                                <span className="ml-auto truncate font-mono text-caption text-ink-3">
                                    {player.license}
                                </span>
                            </button>
                        </li>
                    ))}
                </ul>
            )}
        </form>
    );
}
