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
import { useI18n } from '../i18n/I18nProvider';

const MEGA = 1_000_000;
/** The panel's gigabyte, as Task Manager counts disk space. */
const GIGA = 1024 * 1024 * 1024;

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
    const [rate, setRate] = useState(settings.maxRate === null ? '' : String(settings.maxRate / MEGA));
    const [floor, setFloor] = useState(String(Math.round((settings.diskFloor / GIGA) * 100) / 100));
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
        setSaving(true);
        setFailure(null);
        setSaved(false);
        const change: FileSettingsChange = {
            maxRate: rate.trim() === '' ? null : Math.round(Number(rate) * MEGA),
            diskFloor: Math.round(Number(floor) * GIGA),
            maxPending: Number(pending),
            maxPendingPerNetwork: Number(perNetwork),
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
                    inputMode="decimal"
                    readOnly={readOnly}
                    value={rate}
                    onChange={(event) => setRate(event.target.value)}
                />
                <TextField
                    label={words.floor}
                    hint={words.floorHint}
                    inputMode="decimal"
                    readOnly={readOnly}
                    value={floor}
                    onChange={(event) => setFloor(event.target.value)}
                />
                <TextField
                    label={words.pending}
                    hint={words.pendingHint}
                    inputMode="numeric"
                    readOnly={readOnly}
                    value={pending}
                    onChange={(event) => setPending(event.target.value)}
                />
                <TextField
                    label={words.perNetwork}
                    hint={words.perNetworkHint}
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
