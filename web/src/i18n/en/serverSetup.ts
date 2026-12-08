import type { CfgFileProblem } from '../../api/generated/CfgFileProblem';
import type { CfgFileState } from '../../api/generated/CfgFileState';
import type { Edition } from '../../api/generated/Edition';
import type { EditionClue } from '../../api/generated/EditionClue';
import type { EndpointProtocol } from '../../api/generated/EndpointProtocol';
import type { FindingKind } from '../../api/generated/FindingKind';
import type { FindingParams } from '../../api/generated/FindingParams';
import type { FolderProblem } from '../../api/generated/FolderProblem';
import type { Game } from '../../api/generated/Game';
import type { LicenceState } from '../../api/generated/LicenceState';
import type { NewFolderProblem } from '../../api/generated/NewFolderProblem';
import type { OneSync } from '../../api/generated/OneSync';
import type { PortProblem } from '../../api/generated/PortProblem';
import type { ServerProgram } from '../../api/generated/ServerProgram';
import type { Severity } from '../../api/generated/Severity';
import type { LaunchStep, SetupStep } from '../../setup/state';
import { addWords } from '../catalog';
import { count, list } from '../en';
import { formatNumber, plural } from '../format';

/** An endpoint a finding names: `the TCP endpoint 0.0.0.0:30120`. */
const endpointOf = ({ protocol, address }: FindingParams) => {
    const name = protocol === 'udp' ? 'UDP' : 'TCP';
    return address === undefined ? `a ${name} endpoint` : `the ${name} endpoint ${address}`;
};

// What a finding of the cfg says; the panel shows its file and line beside it.
const cfgFindings = {
    noEndpoint: () =>
        'Adds no endpoint: FXServer would listen nowhere, so neither players nor Observer could reach it.',
    endpointInvalid: (params) => `Adds ${endpointOf(params)}, which is not one ip:port address.`,
    endpointOnPanel: (params) =>
        `Adds ${endpointOf(params)} on the panel's port: FXServer and Observer cannot both listen there.`,
    endpointOnOtherServer: (params) =>
        `Adds ${endpointOf(params)}, which the server ${params.server ?? ''} adds too: only one of them can listen there.`,
    endpointUnpaired: (params) =>
        `Adds ${endpointOf(params)} without its ${params.protocol === 'udp' ? 'TCP' : 'UDP'} twin: players cannot connect.`,
    endpointDuplicate: (params) => `Adds ${endpointOf(params)} again.`,
    endpointReserved: (params) =>
        `Adds ${endpointOf(params)} among txAdmin's ports, 40120 to 40150: fine under Observer, but a txAdmin running on this host takes them.`,
    portInUse: (params) =>
        `Adds ${endpointOf(params)} on a port FXServer cannot listen on now: another program holds it, or the system reserves it.`,
    startsMonitor: (params) =>
        `Starts txAdmin's ${params.name ?? ''} resource, which only runs under txAdmin.`,
    setsServerMode: () => "Sets txAdminServerMode: FXServer starts txAdmin's monitor resource by itself.",
    setsMonitorMode: () => 'Sets monitorMode, which only txAdmin reads.',
    setsObserverConvar: (params) =>
        `Sets ${params.name ?? ''}, which Observer sets at each launch: Observer's value wins.`,
    plusCommand: (params) => `Writes ${params.name ?? ''}, which FXServer only reads on its command line.`,
    licenceMissing: () => 'Sets no licence key: FXServer stops at start.',
    licenceUnusable: (params) =>
        params.licence === 'placeholder'
            ? 'Sets a placeholder for the licence key: FXServer stops at start.'
            : 'Sets a licence key that does not look like one Cfx.re gives.',
    maxClientsInvalid: (params) => `Sets sv_maxclients to ${params.value ?? ''}, outside 1 to 2048.`,
    maxClientsNeedOneSync: (params) =>
        `Allows ${count(params.count ?? 0, { one: 'player', other: 'players' })}: more than 32 needs OneSync on.`,
    gameInvalid: (params) => `Sets gamename to ${params.value ?? ''}, neither gta5 nor rdr3.`,
    gameTwice: (params) => `Sets gamename again, to ${params.value ?? ''}.`,
    gameMismatch: (params) =>
        params.value === undefined
            ? 'Sets no gamename, so FXServer runs GTA V, not RedM.'
            : `Sets gamename to ${params.value}, another game than this server's edition runs.`,
    noEffectOnEnhanced: (params) =>
        `Sets ${params.name ?? ''}, which does nothing on FiveM Enhanced${params.instead === undefined ? '' : `: Cfx.re points to ${params.instead}`}.`,
    removedOnEnhanced: (params) =>
        `Runs ${params.name ?? ''}, which FiveM Enhanced no longer has${params.instead === undefined ? '' : `: use ${params.instead} instead`}.`,
    poolFixedOnEnhanced: (params) =>
        `Grows the pool ${params.name ?? ''}, which FiveM Enhanced does not grow.`,
    endpointsOnEnhanced: (params) =>
        `Adds a second ${params.protocol === 'udp' ? 'UDP' : 'TCP'} endpoint, ${params.address ?? ''}: FiveM Enhanced takes one of each.`,
    gameBuildOnEnhanced: (params) =>
        `Sets sv_enforceGameBuild to ${params.value ?? ''}: FiveM Enhanced runs the latest game build, or the base game with 1.`,
    resourceMissing: (params) =>
        `Starts ${params.name ?? ''}, which is no resource of the server folder or of the build.`,
    resourceMissingMore: (params) =>
        `Starts ${count(params.count ?? 0, { one: 'more resource that is', other: 'more resources that are' })} missing.`,
    execMissing: (params) => `Runs ${params.target ?? ''}, which cannot be read.`,
    execOutside: (params) =>
        `Runs ${params.target ?? ''}, outside the server folder: FXServer runs it, Observer did not check it.`,
    execResource: (params) =>
        `Runs ${params.target ?? ''} from a resource: FXServer runs it, Observer did not check it.`,
    execTooDeep: (params) =>
        `Runs ${params.target ?? ''}, more than 5 files deep: FXServer runs it, Observer did not check it.`,
    execRepeated: (params) =>
        `Runs ${params.target ?? ''} again: FXServer runs it each time, and a loop never ends.`,
    editedByTxAdmin: (params) =>
        `Holds ${count(params.count ?? 0, { one: 'line', other: 'lines' })} txAdmin commented out: Observer leaves them as they are.`,
} satisfies Record<FindingKind, (params: FindingParams) => string>;

