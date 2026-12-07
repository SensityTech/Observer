import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { ArrowDown, ArrowUp, Plus, Trash2 } from 'lucide-react';
import { useState } from 'react';

import type { ServerEntry } from '../api/generated/ServerEntry';
import {
    addServer,
    MAX_SERVER_ID,
    MAX_SERVER_NAME,
    removeServer,
    renameServer,
    reorderServers,
    serversQuery,
    validServerId,
} from '../api/servers';
import { Button } from '../components/Button';
import { Chip } from '../components/Chip';
import { Dialog } from '../components/Dialog';
import { TextField } from '../components/Field';
import { Notice } from '../components/Notice';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { DEFAULT_SERVER } from '../servers/current';
import { useShowServer } from '../servers/ServerSwitcher';
import { CategoryHead, SettingsGroup } from './Row';

type Outcome = { tone: 'success' | 'danger'; message: string };

/** The servers this Observer runs: added, renamed, put in order and removed by the owner. */
export function ServersSettings() {
    const { t } = useI18n();
    const words = t.settings.servers;
    const list = useQuery(serversQuery);
    const [outcome, setOutcome] = useState<Outcome | null>(null);

    return (
        <>
            <CategoryHead category="servers" />
            {outcome && <Notice tone={outcome.tone}>{outcome.message}</Notice>}
            {list.isError && (
                <Notice tone="danger">
                    {words.loadFailed} {errorMessage(t, list.error)}
                </Notice>
            )}
            {list.isPending && (
                <div className="card flex flex-col gap-3 p-5" aria-busy="true">
                    <span className="sr-only">{t.common.loading}</span>
                    <span className="skeleton w-2/3" />
                    <span className="skeleton w-1/2" />
                </div>
            )}
            {list.data !== undefined && !list.data.several && <Notice tone="neutral">{words.off}</Notice>}
            {list.data !== undefined && (
                <ServerRows servers={list.data.servers} several={list.data.several} onOutcome={setOutcome} />
            )}
            {list.data?.several === true && <AddServer onOutcome={setOutcome} />}
        </>
    );
}

function ServerRows({
    servers,
    several,
    onOutcome,
}: {
    servers: ServerEntry[];
    several: boolean;
    onOutcome: (outcome: Outcome | null) => void;
}) {
    const { t } = useI18n();
    const words = t.settings.servers;
    const client = useQueryClient();
    const [removing, setRemoving] = useState<ServerEntry | null>(null);
    const settled = (message: string) => {
        onOutcome({ tone: 'success', message });
        void client.invalidateQueries({ queryKey: serversQuery.queryKey });
    };
    const failed = (error: unknown) => onOutcome({ tone: 'danger', message: errorMessage(t, error) });
    const move = useMutation({
        mutationFn: (ids: string[]) => reorderServers({ ids }),
        onSuccess: () => settled(words.moved),
        onError: failed,
    });
    const remove = useMutation({
        mutationFn: (id: string) => removeServer(id),
        onSuccess: () => {
            setRemoving(null);
            settled(words.removed);
        },
        onError: (error) => {
            setRemoving(null);
            failed(error);
        },
    });
    const order = servers.map((server) => server.id);
    const swapped = (index: number, other: number) => {
        const next = [...order];
        [next[index], next[other]] = [next[other] ?? '', next[index] ?? ''];
        return next;
    };

    return (
        <SettingsGroup title={words.list}>
            <ul className="divide-y divide-line">
                {servers.map((server, index) => (
                    <li
                        key={server.id}
                        className="flex flex-wrap items-center gap-x-4 gap-y-2 px-5 py-3 max-md:px-4"
                    >
                        <div className="flex min-w-40 flex-1 flex-col gap-0.5">
                            <ServerName server={server} editable={several} onOutcome={onOutcome} />
                            <span className="font-mono text-meta text-ink-3">{server.id}</span>
                        </div>
                        <Chip tone={server.state === 'online' ? 'success' : 'neutral'}>
                            {server.state === null ? words.notRunning : t.server_state.states[server.state]}
                        </Chip>
                        {several && (
                            <div className="flex items-center gap-1">
                                <Button
                                    size="icon-sm"
                                    tone="ghost"
                                    icon={ArrowUp}
                                    aria-label={words.up(server.name)}
                                    disabled={index === 0 || move.isPending}
                                    onClick={() => move.mutate(swapped(index, index - 1))}
                                />
                                <Button
                                    size="icon-sm"
                                    tone="ghost"
                                    icon={ArrowDown}
                                    aria-label={words.down(server.name)}
                                    disabled={index === servers.length - 1 || move.isPending}
                                    onClick={() => move.mutate(swapped(index, index + 1))}
                                />
                                {server.id !== DEFAULT_SERVER && (
                                    <Button
                                        size="icon-sm"
                                        tone="ghost"
                                        icon={Trash2}
                                        aria-label={words.remove(server.name)}
                                        onClick={() => setRemoving(server)}
                                    />
                                )}
                            </div>
                        )}
                    </li>
                ))}
            </ul>
            {removing !== null && (
                <Dialog
                    title={words.removeTitle(removing.name)}
                    role="alertdialog"
                    onClose={() => setRemoving(null)}
                    footer={
                        <>
                            <Button onClick={() => setRemoving(null)}>{t.common.cancel}</Button>
                            <Button
                                tone="danger"
                                pending={remove.isPending}
                                onClick={() => remove.mutate(removing.id)}
                            >
                                {words.removeConfirm}
                            </Button>
                        </>
                    }
                >
                    <p className="text-body text-pretty text-ink-2">{words.removeAbout}</p>
                </Dialog>
            )}
        </SettingsGroup>
    );
}

