import type { ConsoleRule } from '../../api/generated/ConsoleRule';
import type { FindingSeverity } from '../../api/generated/FindingSeverity';
import { addWords } from '../catalog';
import { count } from '../en';
import { formatNumber } from '../format';

export const findings = {
    title: 'Console findings',
    lead: 'What the console showed since FXServer last started that points at a fault: script errors, resources that did not start, settings FXServer refused. Read from every line, counted until the next start.',
    since: (when: string) => `since the start of ${when}`,
    noStart: 'FXServer has not started since Observer did. Its findings come with its console.',
    none: 'Nothing in the console points at a fault since FXServer last started.',
    truncated: (kept: number) =>
        `Only the first ${formatNumber('en', kept)} findings of this start are kept: more came after them.`,
    tiles: {
        errors: 'Errors',
        warnings: 'Warnings',
        notices: 'Notices',
        resources: 'Resources',
        findings: (total: number) => (total === 1 ? 'finding' : 'findings'),
        seen: (lines: number) => (lines === 1 ? 'seen once' : `seen ${formatNumber('en', lines)} times`),
        resourcesUnit: (resources: number) => (resources === 1 ? 'resource' : 'resources'),
        resourcesAbout: 'with at least one finding',
    },
    show: 'Show',
    shows: { all: 'All', error: 'Errors', warning: 'Warnings', notice: 'Notices' },
    find: 'Resource, file or command',
    byResource: 'By resource',
    list: 'Findings',
    noMatch: 'No finding matches.',
    engine: 'The server itself',
    showLine: 'Show the line',
    openChannel: 'Open the channel in Logs',
    times: (lines: number) => (lines === 1 ? 'once' : `${formatNumber('en', lines)} times`),
    last: (time: string) => `last ${time}`,
    severities: { error: 'Error', warning: 'Warning', notice: 'Notice' } satisfies Record<
        FindingSeverity,
        string
    >,
    counts: {
        error: (total: number) => count(total, { one: 'error', other: 'errors' }),
        warning: (total: number) => count(total, { one: 'warning', other: 'warnings' }),
        notice: (total: number) => count(total, { one: 'notice', other: 'notices' }),
    } satisfies Record<FindingSeverity, (findings: number) => string>,
    rules: {
        scriptError: {
            name: 'Script error',
            about: 'A Lua error at this line stopped what the thread was doing.',
        },
        scriptLoad: {
            name: 'Script not loaded',
            about: 'A script the manifest lists that FXServer could not read or load.',
        },
        resourceStartFailed: { name: 'Did not start', about: 'FXServer could not start this resource.' },
        logAlert: {
            name: 'Log alert',
            about: 'An alert rule of the log channels matched lines this resource wrote, in the channel named. The lines are on the Logs page.',
        },
        resourceNotFound: {
            name: 'Not found',
            about: 'A resource asked for by name that FXServer does not have.',
        },
        commandTaken: {
            name: 'Command taken',
            about: 'A command registered under a name already taken.',
        },
        noRuntime: {
            name: 'No runtime',
            about: 'A file listed as a script that no runtime reads, such as a JSON file among server scripts.',
        },
        stateBagTooLarge: {
            name: 'State bag too large',
            about: 'A replicated state bag key or value longer than FXServer advises.',
        },
        deprecatedNative: {
            name: 'Deprecated native',
            about: 'A native that FXServer says has no effect any more.',
        },
        nativeArgument: {
            name: 'Wrong argument',
            about: 'A native called with an argument of a type it does not take.',
        },
        streamFolder: {
            name: "Old 'stream/' folder",
            about: "FiveM Enhanced asks for 'stream_enhanced/' in its place.",
        },
        dataFileMissing: {
            name: 'Data file missing',
            about: 'A data file the manifest lists that is not in the resource.',
        },
        poolSize: {
            name: 'Pool size refused',
            about: 'A request to grow this pool, which FXServer does not allow.',
        },
        configCommand: {
            name: 'Config line refused',
            about: 'A line of the cfg FXServer could not run.',
        },
        listingUnreachable: {
            name: 'Not on the server list',
            about: "Cfx.re's server list could not reach the server, so players may not find it there.",
        },
        licenseMissing: {
            name: 'No licence key',
            about: 'FXServer refuses to run without a valid sv_licenseKey.',
        },
    } satisfies Record<ConsoleRule, { name: string; about: string }>,
    footnote:
        'Observer reads the lines FXServer prints, for FiveM Legacy and RedM as for FiveM Enhanced. A line no rule knows is left alone: the console holds every one.',
};

addWords({ findings });
