import type { BagKind } from '../../api/generated/BagKind';
import type { DebugWindow } from '../../api/generated/DebugWindow';
import type { EventWay } from '../../api/generated/EventWay';
import type { HitchVerdict } from '../../api/generated/HitchVerdict';
import type { ProfilerFailure } from '../../api/generated/ProfilerFailure';
import { addWords } from '../catalog';
import { count, list } from '../en';
import { formatNumber } from '../format';

export const debug = {
    counting: (since: string, reporting: number) =>
        `counting since ${since} · ${count(reporting, { one: 'resource reports', other: 'resources report' })}`,
    silent: (resources: number) =>
        `${count(resources, { one: 'started resource does', other: 'started resources do' })} not`,
    silentAbout:
        'A resource counts where it runs Lua on the server. Maps, clothes and client-only resources have nothing to count there, and resources in JavaScript or C# do not count yet.',
    silentMore: (more: number) => `and ${formatNumber('en', more)} more`,
    window: 'Window',
    windows: { '1m': '1 min', '5m': '5 min', '15m': '15 min' } satisfies Record<DebugWindow, string>,
    pause: 'Pause',
    resume: 'Resume',
    paused: 'Paused: this page stopped refreshing. The server keeps counting.',
    truncated:
        'There was more than Observer keeps apart: the busiest rows are here, and the rest was left out.',
    loadFailed: 'The counts could not be read.',
    aSecond: 'a second',
    aMinute: 'a minute',
    rate: (value: string) => `${value} a second`,
    underTenth: '< 0.1',
    bytesRate: (bytes: string) => `${bytes}/s`,
    sizes: (each: string, largest: string) => `${each} · ${largest}`,
    resources: (names: string[], more: number) =>
        more === 0 ? list(names) : `${names[0]} and ${count(more, { one: 'other', other: 'others' })}`,
    resourceCount: (resources: number) => count(resources, { one: 'resource', other: 'resources' }),
    player: (netId: number) => `#${netId}`,
    unnamed: 'Unnamed',
    left: 'no longer online',
    search: 'Find',
    noMatch: 'Nothing matches.',
    off: {
        title: 'Debug is off',
        about: "Events, state bags, HTTP requests and how long Lua threads run are counted inside each resource, and FXServer's own profiler can be run from the panel. Nothing counts until you turn this on.",
        turnOn: 'Turn on at the next start',
        ownerOnly: 'The owner turns it on, here or in Settings, under Features.',
        locked: 'observer.toml turns Debug off on this host: only a change there turns it on.',
        changes: 'What turning it on changes',
        points: [
            {
                title: 'Two lines in the build',
                text: "At each start, Observer adds one line at the top and one at the end of the build's citizen/scripting/lua/scheduler.lua, and keeps the original beside it. Turned off, the file is the original again at the next start.",
            },
            {
                title: 'Each resource counts for itself',
                text: "Names, counts, sizes and times, sent once a second on the channel the bridge already reports on. Nothing is added to your resources' folders.",
            },
            {
                title: 'Never the content',
                text: 'No event payload, no state bag value, no path, query or body of a request. Observer keeps names and numbers, and for a thread that ran long, the file and line it waited at, as an error would show them.',
            },
            {
                title: 'Fifteen minutes, in memory',
                text: 'The pages show the last 1, 5 or 15 minutes and forget the rest. Only the hosts each resource has called are written down, to mark the new ones.',
            },
            {
                title: 'A cost to watch',
                text: 'Each resource does a little more on every event it sends or receives, and each time one of its threads waits. See what that makes on your server, and turn Debug off once you have your answer: the resources stop counting at the next start of FXServer.',
            },
            {
                title: 'Lua first',
                text: 'Resources in JavaScript or C# do not count yet. Each page says how many started resources do not report.',
            },
        ],
    },
    waiting: {
        title: 'On, waiting for a start',
        running:
            'FXServer started before Debug was on, so its resources do not count yet. They will from its next start: restart it from the bar above when it suits you.',
        stopped: 'FXServer is not running. Its resources count from its next start.',
        turnOff: 'Turn off',
    },
    notInEdition: {
        title: 'Not on FiveM Enhanced yet',
        about: 'FiveM Enhanced builds have no Lua scheduler for Observer to hook, so the resources of this server count nothing: no events, state bags, HTTP requests or thread times. The server starts as usual, and Observer leaves its build alone.',
    },
    refused: {
        title: 'On, but the build refused it',
        about: "Observer left the build's scheduler as it was at this start, so nothing is counted. FXServer started all the same.",
        said: (reason: string) => `What happened: ${reason}`,
    },
    events: {
        title: 'Events',
        lead: 'What each resource sends and receives, counted inside the resources themselves. Names, counts and sizes: never what an event carries.',
        totals: {
            toClients: 'To clients',
            fromClients: 'From clients',
            local: 'Between resources',
            localAbout: 'stay on the server',
            handlers: 'In handlers',
            handlersUnit: 'ms a second',
            handlersAbout: 'of the main thread',
            refused: 'Refused',
            refusedIn: (window: string) => `in ${window}`,
            refusedBy: (players: number) =>
                players === 0 ? 'none' : `from ${count(players, { one: 'client', other: 'clients' })}`,
        },
        traffic: (window: string) => `Traffic with clients, last ${window}`,
        trafficTo: 'to clients',
        trafficFrom: 'from clients',
        trafficLabel: (to: string, from: string) =>
            `Bytes a second with clients over the window: ${to} to clients and ${from} from clients at the end.`,
        view: 'Group by',
        views: { events: 'By event', resources: 'By resource', players: 'By player', refused: 'Refused' },
        find: 'Event or resource',
        none: 'No event in this window.',
        columns: {
            event: 'Event',
            way: 'Way',
            resource: 'Resource',
            rate: 'A second',
            sizes: 'Size, each · largest',
            clients: 'With clients',
            toClients: 'To clients',
            fromClients: 'From clients',
            local: 'From the server',
            handlers: 'In handlers',
            player: 'Player',
            sent: 'Sent',
            top: 'Sends most',
            times: 'Times',
        },
        ways: {
            fromClients: 'from clients',
            toClient: 'to one client',
            toAll: 'to everyone',
            local: 'between resources',
            fromEngine: 'from the engine',
        } satisfies Record<EventWay, string>,
        staysHere: 'stays on the server',
        msEach: (ms: string) => `${ms} ms each`,
        msASecond: (ms: string) => `${ms} ms a second`,
        picked: {
            rate: 'Rate',
            size: 'Size',
            sizeValue: (each: string, largest: string) => `${each} each · ${largest} at most`,
            handler: 'In its handler',
            senders: 'Sent most by',
            sendersAbout:
                'Counted, never read. A client far above the others is worth a look: a click opens their profile, with their history and the ban.',
        },
        refusedCard: {
            title: (refused: number, window: string) =>
                `Refused, ${formatNumber('en', refused)} in ${window}`,
            about: 'Events a client sent that no resource opened to clients. FXServer dropped them: this is who tried.',
            all: 'See them all',
            none: 'No client sent an event that no resource opened to clients.',
            unknown: 'unknown client',
        },
    },
    bags: {
        title: 'State bags',
        lead: 'What resources write into state bags, and how much of it goes out to clients. Keys, counts and sizes: never the values.',
        totals: {
            writes: 'Writes',
            writesBy: (resources: number) =>
                `by ${count(resources, { one: 'resource', other: 'resources' })}`,
            written: 'Written',
            writtenAbout: 'in all bags',
            sent: 'Sent to clients',
            sentShare: (share: string) => `${share} of what is written`,
            keys: 'Keys',
            keysUnit: 'written',
            keysIn: (window: string) => `in the last ${window}`,
        },
        view: 'Group by',
        views: { keys: 'By key', resources: 'By resource' },
        find: 'Key or resource',
        none: 'No state bag was written in this window.',
        columns: {
            key: 'Key',
            bag: 'Bag',
            by: 'Written by',
            rate: 'A second',
            sizes: 'Size, each · largest',
            sent: 'Sent to clients',
            resource: 'Resource',
            written: 'Written',
            keys: 'Keys',
        },
        kinds: {
            global: 'global',
            player: 'player',
            entity: 'entity',
            localEntity: 'local entity',
            other: 'other',
        } satisfies Record<BagKind, string>,
        every: 'every write',
        some: (share: string) => `${share} of the writes`,
        staysHere: 'stays on the server',
        largest: 'Largest single writes',
        largestOf: (bag: string, key: string) => `${bag} · ${key}`,
        toClients: 'sent to clients',
        reading: 'How to read it',
        readingAbout:
            'A key written often and sent to clients is traffic for every player in range of its bag. Watch the rate and what is sent together: a resource that writes a value that did not change sends it all the same.',
    },
    http: {
        title: 'HTTP requests',
        lead: 'The requests resources send out of the server. Observer keeps the host and nothing else of the address: a path or a query often holds a webhook token or a key.',
        totals: {
            requests: 'Requests',
            requestsBy: (resources: number) =>
                `by ${count(resources, { one: 'resource', other: 'resources' })}`,
            sent: 'Sent',
            sentAbout: 'in request bodies',
            hosts: 'Hosts',
            hostsUnit: 'called',
            hostsNew: (hosts: number) =>
                hosts === 0 ? 'all called before' : `${formatNumber('en', hosts)} never called before`,
            resources: 'Resources',
            resourcesUnit: 'call out',
            resourcesOf: (reporting: number) => `of ${formatNumber('en', reporting)} that report`,
        },
        view: 'Show',
        views: {
            all: (hosts: number) => `All hosts ${formatNumber('en', hosts)}`,
            fresh: (hosts: number) => `New hosts ${formatNumber('en', hosts)}`,
        },
        find: 'Host or resource',
        none: 'No resource sent a request in this window.',
        noneNew: 'No new host in this window.',
        columns: {
            host: 'Host',
            method: 'Method',
            resource: 'Resource',
            rate: 'A minute',
            sent: 'Sent, each',
            first: 'First called',
        },
        noBody: 'no body',
        isNew: (when: string) => `${when} · new`,
        fresh: {
            title: (hosts: number) =>
                hosts === 1 ? 'One host is new' : `${formatNumber('en', hosts)} hosts are new`,
            about: (resource: string, host: string, when: string) =>
                `${resource} called ${host} for the first time ${when}. A resource that starts calling a host it never called is how a backdoor shows.`,
            know: 'I know this host',
            knowNamed: (host: string) => `I know ${host}`,
            changes: 'See its file changes',
            failed: 'The host could not be marked as known.',
        },
        kept: 'What is kept',
        keptAbout:
            'The list of hosts each resource has called, with the day of its first call, so that a new one stands out. No path, no query, no body, no answer.',
        learning: (until: string) =>
            `Observer is learning the hosts your resources call until ${until}: every host seen before then is taken as known.`,
    },
    threads: {
        title: 'Threads',
        lead: "How long each resource's Lua threads run before they wait, and the moments FXServer's threads came late to their tick. While a Lua thread runs, the whole server waits for it.",
        totals: {
            lua: 'Lua time',
            luaUnit: 'ms a second',
            luaAbout: 'own time, every resource together',
            longest: 'Longest run',
            longestUnit: 'ms',
            longestAbout: (resource: string, at: string) => `${resource}, at ${at}`,
            longestNone: 'no run measured yet',
            runs: 'Runs',
            runsAbout: (past: string, floor: number) =>
                `${past} past ${formatNumber('en', floor)} ms a minute`,
            hitches: 'Main thread hitches',
            hitchesIn: (span: string) => `in ${span}`,
            hitchesLongest: (ms: string) => `the longest ${ms} ms`,
            hitchesNone: 'its tick kept time',
        },
        chart: (span: string) => `Lua time a second, last ${span}`,
        chartOwn: 'Own time',
        chartHitch: 'Main thread hitch',
        chartTop: (ms: string) => `${ms} ms`,
        chartLabel: (ms: string, hitches: number) =>
            `Lua time a second, ${ms} ms in the latest slice; ${count(hitches, { one: 'main thread hitch', other: 'main thread hitches' })} in the window`,
        chartEmpty: 'The first five seconds are not over yet.',
        hitches: 'Hitches',
        hitchesLead:
            'FXServer reports each of its threads that came more than 150 ms late to its tick. Each hitch is set beside the runs Observer measured at that moment, to the second or so: a run that went on then is not proof that it caused it.',
        hitchTotal: (thread: string, hitches: number, floor: boolean) =>
            `${thread} ${floor ? 'at least ' : ''}${formatNumber('en', hitches)}`,
        hitchesNone: (span: string) => `No thread of FXServer came late to its tick in the last ${span}.`,
        hitchesMore: (hitches: number) =>
            `Show ${count(hitches, { one: 'older hitch', other: 'older hitches' })}`,
        hitchesListed: (shown: number) =>
            `The ${formatNumber('en', shown)} latest are listed, the main thread's first.`,
        verdicts: {
            explained: 'One run accounts for it',
            concurrent: 'Several runs, none alone',
            hostStall: 'The whole process froze',
            unexplained: 'No Lua run measured',
            notLua: 'Runs no Lua',
        } satisfies Record<HitchVerdict, string>,
        why: {
            explained: 'Running then, without waiting:',
            concurrent: 'Running then, none of them as long as the hitch:',
            hostStall: (resources: number) =>
                `${count(resources, { one: 'resource', other: 'resources' })} ran long at the same moment. The server process itself was held up, by the host's CPU, an antivirus or swap, rather than by one script:`,
            unexplained:
                'No Lua run was measured then: a resource in JavaScript or C#, a thread that never waits, or the engine itself.',
            notLua: (thread: string) =>
                `${thread} runs no Lua: it sends and receives for the clients and keeps the game state. What went to clients that minute is in`,
            events: 'Events',
        },
        ranAt: 'at',
        sites: {
            '?call': 'An event handler or an export call, up to its first wait',
            '?thread': "A thread's last run, up to its end",
            '?': 'A protected file: its lines are not known',
            '': "A place the thread's stack did not show",
        } as Record<string, string>,
        lines: (first: string, last: string) => `lines ${first}–${last}`,
        view: 'Show',
        views: { resources: 'Resources', places: 'Where they waited' },
        find: 'Resource or file',
        none: 'No resource ran a Lua thread in this window.',
        nonePlaces: (floor: number) => `No thread ran past ${formatNumber('en', floor)} ms in this window.`,
        columns: {
            resource: 'Resource',
            own: 'Own time',
            longest: 'Longest run',
            runs: 'Runs',
            past: (floor: number) => `Past ${formatNumber('en', floor)} ms`,
        },
        ownTip: 'What the threads ran themselves: the handlers and exports of other resources they called are left out, and counted where they ran.',
        pastTip: (floor: number) =>
            `Runs longer than ${formatNumber('en', floor)} ms. Only those say where the thread waited; shorter ones are in the totals.`,
        paused: 'Timing paused',
        pausedTip:
            'This resource waited more than 150,000 times in a second. Observer stops timing it for ten seconds, so that timing costs it nothing more, then starts again.',
        doubt: 'Times in doubt',
        doubtTip:
            'A report of this resource held more time than its second could. Its runs are listed, but none is set beside a hitch.',
        perSecond: (value: string) => `${value}/s`,
        msPerSecond: (ms: string) => `${ms} ms/s`,
        aMinute: (value: string) => `${value} a minute`,
        ms: (ms: string) => `${ms} ms`,
        pastAndAll: (past: number, floor: number, all: string) =>
            `${formatNumber('en', past)} past ${formatNumber('en', floor)} ms · ${all} ms in all`,
        hitchThen: (ms: string) => `Hitch of ${ms} ms then`,
        inHitch: (ms: string) => `In a hitch of ${ms} ms`,
        longestAt: (at: string) => `longest · ${at}`,
        floor: (floor: number) =>
            `Runs under ${formatNumber('en', floor)} ms count in the totals only. Threads in JavaScript or C# are not timed yet.`,
        notTimed: 'Threads in JavaScript or C# are not timed yet.',
    },
    profiler: {
        title: 'Profiler',
        lead: "A capture of FXServer's own profiler: what each tick of the server spent, resource by resource, over a few seconds. It needs no restart and times resources in every language.",
        off: {
            about: "FXServer's own profiler, run from here. Turned on, Debug makes it available at once, on the server that runs: it needs no restart.",
            turnOn: 'Turn on',
            points: [
                {
                    title: 'Nothing added to the build',
                    text: 'The profiler is a command of FXServer. Observer gives each start of FXServer a token of its own to read what it recorded, whether Debug is on or off.',
                },
                {
                    title: 'One capture at a time',
                    text: 'Asked by whoever may type console commands, and kept in the audit log. The last five captures stay in memory until Observer stops.',
                },
                {
                    title: 'The other Debug pages, from the next start',
                    text: "Turned on, Debug also has the resources count their events, state bags, HTTP requests and threads from the next start of FXServer: Observer then adds two lines to the build's scheduler.lua. Their pages say what that changes.",
                },
            ],
        },
        capture: {
            title: 'New capture',
            about: 'FXServer records each tick for as long as you choose, then Observer reads what it recorded. The server keeps running; each resource does a little more while it records.',
            length: 'Length',
            lengths: { '100': '5 s', '200': '10 s', '400': '20 s', '600': '30 s' },
            ticks: (ticks: number) => count(ticks, { one: 'tick', other: 'ticks' }),
            start: 'Start capture',
            typed: (ticks: number) => [
                'Observer types ',
                `profiler record ${formatNumber('en', ticks)}`,
                ', then ',
                'profiler view',
                ', into the console as you.',
            ],
            recording: (ticks: number) => `Recording ${count(ticks, { one: 'tick', other: 'ticks' })}`,
            reading: 'Reading the trace',
            startedBy: (at: string, by: string) => `started at ${at} by ${by}`,
            steps: { recording: 'Recording', reading: 'Reading the trace' },
            noRight: 'Starting a capture takes Send console commands.',
            stopped: 'FXServer is not running: a capture needs it running.',
            failed: (at: string, by: string) => `The capture ${by} started at ${at} gave nothing.`,
            failures: {
                serverRestarted: 'FXServer stopped or started again during the capture.',
                noTrace: 'FXServer served no new trace in time.',
                unreachable: "FXServer's HTTP endpoint could not be reached, or refused Observer's token.",
                unreadable: 'What FXServer served is not a trace of its profiler, or holds no tick.',
                tooLarge: 'The trace was larger than Observer reads.',
            } satisfies Record<ProfilerFailure, string>,
        },
        captures: 'Captures',
        capturesAbout: 'The last five, kept until Observer stops.',
        none: 'No capture yet. Start one above while the server shows what you want to look at.',
        columns: {
            when: 'Taken',
            ticks: 'Ticks',
            median: 'Median tick',
            longest: 'Longest tick',
            slow: 'Past 150 ms',
            busiest: 'Busiest',
        },
        by: (name: string) => `by ${name}`,
        show: (at: string) => `Show the capture of ${at}`,
        heading: (at: string) => `Capture of ${at}`,
        asked: (by: string, asked: number, ticks: number) =>
            asked === ticks
                ? `by ${by} · ${count(asked, { one: 'tick', other: 'ticks' })}`
                : `by ${by} · ${formatNumber('en', ticks)} of ${count(asked, { one: 'tick', other: 'ticks' })} asked: the recording was stopped`,
        phoneTicks: (by: string, ticks: number) => `${by} · ${count(ticks, { one: 'tick', other: 'ticks' })}`,
        phoneMedian: (ms: string) => `median ${ms} ms`,
        phoneLongest: (ms: string) => `longest ${ms} ms`,
        phoneSlow: (ticks: number) => `${formatNumber('en', ticks)} past 150 ms`,
        tiles: {
            ticks: 'Ticks',
            ticksUnit: 'ticks',
            ticksAbout: (seconds: string) => `over ${seconds} s`,
            median: 'Median tick',
            medianAbout: 'half the ticks were shorter',
            longest: 'Longest tick',
            longestAbout: (tick: number, seconds: string) =>
                `tick ${formatNumber('en', tick)}, at ${seconds} s`,
            slow: 'Past 150 ms',
            slowAbout: "FXServer's hitch threshold",
        },
        chart: 'Each tick, in order',
        budget: '50 ms: one tick',
        hitch: '150 ms: a hitch',
        chartLabel: (ticks: number, longest: string) =>
            `${count(ticks, { one: 'tick', other: 'ticks' })}, the longest ${longest} ms`,
        first: 'tick 0',
        last: (tick: number, seconds: string) => `tick ${formatNumber('en', tick)} · ${seconds} s`,
        slowest: 'Slowest ticks',
        slowestAbout: 'The resources that ran longest in each, by own time.',
        tick: (tick: number, seconds: string) => `tick ${formatNumber('en', tick)} · ${seconds} s`,
        view: 'Show',
        views: { resources: 'Resources', events: 'Events', threads: 'Threads' },
        resourceColumns: {
            resource: 'Resource',
            own: 'Own time',
            ticks: 'Its ticks',
            events: 'Its events',
            longest: 'Longest at once',
            longestShort: 'Longest',
        },
        ownTip: 'What the resource ran itself: an event it triggered that another resource handles is counted where it ran.',
        times: (times: string) => `${times} times`,
        runs: (runs: string) => `${runs} runs`,
        inAll: 'in all',
        longest: 'longest',
        noneOf: {
            resources: 'No resource ran in this capture.',
            events: 'No resource handled an event in this capture.',
            threads: 'No Lua thread ran in this capture.',
        },
        ms: (ms: string) => `${ms} ms`,
        footnote: 'Threads are timed in Lua only. A capture of FiveM Enhanced has not been tried.',
    },
};

addWords({ debug });
