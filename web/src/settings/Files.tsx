import { useQuery, useQueryClient } from '@tanstack/react-query';
import {
    Ellipsis,
    FolderLock,
    KeyRound,
    KeySquare,
    Pencil,
    Plus,
    ShieldOff,
    Trash2,
    Users,
    Workflow,
} from 'lucide-react';
import { useState } from 'react';

import { send } from '../api/client';
import { sftpListenQuery } from '../api/features';
import { fileAccessesQuery, fileGroupsQuery } from '../api/files';
import type { CreatedServiceAccess } from '../api/generated/CreatedServiceAccess';
import type { FileGroup } from '../api/generated/FileGroup';
import type { ServiceAccess } from '../api/generated/ServiceAccess';
import type { UserAccess } from '../api/generated/UserAccess';
import { useMe } from '../auth/me';
import { Button, buttonVariants } from '../components/Button';
import { Card } from '../components/Card';
import { Chip } from '../components/Chip';
import { Menu, type MenuItem } from '../components/Menu';
import { Notice } from '../components/Notice';
import { table } from '../components/table';
import {
    AssignDialog,
    ConfirmDialog,
    GroupDialog,
    PipelineDialog,
    PrivateKeyDialog,
    ServiceDialog,
} from '../files/FileDialogs';
import { FileLimitsCard } from '../files/FileLimits';
import { FileSessionsCard } from '../files/FileSessions';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { anchorOf } from './catalog';
import { CategoryHead } from './Row';
import { SftpAddress, sftpNotListening } from './SftpAddress';
import { serverPath, useOnNode } from '../servers/current';
import '../i18n/en/files';

type Open =
    | { dialog: 'group'; group: FileGroup | null }
    | { dialog: 'deleteGroup'; group: FileGroup }
    | { dialog: 'assign'; user: UserAccess }
    | { dialog: 'service' }
    | { dialog: 'key'; created: CreatedServiceAccess }
    | { dialog: 'editService'; service: ServiceAccess }
    | { dialog: 'newKey'; service: ServiceAccess }
    | { dialog: 'revokeKey'; service: ServiceAccess }
    | { dialog: 'deleteService'; service: ServiceAccess };

