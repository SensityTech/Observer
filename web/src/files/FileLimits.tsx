import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Gauge } from 'lucide-react';
import { useState } from 'react';

import { send } from '../api/client';
import { fileSettingsQuery } from '../api/files';
import type { FileSettings } from '../api/generated/FileSettings';
import type { FileSettingsChange } from '../api/generated/FileSettingsChange';
import { useMe } from '../auth/me';
import { Button } from '../components/Button';
import { Card } from '../components/Card';
import { TextField } from '../components/Field';
import { Notice } from '../components/Notice';
import { errorMessage } from '../i18n/errors';
import { MEGABIT_RATE, editedAmount, opened } from './FileDialogs';
import { useI18n } from '../i18n/I18nProvider';
import '../i18n/en/files';

/** The panel's gigabyte, as Task Manager counts disk space. */
const GIGABYTE = 1024 * 1024 * 1024;

/** A whole number of 1 or more as typed, or `undefined`. */
const whole = (typed: string) => (/^[1-9]\d*$/.test(typed.trim()) ? Number(typed.trim()) : undefined);

/** What every SFTP session shares: the owner changes it, whoever manages file access reads it. */
export function FileLimitsCard({ id }: { id: string }) {
    const { t } = useI18n();
    const settings = useQuery(fileSettingsQuery);
    return (
        <Card id={id} icon={Gauge} title={t.files.limits.title} meta={t.files.limits.about}>
            {settings.isError && <Notice tone="danger">{errorMessage(t, settings.error)}</Notice>}
            {settings.data && <LimitsForm key={settings.data.version} settings={settings.data} />}
        </Card>
    );
}

function LimitsForm({ settings }: { settings: FileSettings }) {
    const { t } = useI18n();
    const words = t.files.limits;
    const me = useMe();
    const queryClient = useQueryClient();
    const shownRate = opened(settings.maxRate, MEGABIT_RATE);
    const shownFloor = opened(settings.diskFloor, GIGABYTE);
    const [rate, setRate] = useState(shownRate.text);
    const [floor, setFloor] = useState(shownFloor.text);
    const [unreadable, setUnreadable] = useState({
        rate: false,
        floor: false,
        pending: false,
        perNetwork: false,
    });
    const [pending, setPending] = useState(String(settings.maxPending));
    const [perNetwork, setPerNetwork] = useState(String(settings.maxPendingPerNetwork));
    const [failure, setFailure] = useState<string | null>(null);
    const [saving, setSaving] = useState(false);
    const [saved, setSaved] = useState(false);
    const readOnly = !me.isOwner;

    const save = async () => {
        if (saving) {
            return;
        }
        const maxRate = editedAmount(rate, shownRate, MEGABIT_RATE);
        const diskFloor = editedAmount(floor, shownFloor, GIGABYTE, true);
        const maxPending = whole(pending);
        const maxPendingPerNetwork = whole(perNetwork);
        setUnreadable({
            rate: maxRate === undefined,
            floor: diskFloor === undefined || diskFloor === null,
            pending: maxPending === undefined,
            perNetwork: maxPendingPerNetwork === undefined,
        });
        if (
            maxRate === undefined ||
            diskFloor === undefined ||
            diskFloor === null ||
            maxPending === undefined ||
            maxPendingPerNetwork === undefined
        ) {
            return;
        }
        setSaving(true);
        setFailure(null);
        setSaved(false);
        const change: FileSettingsChange = {
            maxRate,
            diskFloor,
            maxPending,
            maxPendingPerNetwork,
            version: settings.version,
        };
        try {
            const next = await send<FileSettings>('PUT', '/files/settings', change);
            queryClient.setQueryData(fileSettingsQuery.queryKey, next);
            setSaved(true);
        } catch (error) {
            setFailure(errorMessage(t, error));
        } finally {
            setSaving(false);
        }
    };

    return (
        <form
            className="flex flex-col gap-4"
            onSubmit={(event) => {
                event.preventDefault();
                void save();
            }}
        >
            {readOnly && <Notice tone="neutral">{words.ownerOnly}</Notice>}
            {failure && <Notice tone="danger">{failure}</Notice>}
            {saved && <Notice tone="success">{words.saved}</Notice>}
            <div className="grid grid-cols-2 gap-4 max-md:grid-cols-1">
                <TextField
                    label={words.rate}
                    hint={words.rateHint}
                    error={unreadable.rate ? t.files.amountInvalid : undefined}
                    inputMode="decimal"
                    readOnly={readOnly}
                    value={rate}
                    onChange={(event) => setRate(event.target.value)}
                />
                <TextField
                    label={words.floor}
                    hint={words.floorHint}
                    error={unreadable.floor ? t.files.amountInvalid : undefined}
                    inputMode="decimal"
                    readOnly={readOnly}
                    value={floor}
                    onChange={(event) => setFloor(event.target.value)}
                />
                <TextField
                    label={words.pending}
                    hint={words.pendingHint}
                    error={unreadable.pending ? t.files.countInvalid : undefined}
                    inputMode="numeric"
                    readOnly={readOnly}
                    value={pending}
                    onChange={(event) => setPending(event.target.value)}
                />
                <TextField
                    label={words.perNetwork}
                    hint={words.perNetworkHint}
                    error={unreadable.perNetwork ? t.files.countInvalid : undefined}
                    inputMode="numeric"
                    readOnly={readOnly}
                    value={perNetwork}
                    onChange={(event) => setPerNetwork(event.target.value)}
                />
            </div>
            {!readOnly && (
                <div>
                    <Button type="submit" tone="ink" pending={saving}>
                        {words.save}
                    </Button>
                </div>
            )}
        </form>
    );
}
