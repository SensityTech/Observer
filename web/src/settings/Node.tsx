import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Link2, TriangleAlert, Unplug } from 'lucide-react';
import { useState, type ReactNode } from 'react';

import { ApiError } from '../api/client';
import type { HubLinkState } from '../api/generated/HubLinkState';
import type { NodeHub } from '../api/generated/NodeHub';
import type { NodeLink } from '../api/generated/NodeLink';
import type { NodeSettings as Limits } from '../api/generated/NodeSettings';
import { changeNodeSettings, nodeLinkQuery, pairWithHub, unpairFromHub } from '../api/nodes';
import { Button } from '../components/Button';
import { Chip } from '../components/Chip';
import { Dialog } from '../components/Dialog';
import { Notice } from '../components/Notice';
import { Switch } from '../components/Switch';
import { TextArea } from '../components/TextArea';
import { errorMessage } from '../i18n/errors';
import { formatDateTime } from '../i18n/format';
import { useI18n } from '../i18n/I18nProvider';
import { useDraft } from './draft';
import { keyboardLeft, SettingsForm, useSection } from './Form';
import { CategoryHead, CategoryLoading, SettingRow, SettingsGroup } from './Row';

type Outcome = { tone: 'success' | 'danger'; message: string };

/** This Observer as a node: pairing with a hub, the link to it, and what the hub may do here. */
export function NodeSettings() {
    const { t } = useI18n();
    const words = t.settings.node;
    const link = useQuery(nodeLinkQuery);
    const [outcome, setOutcome] = useState<Outcome | null>(null);

    return (
        <>
            <CategoryHead category="node" />
            {outcome && <Notice tone={outcome.tone}>{outcome.message}</Notice>}
            {link.isError && (
                <Notice tone="danger">
                    {words.loadFailed} {errorMessage(t, link.error)}
                </Notice>
            )}
            {link.isPending && <CategoryLoading />}
            {link.data === null && <Notice tone="neutral">{words.off}</Notice>}
            {link.data && (
                <>
                    {link.data.hub === null ? (
                        <PairWithHub onOutcome={setOutcome} />
                    ) : (
                        <HubCard hub={link.data.hub} onOutcome={setOutcome} />
                    )}
                    <SettingsForm>
                        <LimitsForm stored={link.data.settings} />
                    </SettingsForm>
                </>
            )}
        </>
    );
}

function PairWithHub({ onOutcome }: { onOutcome: (outcome: Outcome | null) => void }) {
    const { t } = useI18n();
    const words = t.settings.node;
    const client = useQueryClient();
    const [pairing, setPairing] = useState('');
    const [tried, setTried] = useState(false);
    const missing = pairing.trim() === '' ? words.pairingMissing : null;
    const pair = useMutation({
        mutationFn: () => pairWithHub(pairing.trim()),
        onMutate: () => onOutcome(null),
        onSuccess: (link) => {
            client.setQueryData(nodeLinkQuery.queryKey, link);
            setPairing('');
            setTried(false);
            onOutcome({ tone: 'success', message: words.paired(link.hub?.url ?? '') });
        },
        onError: (error) => onOutcome({ tone: 'danger', message: errorMessage(t, error) }),
    });
    return (
        <SettingsGroup title={words.pair}>
            <form
                className="flex flex-col gap-3 px-5 py-4 max-md:px-4"
                onSubmit={(event) => {
                    event.preventDefault();
                    setTried(true);
                    if (missing === null) {
                        pair.mutate();
                    }
                }}
            >
                <TextArea
                    label={words.pairing}
                    value={pairing}
                    rows={3}
                    autoComplete="off"
                    spellCheck={false}
                    hint={words.pairingHint}
                    error={tried ? missing : null}
                    className="font-mono text-ui break-all"
                    onChange={(event) => setPairing(event.target.value)}
                />
                <Button type="submit" tone="ink" icon={Link2} pending={pair.isPending} className="self-start">
                    {words.pairButton}
                </Button>
            </form>
        </SettingsGroup>
    );
}

const LINK_TONES = {
    connecting: 'neutral',
    online: 'success',
    offline: 'neutral',
    outdated: 'warning',
    revoked: 'danger',
} as const satisfies Record<HubLinkState, 'neutral' | 'success' | 'warning' | 'danger'>;

const LINK_ICONS = {
    connecting: undefined,
    online: undefined,
    offline: Unplug,
    outdated: TriangleAlert,
    revoked: TriangleAlert,
} satisfies Record<HubLinkState, unknown>;

