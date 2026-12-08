import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { ArrowUpCircle, KeyRound, Plus, Trash2, TriangleAlert, Unplug } from 'lucide-react';
import { useState } from 'react';

import type { NodeEntry } from '../api/generated/NodeEntry';
import type { NodePairing } from '../api/generated/NodePairing';
import type { NodeState } from '../api/generated/NodeState';
import {
    addNode,
    MAX_NODE_ID,
    MAX_NODE_NAME,
    nodesQuery,
    removeNode,
    renewPairing,
    requestNodeUpdate,
} from '../api/nodes';
import { validServerId } from '../api/servers';
import { Button } from '../components/Button';
import { Chip } from '../components/Chip';
import { CopyField } from '../components/CopyField';
import { Dialog } from '../components/Dialog';
import { TextField } from '../components/Field';
import { Notice } from '../components/Notice';
import { errorMessage } from '../i18n/errors';
import { formatDateTime } from '../i18n/format';
import { useI18n } from '../i18n/I18nProvider';
import { useNow } from '../lib/useNow';
import { CategoryHead, CategoryLoading, GroupNotice, SettingsGroup } from './Row';

type Outcome = { tone: 'success' | 'danger'; message: string };

/** The nodes of this hub: added with a pairing string shown once, paired again, and removed. */
export function NodesSettings() {
    const { t } = useI18n();
    const words = t.settings.nodes;
    const list = useQuery(nodesQuery);
    const client = useQueryClient();
    const [outcome, setOutcome] = useState<Outcome | null>(null);
    const [pairing, setPairing] = useState<{ shown: NodePairing; again: boolean } | null>(null);
    // The live topic says it too, but not while the socket is down.
    const changed = () => void client.invalidateQueries({ queryKey: nodesQuery.queryKey });
    const shown = (given: NodePairing, again: boolean) => {
        changed();
        setPairing({ shown: given, again });
    };

    return (
        <>
            <CategoryHead category="nodes" />
            {outcome && <Notice tone={outcome.tone}>{outcome.message}</Notice>}
            {list.isError && (
                <Notice tone="danger">
                    {words.loadFailed} {errorMessage(t, list.error)}
                </Notice>
            )}
            {list.isPending && <CategoryLoading />}
            {list.data === null && <Notice tone="neutral">{words.off}</Notice>}
            {list.data && (
                <>
                    <NodeRows
                        nodes={list.data.nodes}
                        onOutcome={setOutcome}
                        onPairing={(given) => shown(given, true)}
                        onRemoved={changed}
                    />
                    <AddNode onOutcome={setOutcome} onPairing={(given) => shown(given, false)} />
                </>
            )}
            {pairing !== null && (
                <PairingDialog
                    pairing={pairing.shown}
                    again={pairing.again}
                    onClose={() => setPairing(null)}
                />
            )}
        </>
    );
}

const STATE_TONES = {
    pairing: 'neutral',
    expired: 'warning',
    online: 'success',
    offline: 'neutral',
    outdated: 'warning',
} as const satisfies Record<NodeState, 'neutral' | 'warning' | 'success'>;

const STATE_ICONS = {
    pairing: KeyRound,
    expired: TriangleAlert,
    online: undefined,
    offline: Unplug,
    outdated: TriangleAlert,
} satisfies Record<NodeState, unknown>;

/** Its state as the hub knows it, a string that ran out included, though no event said so. */
const stateOf = (node: NodeEntry, now: number): NodeState =>
    node.state === 'pairing' && node.pairingExpiresAt !== null && Date.parse(node.pairingExpiresAt) <= now
        ? 'expired'
        : node.state;

export function NodeStateChip({ state }: { state: NodeState }) {
    const { t } = useI18n();
    return (
        <Chip tone={STATE_TONES[state]} icon={STATE_ICONS[state]}>
            {t.settings.nodes.states[state]}
        </Chip>
    );
}

