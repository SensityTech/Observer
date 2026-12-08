import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Activity } from 'lucide-react';
import { useState } from 'react';

import { send } from '../api/client';
import { fileSessionsQuery } from '../api/files';
import type { FileSession } from '../api/generated/FileSession';
import type { Transfer } from '../api/generated/Transfer';
import { Button } from '../components/Button';
import { Card } from '../components/Card';
import { Chip } from '../components/Chip';
import { Notice } from '../components/Notice';
import { table } from '../components/table';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { useServerNames } from '../servers/ServersChoice';
import { ConfirmDialog } from './FileDialogs';

/** Who is logged in over SFTP now, what each moved, and closing one. */
export function FileSessionsCard({ id }: { id: string }) {
    const { t, format } = useI18n();
    const words = t.files.sessions;
    const queryClient = useQueryClient();
    const sessions = useQuery(fileSessionsQuery);
    const serverNames = useServerNames();
    const [closing, setClosing] = useState<FileSession | null>(null);
    const transfer = (moved: Transfer) => words.transfer(moved.files, format.bytes(moved.bytes));

    return (
        <Card id={id} icon={Activity} title={words.title} meta={words.about} flush>
            {sessions.isError && <Notice tone="danger">{errorMessage(t, sessions.error)}</Notice>}
            {sessions.data?.length === 0 && <p className="p-5 text-body text-ink-2">{words.none}</p>}
            {sessions.data && sessions.data.length > 0 && (
                <div className={table.scroll}>
                    <table className={table.table}>
                        <caption className="sr-only">{words.title}</caption>
                        <thead>
                            <tr>
                                <th scope="col" className={table.th}>
                                    {words.login}
                                </th>
                                <th scope="col" className={table.th}>
                                    {words.address}
                                </th>
                                <th scope="col" className={table.th}>
                                    {words.servers}
                                </th>
                                <th scope="col" className={table.th}>
                                    {words.opened}
                                </th>
                                <th scope="col" className={table.th}>
                                    {words.read}
                                </th>
                                <th scope="col" className={table.th}>
                                    {words.written}
                                </th>
                                <th scope="col" className={table.th}>
                                    <span className="sr-only">{t.files.actions}</span>
                                </th>
                            </tr>
                        </thead>
                        <tbody>
                            {sessions.data.map((session) => (
                                <tr key={session.id} className={table.row}>
                                    <td className={table.td}>
                                        <span className="flex items-center gap-2">
                                            <span className="font-mono text-ink">{session.login}</span>
                                            {session.pipeline && <Chip tone="neutral">{words.pipeline}</Chip>}
                                        </span>
                                    </td>
                                    <td className={cn(table.td, table.mono)}>{session.ip}</td>
                                    <td className={cn(table.td, 'text-ink-2')}>
                                        {serverNames(session.servers)}
                                    </td>
                                    <td className={cn(table.td, table.mono)}>
                                        {format.timestamp(session.openedAt, { seconds: false })}
                                    </td>
                                    <td className={cn(table.td, 'whitespace-nowrap text-ink-2')}>
                                        {transfer(session.read)}
                                    </td>
                                    <td className={cn(table.td, 'whitespace-nowrap text-ink-2')}>
                                        {transfer(session.written)}
                                    </td>
                                    <td className={cn(table.td, 'w-[1%] text-right whitespace-nowrap')}>
                                        <Button
                                            tone="ghost"
                                            aria-label={words.closeNamed(session.login, session.ip)}
                                            onClick={() => setClosing(session)}
                                        >
                                            {words.close}
                                        </Button>
                                    </td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
            )}
            {closing && (
                <ConfirmDialog
                    title={words.closeTitle(closing.login)}
                    message={words.closeMessage}
                    action={words.close}
                    onClose={() => setClosing(null)}
                    onConfirm={async () => {
                        await send('DELETE', `/files/sessions/${closing.id}`);
                        setClosing(null);
                        void queryClient.invalidateQueries({ queryKey: fileSessionsQuery.queryKey });
                    }}
                />
            )}
        </Card>
    );
}
