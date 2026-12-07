import { useMutation } from '@tanstack/react-query';
import { CircleCheck, ExternalLink, FileText, FolderPlus, LoaderCircle } from 'lucide-react';
import { useId, useRef, useState, type ReactNode, type Ref } from 'react';

import { ApiError } from '../api/client';
import type { Edition } from '../api/generated/Edition';
import type { FolderReport } from '../api/generated/FolderReport';
import type { NewServerCheck } from '../api/generated/NewServerCheck';
import type { NewServerReport } from '../api/generated/NewServerReport';
import { checkNewServer, createServer } from '../api/serverSetup';
import { Button } from '../components/Button';
import { PasswordField, TextField } from '../components/Field';
import { Notice } from '../components/Notice';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { FolderField } from './FolderField';
import { LICENCE_PORTAL, newServerInput, refusedFor, type NewServerInput } from './newServer';
import { folderName } from './paths';
import type { Checked } from './state';
import { StepActions } from './StepActions';
import { StepPage } from './StepPage';

/**
 * A server made from nothing: the folder Observer writes it in, checked as it is chosen, the port
 * and players its cfg sets, and the licence key, which goes in the cfg alone. Once written, the
 * setup goes on with that folder as with a server found.
 */
export function NewServerStep({
    titleRef,
    banner,
    modes,
    edition,
    onBack,
    onCreated,
}: {
    titleRef: Ref<HTMLHeadingElement>;
    banner?: ReactNode;
    /** The choice between a server of the machine and a new one. */
    modes: ReactNode;
    edition: Edition;
    onBack: () => void;
    onCreated: (dataPath: string, report: FolderReport) => void;
}) {
    const { t } = useI18n();
    const words = t.serverSetup.folder.newServer;
    const formId = useId();
    const [path, setPath] = useState('');
    const [port, setPort] = useState('30120');
    const [players, setPlayers] = useState('48');
    const [key, setKey] = useState('');
    // What the last try to create showed wrong in the form, until the field is changed.
    const [shown, setShown] = useState<Partial<Record<keyof NewServerInput, true>>>({});
    const input = newServerInput({ path, port, players, key });

    // Checks sent one after the other may be answered in any order: only the last one sent counts.
    const lastCheck = useRef<NewServerCheck | null>(null);
    const [checked, setChecked] = useState<Checked<NewServerCheck, NewServerReport> | null>(null);
    const check = useMutation({
        mutationFn: checkNewServer,
        onMutate: (request) => {
            lastCheck.current = request;
        },
        onSuccess: (report, request) => {
            if (request === lastCheck.current) {
                setChecked({ request, report });
            }
        },
    });
    const checkNow = (dataPath: string) => {
        if (dataPath.trim() !== '') {
            check.mutate({ dataPath: dataPath.trim(), port: input.port ?? 0 });
        }
    };
    // The folder's verdict holds for the path checked; the port's for the port checked with it.
    const report = checked !== null && checked.request.dataPath === path.trim() ? checked.report : null;
    const portReport = report !== null && checked?.request.port === input.port ? report : null;

    const create = useMutation({
        mutationFn: () =>
            createServer({
                dataPath: path.trim(),
                edition,
                port: input.port ?? 0,
                maxClients: input.players ?? 0,
                licenceKey: key.trim(),
            }),
        onSuccess: (created) => {
            setKey('');
            onCreated(path.trim(), created);
        },
        onError: () => checkNow(path),
    });
    const refused = create.error instanceof ApiError ? create.error : null;
    const folderProblem = report?.problem ?? refusedFor(create.error, 'folder', words.problems);
    const folderError =
        folderProblem !== null
            ? folderProblem === 'invalidPath' && report?.pathProblem != null
                ? t.server.problems[report.pathProblem]
                : words.problems[folderProblem]
            : shown.path && input.path === null
              ? words.pathMissing
              : undefined;
    const portProblem = portReport?.portProblem ?? refusedFor(create.error, 'port', words.portProblems);
    const portError =
        portProblem !== null
            ? words.portProblems[portProblem]
            : shown.port && input.port === null
              ? words.portRange
              : undefined;
    const playersRefused = refused?.code === 'new_server_refused' && refused.params.maxClients !== undefined;
    const playersError =
        playersRefused || (shown.players && input.players === null) ? words.playersRange : undefined;
    const keyError =
        refused?.code === 'invalid_licence_key'
            ? errorMessage(t, refused)
            : shown.key && input.key === null
              ? words.keyMissing
              : undefined;
    // A refusal the fields do not say goes above the form.
    const otherError =
        create.error !== null &&
        !(refused?.code === 'new_server_refused' || refused?.code === 'invalid_licence_key')
            ? errorMessage(t, create.error)
            : null;

    const submit = () => {
        const missing = (Object.keys(input) as (keyof NewServerInput)[]).filter(
            (field) => input[field] === null,
        );
        setShown(Object.fromEntries(missing.map((field) => [field, true])));
        if (missing.length === 0 && report?.problem == null && portReport?.portProblem == null) {
            create.mutate();
        }
    };
    const changed = (field: keyof NewServerInput) => {
        setShown((current) => ({ ...current, [field]: undefined }));
        create.reset();
    };

    return (
        <StepPage
            step="folder"
            titleRef={titleRef}
            title={t.serverSetup.headings.folder}
            lead={words.lead}
            banner={banner}
            actions={
                <StepActions onBack={onBack}>
                    <Button
                        type="submit"
                        form={formId}
                        tone="ink"
                        icon={FolderPlus}
                        pending={create.isPending}
                    >
                        {words.create}
                    </Button>
                </StepActions>
            }
        >
            <div className="flex max-w-250 flex-col gap-7 max-md:gap-5">
                {modes}
                {otherError !== null && <Notice tone="danger">{otherError}</Notice>}
                <form
                    id={formId}
                    noValidate
                    className="flex flex-col gap-5"
                    onSubmit={(event) => {
                        event.preventDefault();
                        submit();
                    }}
                >
                    <FolderField
                        label={words.label}
                        hint={words.hint}
                        value={path}
                        error={folderError}
                        onChange={(value) => {
                            setPath(value);
                            changed('path');
                        }}
                        onChoose={checkNow}
                    />
                    <div aria-live="polite" className="empty:hidden">
                        {path.trim() !== '' && report === null && check.isPending && (
                            <span className="flex items-center gap-2 text-small text-ink-3">
                                <LoaderCircle
                                    size={14}
                                    strokeWidth={1.5}
                                    className="animate-spin"
                                    aria-hidden="true"
                                />
                                {words.checking}
                            </span>
                        )}
                        {report !== null && report.problem === null && (
                            <p className="flex items-start gap-2 text-body text-ink-2">
                                <CircleCheck
                                    size={16}
                                    strokeWidth={1.5}
                                    className="mt-0.5 flex-none text-success"
                                    aria-hidden="true"
                                />
                                {report.exists ? words.exists : words.made(folderName(path.trim()))}
                            </p>
                        )}
                    </div>
                    <div className="grid gap-5 md:grid-cols-2">
                        <TextField
                            label={words.port}
                            hint={words.portHint}
                            value={port}
                            error={portError}
                            inputMode="numeric"
                            autoComplete="off"
                            inputClassName="font-mono"
                            onChange={(event) => {
                                setPort(event.target.value);
                                changed('port');
                            }}
                            onBlur={() => checkNow(path)}
                        />
                        <TextField
                            label={words.players}
                            hint={words.playersHint}
                            value={players}
                            error={playersError}
                            inputMode="numeric"
                            autoComplete="off"
                            inputClassName="font-mono"
                            onChange={(event) => {
                                setPlayers(event.target.value);
                                changed('players');
                            }}
                        />
                    </div>
                    {portReport?.portHolder != null && input.port !== null && (
                        <Notice tone="warning" live={false}>
                            {t.serverSetup.folder.portTaken(input.port, portReport.portHolder, false)}
                        </Notice>
                    )}
                    <PasswordField
                        label={words.key}
                        hint={words.keyHint}
                        value={key}
                        error={keyError}
                        autoComplete="off"
                        inputClassName="font-mono"
                        onChange={(event) => {
                            setKey(event.target.value);
                            changed('key');
                        }}
                        below={
                            <a
                                href={LICENCE_PORTAL}
                                target="_blank"
                                rel="noreferrer noopener"
                                className="inline-flex items-center gap-1 self-start text-small font-medium text-ink underline-offset-2 hover:underline max-md:min-h-11"
                            >
                                {words.portal}
                                <ExternalLink size={12} strokeWidth={1.75} aria-hidden="true" />
                            </a>
                        }
                    />
                </form>
                <section className="flex flex-col gap-3">
                    <h2 className="eyebrow">{words.writes}</h2>
                    <ul className="card flex flex-col p-0">
                        <Written name="server.cfg">
                            {words.cfg}
                            {edition === 'redm' && ` ${words.game}`}
                        </Written>
                        <Written name="resources/[local]/observer_example/">{words.example}</Written>
                    </ul>
                </section>
            </div>
        </StepPage>
    );
}

/** A file or folder Observer writes, with what it holds. */
function Written({ name, children }: { name: string; children: ReactNode }) {
    return (
        <li className="flex items-start gap-3 border-b border-line px-5 py-3.5 last:border-b-0 max-md:px-4">
            <FileText
                size={16}
                strokeWidth={1.5}
                className="mt-0.5 flex-none text-ink-3"
                aria-hidden="true"
            />
            <span className="flex min-w-0 flex-col gap-0.5">
                <b className="font-mono text-ui font-semibold [overflow-wrap:anywhere] text-ink">{name}</b>
                <span className="text-small text-ink-2">{children}</span>
            </span>
        </li>
    );
}