/** Who reaches the server folder over SFTP, for whoever manages file access: what was the Files page. */
export function FilesSettings() {
    const { t } = useI18n();
    const me = useMe();
    const queryClient = useQueryClient();
    // The groups of a node's server are the node's, its accesses and pipelines this Observer's:
    // mixing them would hand out this Observer's group of the same id.
    const onNode = useOnNode();
    const listen = useQuery({ ...sftpListenQuery, enabled: !onNode });
    // Its routes refuse while SFTP does not listen: they are asked once it does.
    const listening = listen.data === undefined ? listen.isError : listen.data.open;
    const groups = useQuery({ ...fileGroupsQuery, enabled: listening && !onNode });
    // Answered while SFTP is off as well, so that a leaked pipeline key is still revoked; a node's are its own.
    const accesses = useQuery({ ...fileAccessesQuery, enabled: !onNode });
    const [open, setOpen] = useState<Open | null>(null);

    const close = () => setOpen(null);
    const changed = () => {
        setOpen(null);
        void queryClient.invalidateQueries({ queryKey: ['files'] });
    };
    const names = new Map((groups.data ?? []).map((group) => [group.id, group.name]));
    if (onNode) {
        return (
            <>
                <CategoryHead category="files" />
                <Notice tone="neutral">{t.files.onNode}</Notice>
            </>
        );
    }
    // Without its address or its port SFTP answers nothing: its address takes the place of three
    // failed cards.
    const pipelines = (revokeOnly: boolean) => (
        <PipelinesCard
            services={accesses.data?.services}
            revokeOnly={revokeOnly}
            onNew={() => setOpen({ dialog: 'service' })}
            onOpen={setOpen}
        />
    );
    const dialogs = <PipelineDialogs open={open} close={close} changed={changed} setOpen={setOpen} />;
    if (listen.isPending) {
        return (
            <>
                <CategoryHead category="files" />
                <SftpAddress />
            </>
        );
    }
    if (listen.data?.open === false || sftpNotListening(groups.error)) {
        const revocable = (accesses.data?.services.length ?? 0) > 0;
        return (
            <>
                <CategoryHead category="files" />
                {!me.isOwner && <Notice tone="warning">{t.settings.sftpAddress.ownerGives}</Notice>}
                <SftpAddress />
                {revocable && <Notice tone="neutral">{t.files.whileOff}</Notice>}
                {revocable && pipelines(true)}
                {dialogs}
            </>
        );
    }

    return (
        <>
            <CategoryHead category="files" />
            <Notice tone="neutral">{t.files.intro}</Notice>
            <SftpAddress />

            <Card
                id={anchorOf('fileGroups')}
                icon={FolderLock}
                title={t.files.groups}
                aside={
                    me.isOwner && (
                        <Button
                            tone="ink"
                            icon={Plus}
                            onClick={() => setOpen({ dialog: 'group', group: null })}
                        >
                            {t.files.newGroup}
                        </Button>
                    )
                }
                flush
            >
                {groups.isError && <Notice tone="danger">{errorMessage(t, groups.error)}</Notice>}
                {groups.data?.length === 0 && <p className="p-5 text-body text-ink-2">{t.files.noGroups}</p>}
                {groups.data && groups.data.length > 0 && (
                    <div className={table.scroll}>
                        <table className={table.table}>
                            <caption className="sr-only">{t.files.groups}</caption>
                            <thead>
                                <tr>
                                    <th scope="col" className={table.th}>
                                        {t.files.group.name}
                                    </th>
                                    <th scope="col" className={table.th}>
                                        {t.files.reachTitle}
                                    </th>
                                    <th scope="col" className={table.th}>
                                        {t.files.rulesTitle}
                                    </th>
                                    <th scope="col" className={table.th}>
                                        <span className="sr-only">{t.files.actions}</span>
                                    </th>
                                </tr>
                            </thead>
                            <tbody>
                                {groups.data.map((group) => (
                                    <tr key={group.id} className={table.row}>
                                        <td className={table.td}>
                                            <span className="font-medium text-ink">{group.name}</span>
                                            {group.description && (
                                                <div className={table.sub}>{group.description}</div>
                                            )}
                                        </td>
                                        <td className={table.td}>
                                            <Chip tone={group.reach === 'code' ? 'danger' : 'neutral'}>
                                                {t.files.reach[group.reach]}
                                            </Chip>
                                        </td>
                                        <td className={cn(table.td, 'text-ink-2')}>
                                            {t.files.ruleCount(group.rules.length)}
                                        </td>
                                        <td className={cn(table.td, 'w-[1%] text-right whitespace-nowrap')}>
                                            {me.isOwner && (
                                                <div className="flex gap-2">
                                                    <Button
                                                        tone="ghost"
                                                        aria-label={t.files.editNamed(group.name)}
                                                        onClick={() => setOpen({ dialog: 'group', group })}
                                                    >
                                                        {t.files.edit}
                                                    </Button>
                                                    <Button
                                                        tone="ghost"
                                                        aria-label={t.files.deleteGroup(group.name)}
                                                        onClick={() =>
                                                            setOpen({ dialog: 'deleteGroup', group })
                                                        }
                                                    >
                                                        {t.files.delete}
                                                    </Button>
                                                </div>
                                            )}
                                        </td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>
                )}
            </Card>

            <Card id={anchorOf('filePeople')} icon={Users} title={t.files.people} flush>
                {accesses.isError && <Notice tone="danger">{errorMessage(t, accesses.error)}</Notice>}
                {accesses.data && (
                    <div className={table.scroll}>
                        <table className={table.table}>
                            <caption className="sr-only">{t.files.people}</caption>
                            <thead>
                                <tr>
                                    <th scope="col" className={table.th}>
                                        {t.files.account}
                                    </th>
                                    <th scope="col" className={table.th}>
                                        {t.files.groups}
                                    </th>
                                    <th scope="col" className={table.th}>
                                        {t.files.keys}
                                    </th>
                                    <th scope="col" className={table.th}>
                                        <span className="sr-only">{t.files.actions}</span>
                                    </th>
                                </tr>
                            </thead>
                            <tbody>
                                {accesses.data.users.map((user) => (
                                    <tr key={user.userId} className={table.row}>
                                        <td className={table.td}>
                                            <span className="font-medium text-ink">{user.username}</span>
                                        </td>
                                        <td className={cn(table.td, 'text-ink-2')}>
                                            {user.groups.length === 0
                                                ? t.files.noAccess
                                                : user.groups.map((id) => names.get(id) ?? id).join(', ')}
                                        </td>
                                        <td className={cn(table.td, table.mono)}>{user.keys}</td>
                                        <td className={cn(table.td, 'w-[1%] text-right whitespace-nowrap')}>
                                            {(me.isOwner || (user.userId !== me.id && !user.isOwner)) && (
                                                <Button
                                                    tone="ghost"
                                                    aria-label={t.files.assign.title(user.username)}
                                                    onClick={() => setOpen({ dialog: 'assign', user })}
                                                >
                                                    {t.files.assignGroups}
                                                </Button>
                                            )}
                                        </td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>
                )}
            </Card>

            {pipelines(false)}
            <FileSessionsCard id={anchorOf('fileSessions')} />
            <FileLimitsCard id={anchorOf('fileLimits')} />

            {open?.dialog === 'group' && <GroupDialog group={open.group} onClose={close} onSaved={changed} />}
            {open?.dialog === 'deleteGroup' && (
                <ConfirmDialog
                    title={t.files.deleteGroup(open.group.name)}
                    message={t.files.deleteGroupMessage}
                    action={t.files.delete}
                    onClose={close}
                    onConfirm={async () => {
                        await send('DELETE', serverPath(`/files/groups/${open.group.id}`));
                        changed();
                    }}
                />
            )}
            {open?.dialog === 'assign' && (
                <AssignDialog
                    username={open.user.username}
                    userId={open.user.userId}
                    held={open.user.groups}
                    onClose={close}
                    onSaved={changed}
                />
            )}
            {dialogs}
        </>
    );
}

/** The dialogs of the pipelines: new, edited, a new key, its key revoked, deleted. */
function PipelineDialogs({
    open,
    close,
    changed,
    setOpen,
}: {
    open: Open | null;
    close: () => void;
    changed: () => void;
    setOpen: (open: Open) => void;
}) {
    const { t } = useI18n();
    const queryClient = useQueryClient();
    switch (open?.dialog) {
        case 'service':
            return (
                <ServiceDialog
                    onClose={close}
                    onCreated={(created) => {
                        void queryClient.invalidateQueries({ queryKey: ['files'] });
                        setOpen({ dialog: 'key', created });
                    }}
                />
            );
        case 'key':
            return <PrivateKeyDialog created={open.created} onClose={close} />;
        case 'editService':
            return <PipelineDialog service={open.service} onClose={close} onSaved={changed} />;
        case 'newKey':
            return (
                <ConfirmDialog
                    title={t.files.newKeyTitle(open.service.name)}
                    message={t.files.newKeyMessage}
                    action={t.files.newKeyAction}
                    onClose={close}
                    onConfirm={async () => {
                        const created = await send<CreatedServiceAccess>(
                            'POST',
                            `/files/services/${open.service.id}/key`,
                            {},
                        );
                        void queryClient.invalidateQueries({ queryKey: ['files'] });
                        setOpen({ dialog: 'key', created });
                    }}
                />
            );
        case 'revokeKey':
            return (
                <ConfirmDialog
                    title={t.files.revokeKeyTitle(open.service.name)}
                    message={t.files.revokeKeyMessage}
                    action={t.files.revokeKeyAction}
                    onClose={close}
                    onConfirm={async () => {
                        await send('DELETE', `/files/services/${open.service.id}/key`);
                        changed();
                    }}
                />
            );
        case 'deleteService':
            return (
                <ConfirmDialog
                    title={t.files.deletePipeline(open.service.name)}
                    message={t.files.deletePipelineMessage}
                    action={t.files.delete}
                    onClose={close}
                    onConfirm={async () => {
                        await send('DELETE', `/files/services/${open.service.id}`);
                        changed();
                    }}
                />
            );
        default:
            return null;
    }
}

/**
 * The pipelines, each with its limits and its key's end. While SFTP is off (`revokeOnly`) a key is
 * only revoked and a pipeline only deleted.
 */
function PipelinesCard({
    services,
    revokeOnly,
    onNew,
    onOpen,
}: {
    services: ServiceAccess[] | undefined;
    revokeOnly: boolean;
    onNew: () => void;
    onOpen: (open: Open) => void;
}) {
    const { t } = useI18n();
    const me = useMe();
    return (
        <Card
            id={anchorOf('filePipelines')}
            icon={Workflow}
            title={t.files.pipelines}
            aside={
                me.isOwner &&
                !revokeOnly && (
                    <Button tone="ink" icon={KeySquare} onClick={onNew}>
                        {t.files.newPipeline}
                    </Button>
                )
            }
            flush
        >
            {services?.length === 0 && <p className="p-5 text-body text-ink-2">{t.files.noPipelines}</p>}
            {services && services.length > 0 && (
                <div className={table.scroll}>
                    <table className={table.table}>
                        <caption className="sr-only">{t.files.pipelines}</caption>
                        <thead>
                            <tr>
                                <th scope="col" className={table.th}>
                                    {t.files.service.login}
                                </th>
                                <th scope="col" className={table.th}>
                                    {t.files.groups}
                                </th>
                                <th scope="col" className={table.th}>
                                    {t.files.limitsTitle}
                                </th>
                                <th scope="col" className={table.th}>
                                    {t.files.keyEnds}
                                </th>
                                <th scope="col" className={table.th}>
                                    <span className="sr-only">{t.files.actions}</span>
                                </th>
                            </tr>
                        </thead>
                        <tbody>
                            {services.map((service) => (
                                <ServiceRow
                                    key={service.id}
                                    service={service}
                                    revokeOnly={revokeOnly}
                                    onOpen={onOpen}
                                />
                            ))}
                        </tbody>
                    </table>
                </div>
            )}
        </Card>
    );
}

function ServiceRow({
    service,
    revokeOnly,
    onOpen,
}: {
    service: ServiceAccess;
    revokeOnly: boolean;
    onOpen: (open: Open) => void;
}) {
    const { t, format } = useI18n();
    const me = useMe();
    const ends = service.keys.map((key) => key.expiresAt).find((end) => end !== null) ?? null;
    const limits = [
        service.maxRate === null ? null : format.bitRate(service.maxRate),
        service.dailyBudget === null
            ? null
            : t.files.budget(format.bytes(service.budgetUsed), format.bytes(service.dailyBudget)),
    ].filter((limit) => limit !== null);
    const actions: MenuItem[] = [
        ...(revokeOnly
            ? []
            : [
                  {
                      label: t.files.edit,
                      icon: Pencil,
                      onSelect: () => onOpen({ dialog: 'editService', service }),
                  },
              ]),
        ...(revokeOnly || !me.isOwner
            ? []
            : [
                  {
                      label: t.files.newKey,
                      icon: KeyRound,
                      onSelect: () => onOpen({ dialog: 'newKey', service }),
                  },
              ]),
        ...(service.keys.length === 0
            ? []
            : [
                  {
                      label: t.files.revokeKey,
                      icon: ShieldOff,
                      danger: true,
                      onSelect: () => onOpen({ dialog: 'revokeKey', service }),
                  },
              ]),
        {
            label: t.files.delete,
            icon: Trash2,
            danger: true,
            onSelect: () => onOpen({ dialog: 'deleteService', service }),
        },
    ];
    return (
        <tr className={table.row}>
            <td className={table.td}>
                <span className="flex flex-wrap items-center gap-2">
                    <span className="font-mono text-ink">+{service.name}</span>
                    {!service.enabled && <Chip tone="warning">{t.files.pipelineOff}</Chip>}
                    {service.keys.length === 0 && <Chip tone="danger">{t.files.noKey}</Chip>}
                </span>
            </td>
            <td className={cn(table.td, 'text-ink-2')}>
                {service.groups.map((group) => group.name).join(', ')}
            </td>
            <td className={cn(table.td, 'text-ink-2')}>
                {limits.length === 0 ? t.files.sharedOnly : limits.join(' · ')}
            </td>
            <td className={cn(table.td, table.mono)}>
                {service.keys.length === 0
                    ? '—'
                    : ends === null
                      ? t.files.never
                      : format.timestamp(ends, { seconds: false })}
            </td>
            <td className={cn(table.td, 'w-[1%] text-right whitespace-nowrap')}>
                <Menu
                    placement="below-end"
                    items={actions}
                    label={t.files.actionsFor(service.name)}
                    buttonClassName={buttonVariants({ tone: 'ghost', size: 'icon-sm' })}
                >
                    <Ellipsis size={16} strokeWidth={1.5} aria-hidden="true" />
                </Menu>
            </td>
        </tr>
    );
}