/** The server's name, edited in place and saved on its own. */
function ServerName({
    server,
    editable,
    onOutcome,
}: {
    server: ServerEntry;
    editable: boolean;
    onOutcome: (outcome: Outcome | null) => void;
}) {
    const { t } = useI18n();
    const words = t.settings.servers;
    const client = useQueryClient();
    const [name, setName] = useState<string | null>(null);
    const rename = useMutation({
        mutationFn: (next: string) => renameServer(server.id, { name: next, version: server.version }),
        onSuccess: () => {
            setName(null);
            onOutcome({ tone: 'success', message: words.renamed });
            void client.invalidateQueries({ queryKey: serversQuery.queryKey });
        },
        onError: (error) => onOutcome({ tone: 'danger', message: errorMessage(t, error) }),
    });
    if (name === null) {
        return (
            <span className="flex items-center gap-2">
                <span className="truncate text-body font-medium text-ink">{server.name}</span>
                {editable && (
                    <Button size="sm" tone="ghost" onClick={() => setName(server.name)}>
                        {words.rename}
                    </Button>
                )}
            </span>
        );
    }
    const trimmed = name.trim();
    return (
        <form
            className="flex flex-wrap items-end gap-2"
            onSubmit={(event) => {
                event.preventDefault();
                if (trimmed !== '' && trimmed.length <= MAX_SERVER_NAME) {
                    rename.mutate(trimmed);
                }
            }}
        >
            <TextField
                label={words.name}
                value={name}
                maxLength={MAX_SERVER_NAME}
                // Opened by its own button: the name is what the owner came to change.
                ref={(input: HTMLInputElement | null) => input?.focus()}
                onChange={(event) => setName(event.target.value)}
                className="min-w-48 flex-1"
            />
            <Button type="submit" size="sm" tone="ink" pending={rename.isPending} disabled={trimmed === ''}>
                {words.save}
            </Button>
            <Button size="sm" onClick={() => setName(null)}>
                {t.common.cancel}
            </Button>
        </form>
    );
}

function AddServer({ onOutcome }: { onOutcome: (outcome: Outcome | null) => void }) {
    const { t } = useI18n();
    const words = t.settings.servers;
    const client = useQueryClient();
    const show = useShowServer();
    const [id, setId] = useState('');
    const [name, setName] = useState('');
    const [tried, setTried] = useState(false);
    const idProblem = validServerId(id) ? null : words.idRule(MAX_SERVER_ID);
    const nameProblem = name.trim() === '' ? words.nameMissing : null;
    const add = useMutation({
        mutationFn: () => addServer({ id, name: name.trim() }),
        onMutate: () => onOutcome(null),
        onSuccess: (added) => {
            setId('');
            setName('');
            setTried(false);
            onOutcome({ tone: 'success', message: words.added(added.name) });
            void client.invalidateQueries({ queryKey: serversQuery.queryKey });
            show(added.id);
        },
        onError: (error) => onOutcome({ tone: 'danger', message: errorMessage(t, error) }),
    });
    return (
        <SettingsGroup title={words.add}>
            <form
                className="flex flex-wrap items-end gap-3 px-5 py-4 max-md:px-4"
                onSubmit={(event) => {
                    event.preventDefault();
                    setTried(true);
                    if (idProblem === null && nameProblem === null) {
                        add.mutate();
                    }
                }}
            >
                <TextField
                    label={words.name}
                    value={name}
                    maxLength={MAX_SERVER_NAME}
                    error={tried ? nameProblem : null}
                    onChange={(event) => setName(event.target.value)}
                    className="min-w-56 flex-1"
                />
                <TextField
                    label={words.id}
                    value={id}
                    maxLength={MAX_SERVER_ID}
                    error={tried ? idProblem : null}
                    inputClassName="font-mono"
                    onChange={(event) => setId(event.target.value.toLowerCase())}
                    className="min-w-48 flex-1"
                />
                <Button type="submit" tone="ink" icon={Plus} pending={add.isPending}>
                    {words.addButton}
                </Button>
                <p className="basis-full text-small text-ink-3">{words.idHint}</p>
            </form>
        </SettingsGroup>
    );
}