export const serverSetup = {
    title: 'Server setup',
    steps: 'Setup steps',
    stepNames: {
        edition: 'Edition',
        folder: 'Server folder',
        cfg: 'Config file',
        build: 'FXServer build',
        start: 'Review and start',
    } satisfies Record<SetupStep, string>,
    stepHints: {
        edition: 'FiveM Legacy, Enhanced or RedM',
        folder: 'Pick one Observer found, or a new one',
        cfg: 'Read from the folder',
        build: 'Install one, or import yours',
        start: 'Nothing runs before this',
    } satisfies Record<SetupStep, string>,
    stepOf: (step: number, total: number, name: string) =>
        `Step ${formatNumber('en', step)} of ${formatNumber('en', total)} · ${name}`,
    stepCount: (step: string, total: string) => `Step ${step} of ${total}`,
    headings: {
        edition: 'Which game does your server run?',
        folder: 'Which server should Observer run?',
        cfg: 'Choose the config file',
        build: 'Pick the FXServer build',
        start: 'Review and start',
    } satisfies Record<SetupStep, string>,
    later: 'Set up later',
    leave: 'Back to the panel',
    promise:
        'Observer runs your server where it is. It copies nothing into the folder, and changes your cfg only to write a licence key you give it.',
    promiseNew:
        'Observer writes a new server only in the empty folder you name: its server.cfg and one example resource. It downloads nothing.',
    said: { passed: 'done', failed: 'failed' },
    back: 'Back',
    continue: 'Continue',
    changedElsewhere:
        'The launch settings were changed in another session since the setup opened. Start again from them, then make your changes again.',
    startAgain: 'Start again from the saved settings',
    edition: {
        lead: 'Each edition has its own server program and its own builds. Observer keeps the one you pick: only this setup changes it.',
        legend: 'Edition',
        selected: 'Selected',
        earlyAccess: 'Early access',
        games: {
            fivemLegacy: 'GTA V',
            fivemEnhanced: 'GTA V Enhanced',
            redm: 'Red Dead Redemption 2',
        } satisfies Record<Edition, string>,
        about: {
            fivemLegacy: 'What most FiveM servers run today.',
            fivemEnhanced: 'FiveM for GTAV Enhanced, on a server of its own.',
            redm: 'FXServer, with gamename rdr3 in the cfg.',
        } satisfies Record<Edition, string>,
        onesync: {
            fivemLegacy: 'OneSync off, on or legacy',
            fivemEnhanced: 'OneSync on',
            redm: 'OneSync off, on or legacy',
        } satisfies Record<Edition, string>,
        changes: 'What changes with FiveM Enhanced',
        rows: [
            {
                name: 'Server program',
                text: "cfx-server, with builds numbered apart from FXServer's, which stay where they are.",
            },
            { name: 'OneSync', text: 'On, its only mode.' },
            {
                name: 'Server ids',
                text: 'An id passes to the next player as soon as one leaves. Kicks and messages check the licence before they act.',
            },
            {
                name: 'Your cfg',
                text: 'The config file step names what Enhanced reads otherwise: dead convars, a second endpoint, a game build.',
            },
        ],
        access: "Cfx.re has FiveM Enhanced in early access. On Windows, Observer installs cfx-server builds signed by Rockstar Games, as it does FXServer's. On Linux it lists them but installs none yet: what their archive holds was never checked.",
        running: (from: string, to: string) =>
            `FXServer runs ${from} now. Stop it before you move this server to ${to}: the two never share a build.`,
    },
    folder: {
        searching:
            'Observer is looking in the usual places on this machine: your home folder and the root of each drive.',
        found: (servers: number) =>
            servers === 0
                ? 'Observer looked in the usual places on this machine and found no server. Point it at yours below.'
                : `Observer looked in the usual places on this machine and found ${count(servers, { one: 'server', other: 'servers' })}. Pick one, or point it somewhere else.`,
        searchStopped:
            'The search stopped before it looked everywhere: if yours is missing, browse to it or type its path.',
        searchFailed: (reason: string) => `Observer could not search this machine. ${reason}`,
        foundHere: 'Found on this machine',
        servers: 'Servers found',
        selected: 'Selected',
        resourceCount: (resources: number, truncated: boolean) =>
            `${truncated ? 'At least ' : ''}${count(resources, { one: 'resource', other: 'resources' })}`,
        onesync: {
            off: 'OneSync off',
            on: 'OneSync on',
            legacy: 'OneSync legacy',
        } satisfies Record<OneSync, string>,
        usedByTxAdmin: 'In a txAdmin profile',
        clues: {
            cfxServer: 'cfx-server.exe lies in the folder.',
            gamename: 'The cfg sets gamename rdr3.',
            fxServer: 'FXServer.exe lies in the folder.',
            streamEnhanced: 'A resource has a stream_enhanced folder, which FiveM Enhanced alone reads.',
            nothing: 'No cfx-server.exe, no stream_enhanced folder, and no gamename rdr3.',
        } satisfies Record<EditionClue, string>,
        holdsBuild: {
            cfxServer: 'Holds a cfx-server build',
            fxServer: 'Holds an FXServer build',
        } satisfies Record<ServerProgram, string>,
        otherEdition: (clue: string, found: string, picked: string) =>
            `${clue} This folder runs ${found}, and the edition you picked is ${picked}.`,
        switchTo: (edition: string) => `Switch to ${edition}`,
        buildHere:
            "This folder holds an FXServer build beside your resources. The build step offers to import it: Observer copies the build's own files, the ones Cfx.re's archive holds, and nothing of your resources or cfg.",
        port: (port: number) => `Port ${formatNumber('en', port, { useGrouping: false })}`,
        portInUse: (port: number, program: string | null) =>
            `Port ${formatNumber('en', port, { useGrouping: false })} ${program === null ? 'in use' : `taken by ${program}`}`,
        portTaken: (port: number, holder: { program: string | null; fxServer: boolean }, txAdmin: boolean) =>
            holder.fxServer
                ? txAdmin
                    ? `FXServer already listens on port ${formatNumber('en', port, { useGrouping: false })}, and txAdmin is set up for this server. Stop it in txAdmin before the first start here, or both will fight for the port.`
                    : `Another FXServer already listens on port ${formatNumber('en', port, { useGrouping: false })}. Stop it before the first start here, or both will fight for the port.`
                : `${holder.program ?? 'Another program'} already listens on port ${formatNumber('en', port, { useGrouping: false })}: FXServer cannot start on it until that program lets it go.`,
        elsewhere: 'Or a folder elsewhere',
        label: 'Server data folder',
        placeholder: 'Start typing a path',
        hint: 'The folder that holds your resources folder and your server.cfg. Observer lists the folders on this machine as you type.',
        browse: 'Browse…',
        rescan: 'Rescan',
        continueWith: (name: string) => `Continue with ${name}`,
        keys: { tab: 'Tab', enter: 'Enter', up: '↑', down: '↓' },
        complete: 'complete',
        move: 'move',
        chooseAndCheck: 'choose and check',
        suggestions: 'Folders',
        shown: (folders: number, truncated: boolean) =>
            truncated
                ? `The first ${count(folders, { one: 'folder', other: 'folders' })}: keep typing to narrow them.`
                : count(folders, { one: 'folder', other: 'folders' }),
        noMatch: 'No folder here starts with this.',
        kinds: {
            server: 'Server folder',
            txAdminData: 'txAdmin data',
            unreadable: 'Observer may not read it',
        },
        serverDetail: (resources: number | null, cfg: string | null) =>
            [resources === null ? null : count(resources, { one: 'resource', other: 'resources' }), cfg]
                .filter((part) => part !== null)
                .join(' · '),
        txAdminDetail: 'not a server folder',
        folderDetail: (folders: number, serverInside: boolean) =>
            `${count(folders, { one: 'folder', other: 'folders' })}${serverInside ? ' · holds a server below' : ''}`,
        link: 'link',
        browser: {
            label: 'Folders of this machine',
            typeInstead: 'Type a path instead',
            up: 'Up one folder',
            current: 'Current folder',
            filter: 'Filter folders',
            filterPlaceholder: 'Filter',
            places: 'Places',
            home: 'Home',
            found: 'Servers found',
            folders: (name: string) => `Folders in ${name}`,
            open: (name: string) => `Open ${name}`,
            holdsServer: 'holds a server',
            showSuggestion: 'Show it',
            reading: 'Reading the folder',
            empty: 'No folder here.',
            noMatch: 'No folder here matches the filter.',
            truncated: 'Only the first 200 folders are listed: type the path to reach the others.',
            selection: 'Selected folder',
            selected: 'Selected',
            checking: 'Checking the folder',
            resources: 'Resources',
            inCategories: (categories: number) =>
                `in ${count(categories, { one: 'category', other: 'categories' })}`,
            cfgCount: 'Config files',
            cfgFirst: (name: string) => `${name} first`,
            use: 'Use this folder',
        },
        problems: {
            invalidPath: 'This path cannot be used.',
            missing: 'Nothing is at this path.',
            notAFolder: 'This is a file, not a folder.',
            unreadable: 'Observer cannot list this folder: check its permissions.',
            insideObserver: "This is Observer's data folder, or inside it: use your server's folder.",
            isResources: 'This is the resources folder: use the folder that holds it.',
            noResources: 'This folder holds no resources folder.',
            emptyResources: 'Its resources folder holds no resource.',
        } satisfies Record<FolderProblem, string>,
        suggestion: 'A folder nearby holds a server:',
        useSuggestion: 'Use this folder',
        accepted: 'FXServer can run from this folder',
        countStopped:
            'Observer stopped counting at 250 categories or 5,000 files and folders: the folder holds more.',
        withoutManifestCount: 'Without a manifest',
        skipped: 'FXServer does not start them',
        withoutManifest: (names: string[]) =>
            `Without fxmanifest.lua or __resource.lua, FXServer does not start ${list(names)}.`,
        cfgFiles: 'Config files found',
        noCfgFile: 'No cfg was found at the root or one folder down: name yours in the next step.',
        modes: { existing: 'A server on this machine', new: 'A new server' },
        modeLabel: 'Which server',
        newServer: {
            lead: 'Observer writes a server from nothing in an empty folder: a server.cfg and one example resource. The config file step then takes your licence key, and FXServer comes with the build you pick after it. Observer downloads nothing else.',
            label: 'Folder of the new server',
            hint: 'An empty folder, or a new one inside a folder that exists. Observer lists the folders on this machine as you type.',
            port: 'Port',
            portHint: 'Players connect on it, over TCP and UDP.',
            players: 'Players',
            playersHint: '1 to 2,048. More than 32 need OneSync, which you set at the last step.',
            checking: 'Checking the folder',
            exists: 'This folder is empty: Observer writes the server in it.',
            made: (name: string) => `Observer makes the folder ${name} and writes the server in it.`,
            writes: 'What Observer writes',
            cfg: 'The endpoints on your port, the players, and the resources it starts: chat, which comes with the build, and the example. The licence key goes in at the next step.',
            example:
                'Prints the events Observer raises, for your own resources to follow. Remove it once yours do.',
            game: 'gamename rdr3, which RedM needs.',
            create: 'Create the server',
            problems: {
                invalidPath: 'This path cannot be used.',
                parentMissing:
                    'The folder above it does not exist: Observer makes one folder, not the ones above it.',
                notAFolder: 'This is a file, not a folder.',
                link: 'This is a link to a folder elsewhere: name the folder itself.',
                notEmpty: 'This folder holds files already: pick an empty one, or a new name.',
                unreadable: 'Observer cannot read this folder or the one above it: check their permissions.',
                insideObserver: "This is one of Observer's own folders, or inside one: pick another place.",
            } satisfies Record<NewFolderProblem, string>,
            portProblems: {
                invalid: 'Port 0 is no port players can connect on.',
                panel: "This is the panel's port: pick another.",
                reserved: "Ports 40120 to 40150 are txAdmin's: pick another.",
            } satisfies Record<PortProblem, string>,
            pathMissing: 'Name the folder of the new server.',
            portRange: 'A port is a number from 1 to 65,535.',
            playersRange: 'Between 1 and 2,048.',
        },
    },
    cfg: {
        lead: 'FXServer starts from one cfg, which runs the others. Open a file to see what it sets: Observer only reads it, but for a licence key you give it, and fixes are made in your files.',
        browser: {
            label: 'Files of the server folder',
            tree: 'Folders and files',
            side: 'What the chosen cfg runs and sets',
            filter: 'Filter files',
            onlyCfg: 'Only config files',
            empty: 'This folder is empty.',
            noMatch: 'No file matches.',
            truncated: 'Only the first 500 entries are listed.',
            cannotOpen: 'Observer does not open this folder.',
            neverRead: 'never read',
            withheld: 'It holds secrets or belongs to FXServer or Observer: Observer never opens it.',
            link: 'A link, which Observer does not follow',
            runs: 'Runs',
            pick: 'Open a config file in the tree.',
            lines: (lines: number) => count(lines, { one: 'line', other: 'lines' }),
            hidden: 'Secrets hidden',
            secret: 'a secret, hidden by Observer',
            text: (file: string) => `${file}, as Observer reads it`,
            longFile: 'Only the first 2,000 lines are shown.',
            runBy: (file: string) =>
                `${file} runs this file. FXServer starts from the first file of the chain.`,
            openMain: (file: string) => `Open ${file}`,
            chain: 'Runs, in order',
            typeInstead: 'Type the path instead',
        },
        label: 'Config file',
        hint: 'Relative to the server folder, such as server.cfg or configs/live.cfg.',
        checkAgain: 'Check again',
        checking: 'Reading the cfg',
        notChecked: 'Check the cfg to go on.',
        blocked: 'Fix what blocks in the cfg, then check again.',
        problems: {
            invalidPath: 'This path cannot be used.',
            missing: 'No file is at this path in the server folder.',
            notAFile: 'This is a folder, not a file.',
            unreadable: 'Observer cannot read this file: check its permissions.',
            tooLarge: 'This file is over 1 MB, more than a cfg ever holds.',
        } satisfies Record<CfgFileProblem, string>,
        folderRefused: 'The server folder no longer passes its check: go back to it.',
        files: 'Files',
        fileStates: {
            read: 'Read',
            missing: 'Missing',
            outside: 'Outside the folder, not checked',
            resource: 'In a resource, not checked',
            tooDeep: 'Too deep, not checked',
            repeated: 'Run again',
            tooLarge: 'Over 1 MB, not checked',
            tooMany: 'Past 32 files, not checked',
        } satisfies Record<CfgFileState, string>,
        facts: 'What the cfg sets',
        game: 'Game',
        games: { gta5: 'GTA V', rdr3: 'RedM' } satisfies Record<Game, string>,
        defaultGame: 'GTA V, as FXServer runs without gamename',
        endpoints: 'Endpoints',
        protocols: { tcp: 'TCP', udp: 'UDP' } satisfies Record<EndpointProtocol, string>,
        slots: 'Slots',
        onesync: 'OneSync',
        hostname: 'Hostname',
        licence: 'Licence key',
        licenceForm: {
            title: 'Add the licence key',
            about: (file: string) =>
                `FXServer needs a key from Cfx.re to start. Observer writes it in ${file}, keeps the file as it was, and shows the key nowhere.`,
            key: 'Key from Cfx.re',
            write: 'Write it in the cfg',
            portal: 'Get a key on the Cfx.re portal',
            written: (file: string) => `The key is in ${file}.`,
        },
        licences: {
            set: 'Set',
            missing: 'Missing',
            placeholder: 'Placeholder',
            malformed: 'Not a Cfx.re key',
            unknown: 'Not found: it may be in a cfg Observer did not check',
        } satisfies Record<LicenceState, string>,
        notSet: 'Not set',
        none: 'None',
        findings: 'Findings',
        severities: { blocking: 'Blocking', warning: 'Warning', note: 'Note' } satisfies Record<
            Severity,
            string
        >,
        groups: {
            blocking: (value: number) => `Blocking · ${formatNumber('en', value)}`,
            warning: (value: number) =>
                `${plural('en', value, { one: 'Warning', other: 'Warnings' })} · ${formatNumber('en', value)}`,
            note: (value: number) =>
                `${plural('en', value, { one: 'Note', other: 'Notes' })} · ${formatNumber('en', value)}`,
        } satisfies Record<Severity, (value: number) => string>,
        clean: 'Nothing in the cfg works against Observer.',
        argument: (number: number) => `Extra argument ${formatNumber('en', number)} of the launch settings`,
        kinds: cfgFindings,
    },
    build: {
        lead: 'The FXServer build Observer starts. Install the one Cfx.re recommends, or import a folder of FXServer you already have.',
        leadLatest:
            'The cfx-server build Observer starts. Install the one Cfx.re lists, or import a folder of cfx-server you already have.',
        selectedBuild: 'Selected build',
        selected: 'Selected',
        startsFromIt: 'FXServer starts from this build.',
        recommendedBuild: 'Recommended build',
        recommendedFor: (platform: string) => `The build Cfx.re recommends for ${platform} servers.`,
        none: 'No build is selected yet.',
        unknown: 'The builds are not known while the live link is down.',
        install: 'Install',
        catalogLoading: 'Reading the builds Cfx.re lists.',
        catalogFailed:
            'The builds Cfx.re lists could not be read: import a folder instead, or try again later.',
        catalogUnreadable:
            'Cfx.re changed the pages Observer reads its builds from, and this version of Observer cannot read them: import a folder instead.',
        noRecommended: 'Cfx.re recommends no build for this system right now: import a folder instead.',
        recommendedInstalled: (build: string) =>
            `The build Cfx.re recommends, ${build}, is installed already: use it below.`,
        latestBuild: 'Latest build',
        inFolder: 'In your server folder',
        inFolderBadge: 'Recommended here',
        inFolderDetail: (path: string) =>
            `An FXServer build lies in ${path}. Observer copies its own files into its builds: your resources and cfg stay where they are.`,
        importThis: 'Import this build…',
        before: 'Before the first start',
        checkAgain: 'Check again',
        vcInstalled: (version: string) => `Visual C++ Redistributable ${version} installed`,
        vcEnough: 'The x64 runtime cfx-server needs, from Visual C++ 2017 on.',
        vcMissing: 'Visual C++ Redistributable missing',
        vcTooOld: (version: string) => `Visual C++ Redistributable ${version} too old`,
        vcNeeded:
            "cfx-server needs Microsoft's Visual C++ 2017 Redistributable for x64, or a later one: install it from Microsoft, then check again.",
        pathsShort: 'Paths short enough',
        pathsShortDetail: "The builds folder leaves a build's deepest files under Windows' 260 characters.",
        pathsLong: 'Paths too long',
        pathsLongDetail: (length: string) =>
            `The builds folder's path is ${length} characters long: a build's deepest files would pass Windows' 260. Move Observer's data folder to a shorter path.`,
        writable: 'Builds folder writable',
        writableDetail: 'Observer can write in the folder of the cfx-server builds.',
        notWritable: 'Builds folder not writable',
        notWritableDetail:
            'Observer cannot write in the folder of the cfx-server builds: give its account that right, then check again.',
        latestFor: (platform: string) => `The one cfx-server build Cfx.re lists for ${platform} servers.`,
        noLatest: 'Cfx.re lists no cfx-server build for this system right now: import a folder instead.',
        latestInstalled: (build: string) =>
            `The build Cfx.re lists, ${build}, is installed already: use it below.`,
        moving: 'Observer is moving to the builds of cfx-server.',
        installed: 'Installed builds',
        use: (build: string) => `Use build ${build}`,
        otherWays: 'Other ways',
        change: 'Change the build',
        importTitle: 'Import a build you have',
        importDetail: "A folder of FXServer, copied into Observer's own.",
        choose: 'Choose…',
        anotherTitle: 'Another build',
        anotherDetail: 'Every build Cfx.re lists, on the FXServer builds page.',
        latestIs: (build: string) => `The latest is ${build}, newer than the recommended one.`,
        seeAll: 'See all',
        goesOn: 'The install goes on if you leave this page.',
        skip: 'Skip for now',
    },
    start: {
        how: 'How FXServer starts',
        lead: 'How FXServer starts, then what it starts from.',
        summary: 'Summary',
        folder: 'Server folder',
        cfg: 'Config file',
        build: 'Build',
        noBuild: 'None yet',
        findings: 'Findings',
        findingCount: (warnings: number, notes: number) =>
            warnings + notes === 0
                ? 'None'
                : list(
                      [
                          warnings > 0 ? count(warnings, { one: 'warning', other: 'warnings' }) : null,
                          notes > 0 ? count(notes, { one: 'note', other: 'notes' }) : null,
                      ].filter((part) => part !== null),
                  ),
        saveAndStart: 'Save and start',
        saveAndRestart: 'Save and restart',
        saveOnly: 'Save only',
        // Its own: the setup changes nothing that reaches a running server at once.
        saved: 'Saved. FXServer uses these settings from its next start, a restart after a crash included.',
        withoutBuild:
            'No build is selected, so FXServer cannot start yet: save now, then start it once a build is selected.',
        startFailed: (reason: string) => `Saved, but FXServer did not start. ${reason}`,
        argumentsRefused:
            'This host refuses the extra arguments saved with the launch settings, which the setup keeps as they are. Fix them in Settings, under Launch, then save here again.',
        openServer: 'Open the launch settings',
    },
    launch: {
        title: 'First launch',
        steps: {
            started: 'FXServer started',
            port: 'Port open',
            licence: 'Licence accepted',
            bridge: 'Observer bridge connected',
            ready: 'Server ready',
        } satisfies Record<LaunchStep, string>,
        ready: 'FXServer is ready: players can connect.',
        unknown: 'The state of FXServer is not known while the live link is down.',
        console: "The console shows FXServer's output, and what Observer found in the cfg as it started.",
        openConsole: 'Open the console',
        starting: 'Starting FXServer',
        online: (name: string | null) => `${name ?? 'Your server'} is online`,
        failed: 'FXServer did not start',
        following: 'Observer follows its first launch: each step ticks as it passes.',
        checked: 'What Observer checks',
        consoleTitle: 'Console',
        next: 'What most owners do next',
        nextRestarts: 'Schedule restarts',
        nextRestartsAbout: 'Fixed times or an interval, announced to your resources first.',
        nextStaff: 'Add your staff',
        nextStaffAbout: 'An account each, with only the permissions they need.',
        nextBackups: 'Back up the database',
        nextBackupsAbout: 'Before each restart, to a folder, SFTP or S3.',
        backToSettings: 'Back to the launch settings',
        overview: 'Go to the Overview',
    },
};

addWords({ serverSetup });