function HubCard({ hub, onOutcome }: { hub: NodeHub; onOutcome: (outcome: Outcome | null) => void }) {
    const { t, locale } = useI18n();
    const words = t.settings.node;
    const client = useQueryClient();
    const [asking, setAsking] = useState(false);
    const when = (at: string) => formatDateTime(locale, new Date(at));
    const unpair = useMutation({
        mutationFn: unpairFromHub,
        onMutate: () => onOutcome(null),
        onSuccess: (link) => {
            setAsking(false);
            client.setQueryData(nodeLinkQuery.queryKey, link);
            onOutcome({ tone: 'success', message: words.unpaired });
        },
        onError: (error) => {
            setAsking(false);
            onOutcome({ tone: 'danger', message: errorMessage(t, error) });
        },
    });
    const why =
        hub.link === 'revoked'
            ? words.revokedAbout
            : hub.link === 'outdated'
              ? words.outdatedAbout
              : hub.error !== null && hub.link !== 'online'
                ? errorMessage(t, new ApiError(0, hub.error))
                : null;

    return (
        <SettingsGroup
            title={words.hub}
            aside={
                <Button size="sm" tone="ghost" icon={Unplug} onClick={() => setAsking(true)}>
                    {words.unpair}
                </Button>
            }
        >
            <dl className="grid grid-cols-[max-content_minmax(0,1fr)] gap-x-6 gap-y-3 px-5 py-4 max-md:grid-cols-1 max-md:gap-y-1 max-md:px-4">
                <Fact term={words.link}>
                    <span className="flex flex-wrap items-center gap-2">
                        <Chip tone={LINK_TONES[hub.link]} icon={LINK_ICONS[hub.link]}>
                            {words.links[hub.link]}
                        </Chip>
                        {hub.since !== null && (
                            <span className="text-small text-ink-3">{words.since(when(hub.since))}</span>
                        )}
                    </span>
                    {why !== null && (
                        <span className="mt-1.5 block text-small text-pretty text-ink-2">{why}</span>
                    )}
                </Fact>
                <Fact term={words.address}>
                    <span className="font-mono break-all">{hub.url}</span>
                </Fact>
                <Fact term={words.nodeId}>
                    <span className="font-mono">{hub.node}</span>
                </Fact>
                <Fact term={words.hubKey}>
                    <span className="font-mono">{hub.hubKey}</span>
                </Fact>
                <Fact term={words.certificate}>
                    {hub.pinnedCertificate ? words.pinned : words.authorities}
                </Fact>
                <Fact term={words.pairedAt}>{when(hub.pairedAt)}</Fact>
                {hub.auditPending > 0 && <Fact term={words.auditPending}>{hub.auditPending}</Fact>}
            </dl>
            {asking && (
                <Dialog
                    title={words.unpairTitle}
                    role="alertdialog"
                    onClose={() => setAsking(false)}
                    footer={
                        <>
                            <Button onClick={() => setAsking(false)}>{t.common.cancel}</Button>
                            <Button tone="danger" pending={unpair.isPending} onClick={() => unpair.mutate()}>
                                {words.unpairConfirm}
                            </Button>
                        </>
                    }
                >
                    <p className="text-body text-pretty text-ink-2">{words.unpairAbout}</p>
                </Dialog>
            )}
        </SettingsGroup>
    );
}

function Fact({ term, children }: { term: string; children: ReactNode }) {
    return (
        <>
            <dt className="text-small text-ink-3 max-md:mt-2 max-md:first:mt-0">{term}</dt>
            <dd className="min-w-0 text-ui text-ink">{children}</dd>
        </>
    );
}

/** Whether this page was reached on the host itself, which a panel kept to loopback still answers. */
const onThisHost = () => ['localhost', '127.0.0.1', '[::1]', '::1'].includes(window.location.hostname);

function LimitsForm({ stored }: { stored: Limits }) {
    const { t } = useI18n();
    const words = t.settings.node;
    const client = useQueryClient();
    const { draft: limits, setDraft: setLimits, discard, kept } = useDraft(stored);
    const [outcome, setOutcome] = useState<Outcome | null>(null);
    const [asking, setAsking] = useState(false);
    const save = useMutation({
        mutationFn: (sent: Limits) => changeNodeSettings(sent),
        onMutate: () => setOutcome(null),
        onSuccess: (link: NodeLink, sent) => {
            setAsking(false);
            client.setQueryData(nodeLinkQuery.queryKey, link);
            kept(sent, link.settings);
            setOutcome({ tone: 'success', message: words.saved });
        },
        onError: (error) => {
            setAsking(false);
            setOutcome({ tone: 'danger', message: errorMessage(t, error) });
        },
    });
    const hostCodeChanged = limits.hostCode !== stored.hostCode;
    const loopbackChanged = limits.loopbackPanel !== stored.loopbackPanel;
    // Kept to loopback, the panel no longer answers a browser elsewhere: this one, it may be.
    const cutsOff = loopbackChanged && limits.loopbackPanel && !onThisHost();
    useSection({
        changed: [
            ...(hostCodeChanged ? ['nodeHostCode' as const] : []),
            ...(loopbackChanged ? ['nodeLoopbackPanel' as const] : []),
        ],
        pending: save.isPending,
        save: () => (cutsOff ? setAsking(true) : save.mutate(limits)),
        discard: () => {
            discard();
            if (keyboardLeft()) {
                setOutcome({ tone: 'success', message: words.discarded });
            }
        },
    });

    return (
        <div className="flex min-w-0 flex-col gap-4">
            {outcome !== null && <Notice tone={outcome.tone}>{outcome.message}</Notice>}
            <SettingsGroup title={words.limits}>
                <SettingRow id="nodeHostCode" field changed={hostCodeChanged}>
                    {(ids) => (
                        <Switch
                            id={ids.control}
                            aria-describedby={ids.about}
                            checked={limits.hostCode}
                            onChange={(event) => setLimits({ ...limits, hostCode: event.target.checked })}
                        />
                    )}
                </SettingRow>
                <SettingRow id="nodeLoopbackPanel" field changed={loopbackChanged}>
                    {(ids) => (
                        <Switch
                            id={ids.control}
                            aria-describedby={ids.about}
                            checked={limits.loopbackPanel}
                            onChange={(event) =>
                                setLimits({ ...limits, loopbackPanel: event.target.checked })
                            }
                        />
                    )}
                </SettingRow>
            </SettingsGroup>
            {asking && (
                <Dialog
                    title={words.awayTitle}
                    role="alertdialog"
                    onClose={() => setAsking(false)}
                    footer={
                        <>
                            <Button onClick={() => setAsking(false)}>{t.common.cancel}</Button>
                            <Button
                                tone="danger"
                                pending={save.isPending}
                                onClick={() => save.mutate(limits)}
                            >
                                {words.awayConfirm}
                            </Button>
                        </>
                    }
                >
                    <p className="text-body text-pretty text-ink-2">{words.awayAbout}</p>
                </Dialog>
            )}
        </div>
    );
}