function NodeRows({
    nodes,
    onOutcome,
    onPairing,
    onRemoved,
}: {
    nodes: NodeEntry[];
    onOutcome: (outcome: Outcome | null) => void;
    onPairing: (pairing: NodePairing) => void;
    onRemoved: () => void;
}) {
    const { t } = useI18n();
    const words = t.settings.nodes;
    const [removing, setRemoving] = useState<NodeEntry | null>(null);
    const failed = (error: unknown) => onOutcome({ tone: 'danger', message: errorMessage(t, error) });
    const renew = useMutation({
        mutationFn: (id: string) => renewPairing(id),
        onMutate: () => onOutcome(null),
        onSuccess: onPairing,
        onError: failed,
    });
    const update = useMutation({
        mutationFn: (id: string) => requestNodeUpdate(id),
        onMutate: () => onOutcome(null),
        onSuccess: (asked) => onOutcome({ tone: 'success', message: words.updateAsked(asked.name) }),
        onError: failed,
    });
    const remove = useMutation({
        mutationFn: (id: string) => removeNode(id),
        onSuccess: () => {
            setRemoving(null);
            onOutcome({ tone: 'success', message: words.removed });
            onRemoved();
        },
        onError: (error) => {
            setRemoving(null);
            failed(error);
        },
    });

    return (
        <SettingsGroup title={words.list}>
            {nodes.length === 0 ? (
                <GroupNotice>
                    <p className="pb-4 text-small text-ink-3">{words.empty}</p>
                </GroupNotice>
            ) : (
                <ul className="divide-y divide-line">
                    {nodes.map((node) => (
                        <NodeRow
                            key={node.id}
                            node={node}
                            renewing={renew.isPending && renew.variables === node.id}
                            onRenew={() => renew.mutate(node.id)}
                            updating={update.isPending && update.variables === node.id}
                            onUpdate={() => update.mutate(node.id)}
                            onRemove={() => setRemoving(node)}
                        />
                    ))}
                </ul>
            )}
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

function NodeRow({
    node,
    renewing,
    onRenew,
    updating,
    onUpdate,
    onRemove,
}: {
    node: NodeEntry;
    renewing: boolean;
    onRenew: () => void;
    updating: boolean;
    onUpdate: () => void;
    onRemove: () => void;
}) {
    const { t, locale } = useI18n();
    const words = t.settings.nodes;
    const now = useNow(30_000);
    const state = stateOf(node, now);
    const when = (at: string) => formatDateTime(locale, new Date(at));
    const about = (() => {
        switch (state) {
            case 'online':
                return [
                    node.since === null ? null : words.onlineSince(when(node.since)),
                    node.version === null ? null : words.runs(node.version),
                ]
                    .filter((part) => part !== null)
                    .join(' ');
            case 'offline':
                return node.since === null ? words.neverSeen : words.lastSeen(when(node.since));
            case 'outdated':
                return words.outdated(node.version);
            case 'pairing':
                return node.pairingExpiresAt === null ? null : words.waiting(when(node.pairingExpiresAt));
            case 'expired':
                return words.expired;
        }
    })();
    const paired = node.key !== null;

    return (
        <li className="flex flex-wrap items-start gap-x-4 gap-y-3 px-5 py-4 max-md:px-4">
            <div className="flex min-w-0 flex-[1_1_18rem] flex-col gap-1">
                <span className="flex flex-wrap items-center gap-2">
                    <span className="min-w-0 truncate text-body font-medium text-ink">{node.name}</span>
                    <NodeStateChip state={state} />
                </span>
                <span className="font-mono text-meta break-all text-ink-3">
                    {node.id}
                    {node.key !== null && ` · ${words.key(node.key)}`}
                </span>
                {about !== null && about !== '' && (
                    <p className="text-small text-pretty text-ink-2">{about}</p>
                )}
                {state === 'outdated' && node.updateRequestedAt !== null && (
                    <p className="text-small text-pretty text-ink-3">
                        {words.updateAskedAt(when(node.updateRequestedAt))}
                    </p>
                )}
                {node.servers.length > 0 && (
                    <div className="mt-1 flex flex-col gap-1.5">
                        <span className="text-meta text-ink-3">
                            {state === 'online' ? words.servers : words.lastServers}
                        </span>
                        <ul className="flex flex-wrap gap-1.5">
                            {node.servers.map((server) => (
                                <li key={server.id}>
                                    <Chip
                                        tone={
                                            state === 'online' && server.state === 'online'
                                                ? 'success'
                                                : 'neutral'
                                        }
                                    >
                                        {words.serverState(
                                            server.name,
                                            server.state === null
                                                ? words.notRunning
                                                : t.server_state.states[server.state],
                                        )}
                                    </Chip>
                                </li>
                            ))}
                        </ul>
                    </div>
                )}
            </div>
            <div className="flex flex-wrap items-center gap-1">
                {state === 'outdated' && (
                    <Button
                        size="sm"
                        tone="secondary"
                        icon={ArrowUpCircle}
                        pending={updating}
                        onClick={onUpdate}
                    >
                        {words.askUpdate}
                    </Button>
                )}
                <Button
                    size="sm"
                    tone={paired ? 'ghost' : 'secondary'}
                    icon={KeyRound}
                    pending={renewing}
                    onClick={onRenew}
                >
                    {words.newString}
                </Button>
                <Button
                    size="icon-sm"
                    tone="ghost"
                    icon={Trash2}
                    aria-label={words.remove(node.name)}
                    onClick={onRemove}
                />
            </div>
        </li>
    );
}

function AddNode({
    onOutcome,
    onPairing,
}: {
    onOutcome: (outcome: Outcome | null) => void;
    onPairing: (pairing: NodePairing) => void;
}) {
    const { t } = useI18n();
    const words = t.settings.nodes;
    const [id, setId] = useState('');
    const [name, setName] = useState('');
    const [tried, setTried] = useState(false);
    const idProblem = validServerId(id) ? null : words.idRule(MAX_NODE_ID);
    const nameProblem = name.trim() === '' ? words.nameMissing : null;
    const add = useMutation({
        mutationFn: () => addNode(id, name.trim()),
        onMutate: () => onOutcome(null),
        onSuccess: (added) => {
            setId('');
            setName('');
            setTried(false);
            onPairing(added);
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
                    maxLength={MAX_NODE_NAME}
                    error={tried ? nameProblem : null}
                    onChange={(event) => setName(event.target.value)}
                    className="min-w-56 flex-1"
                />
                <TextField
                    label={words.id}
                    value={id}
                    maxLength={MAX_NODE_ID}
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

/** The pairing string, shown once, with what to do with it and how long it works. */
function PairingDialog({
    pairing,
    again,
    onClose,
}: {
    pairing: NodePairing;
    again: boolean;
    onClose: () => void;
}) {
    const { t, locale } = useI18n();
    const words = t.settings.nodes.pairing;
    const until = formatDateTime(locale, new Date(pairing.expiresAt), { dateStyle: undefined });
    return (
        <Dialog
            title={words.title(pairing.node.name)}
            onClose={onClose}
            closeOnBackdrop={false}
            footer={
                <Button tone="ink" onClick={onClose}>
                    {words.done}
                </Button>
            }
        >
            <p>{words.body}</p>
            <CopyField label={words.label} value={pairing.pairing} />
            <p className="text-small text-pretty text-ink-3">{words.once(until)}</p>
            {again && pairing.node.key !== null && (
                <p className="text-small text-pretty text-ink-3">{words.again}</p>
            )}
        </Dialog>
    );
}
