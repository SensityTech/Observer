import { section } from '../translation';
import { count, number } from './words';

export const RANGES = { '1h': '1 h', '6h': '6 h', '24h': '24 h', '7d': '7 j', '30d': '30 j' };

export const threads = section('threads', {
    title: 'Threads par processeur',
    meta: 'Dernière heure · % d’un cœur',
    caption: 'Les threads de FXServer par processeur sur la dernière heure, en pourcentage d’un cœur',
    thread: 'Thread',
    share: 'Part du processeur de FXServer',
    cpu: 'Processeur',
    others: 'Autres',
    unnamed: 'Sans nom',
    empty: 'Aucun thread n’a été mesuré sur la dernière heure.',
    failed: 'Les threads n’ont pas pu être lus. Nouvelle lecture dans un instant.',
    loading: 'Chargement des threads',
});

export const charts = section('charts', {
    ranges: RANGES,
    event: 'Événement',
    down: 'Hors ligne',
    downFor: (duration, range) => `Hors ligne pendant ${duration} sur ${range}.`,
    players: {
        title: 'Joueurs en ligne',
        range: 'Période des joueurs en ligne',
        every: (step) => `Toutes les ${step}`,
        players: 'Joueurs',
        maxSlots: 'Places max',
        minMax: 'Min–max',
        maxSlotsAt: (slots) => `Places max ${slots}`,
        tooltip: (players) => count(players, { one: 'joueur', other: 'joueurs' }),
        summary: (average, range, peak, at) => `${average} en moyenne sur ${range}. Pic de ${peak} à ${at}.`,
        summaryNow: (now, average, range, peak, at) =>
            `${now} en ligne maintenant, ${average} en moyenne sur ${range}. Pic de ${peak} à ${at}.`,
        empty: 'Rien n’a été mesuré sur cette période.',
        failed: 'Le graphique des joueurs n’a pas pu être lu. Nouvelle lecture dans un instant.',
        unavailable: 'Le graphique des joueurs n’a pas pu être affiché. Rechargez la page pour le voir.',
        loading: 'Chargement du graphique des joueurs',
    },
    tick: {
        title: 'Durée du tick',
        range: 'Période de la durée du tick',
        meta: 'Millisecondes, échelle logarithmique',
        main: 'svMain',
        network: 'svNetwork',
        sync: 'svSync',
        budget: (ms) => `budget de ${ms} ms`,
        tooltip: (main, network, sync) => `svMain ${main} · svNetwork ${network} · svSync ${sync}`,
        average: 'Moyenne svMain',
        ms: 'ms',
        mainOver: (ms) => `svMain au-delà de ${ms} ms`,
        ofTicks: 'des ticks',
        othersOver: (network, sync) => `svNetwork · svSync au-delà de ${network} · ${sync} ms`,
        longest: 'Plus long à-coup',
        msAt: (time) => `ms à ${time}`,
        none: 'Aucun',
        empty: 'Rien n’a été mesuré sur cette période.',
        failed: 'Le graphique de la durée du tick n’a pas pu être lu. Nouvelle lecture dans un instant.',
        unavailable:
            'Le graphique de la durée du tick n’a pas pu être affiché. Rechargez la page pour le voir.',
        loading: 'Chargement du graphique de la durée du tick',
    },
    markers: {
        start: 'Démarrage',
        restart: 'Redémarrage',
        crash: 'Crash',
        build: (build) => (build === null ? 'Build changé' : `Build ${build}`),
        backOnline: (time) => ` · de retour à ${time}`,
        inWords: (marker, time, backOnline) =>
            backOnline === null ? `${marker} ${time}` : `${marker} ${time}, de retour à ${backOnline}`,
        listed: (markers, more) =>
            more > 0 ? `${markers.join(' · ')} et ${more} de plus` : markers.join(' · '),
    },
    attribution: 'Graphiques par',
    library: 'TradingView Lightweight Charts™',
});

export const findings = section('findings', {
    title: 'Constats de la console',
    lead: 'Ce que la console a montré depuis le dernier démarrage de FXServer et qui pointe vers un problème\u00a0: erreurs de script, ressources qui n’ont pas démarré, réglages refusés par FXServer. Lu sur chaque ligne, compté jusqu’au prochain démarrage.',
    since: (when) => `depuis le démarrage du ${when}`,
    noStart: 'FXServer n’a pas démarré depuis Observer. Ses constats arrivent avec sa console.',
    none: 'Rien dans la console ne pointe vers un problème depuis le dernier démarrage de FXServer.',
    truncated: (kept) =>
        `Seuls les ${number(kept)} premiers constats de ce démarrage sont gardés\u00a0: d’autres ont suivi.`,
    tiles: {
        errors: 'Erreurs',
        warnings: 'Avertissements',
        notices: 'Remarques',
        resources: 'Ressources',
        findings: (found) => (found <= 1 ? 'constat' : 'constats'),
        seen: (lines) => (lines === 1 ? 'vu une fois' : `vu ${number(lines)} fois`),
        resourcesUnit: (resources) => (resources <= 1 ? 'ressource' : 'ressources'),
        resourcesAbout: 'avec au moins un constat',
    },
    show: 'Afficher',
    shows: { all: 'Tout', error: 'Erreurs', warning: 'Avertissements', notice: 'Remarques' },
    find: 'Ressource, fichier ou commande',
    byResource: 'Par ressource',
    list: 'Constats',
    noMatch: 'Aucun constat ne correspond.',
    engine: 'Le serveur lui-même',
    showLine: 'Afficher la ligne',
    openChannel: 'Ouvrir le canal dans Journaux',
    times: (lines) => (lines === 1 ? 'une fois' : `${number(lines)} fois`),
    last: (time) => `dernier à ${time}`,
    severities: { error: 'Erreur', warning: 'Avertissement', notice: 'Remarque' },
    counts: {
        error: (found) => count(found, { one: 'erreur', other: 'erreurs' }),
        warning: (found) => count(found, { one: 'avertissement', other: 'avertissements' }),
        notice: (found) => count(found, { one: 'remarque', other: 'remarques' }),
    },
    rules: {
        scriptError: {
            name: 'Erreur de script',
            about: 'Une erreur Lua à cette ligne a arrêté ce que faisait le thread.',
        },
        scriptLoad: {
            name: 'Script non chargé',
            about: 'Un script listé par le manifeste que FXServer n’a pas pu lire ou charger.',
        },
        resourceStartFailed: {
            name: 'N’a pas démarré',
            about: 'FXServer n’a pas pu démarrer cette ressource.',
        },
        logAlert: {
            name: 'Alerte des journaux',
            about: 'Une règle d’alerte des canaux de journaux a reconnu des lignes que cette ressource a écrites, dans le canal nommé. Les lignes sont sur la page Journaux.',
        },
        resourceNotFound: {
            name: 'Introuvable',
            about: 'Une ressource demandée par son nom que FXServer n’a pas.',
        },
        commandTaken: {
            name: 'Commande déjà prise',
            about: 'Une commande enregistrée sous un nom déjà pris.',
        },
        noRuntime: {
            name: 'Aucun runtime',
            about: 'Un fichier listé comme script qu’aucun runtime ne lit, comme un fichier JSON parmi les scripts serveur.',
        },
        stateBagTooLarge: {
            name: 'State bag trop gros',
            about: 'Une clé ou une valeur de state bag répliquée plus longue que ce que conseille FXServer.',
        },
        deprecatedNative: {
            name: 'Native obsolète',
            about: 'Une native dont FXServer dit qu’elle n’a plus d’effet.',
        },
        nativeArgument: {
            name: 'Mauvais argument',
            about: 'Une native appelée avec un argument d’un type qu’elle ne prend pas.',
        },
        streamFolder: {
            name: 'Ancien dossier «\u00a0\u00a0\u00a0\u00a0\u00a0\u00a0stream/\u00a0\u00a0\u00a0\u00a0\u00a0\u00a0»',
            about: 'FiveM Enhanced demande «\u00a0\u00a0\u00a0\u00a0\u00a0\u00a0stream_enhanced/\u00a0\u00a0\u00a0\u00a0\u00a0\u00a0» à la place.',
        },
        dataFileMissing: {
            name: 'Fichier de données absent',
            about: 'Un fichier de données listé par le manifeste qui n’est pas dans la ressource.',
        },
        poolSize: {
            name: 'Taille de pool refusée',
            about: 'Une demande d’agrandir ce pool, que FXServer n’autorise pas.',
        },
        configCommand: {
            name: 'Ligne de config refusée',
            about: 'Une ligne du cfg que FXServer n’a pas pu exécuter.',
        },
        listingUnreachable: {
            name: 'Absent de la liste des serveurs',
            about: 'La liste des serveurs de Cfx.re n’a pas pu joindre le serveur\u00a0: les joueurs risquent de ne pas l’y trouver.',
        },
        licenseMissing: {
            name: 'Pas de clé de licence',
            about: 'FXServer refuse de tourner sans sv_licenseKey valide.',
        },
    },
    footnote:
        'Observer lit les lignes qu’écrit FXServer, pour FiveM Legacy et RedM comme pour FiveM Enhanced. Une ligne qu’aucune règle ne connaît est ignorée\u00a0: la console les garde toutes.',
});

export const starts = section('starts', {
    title: 'Démarrages',
    lead: 'Le temps qu’a pris FXServer pour démarrer, démarrage par démarrage, et la part de chaque ressource. Les soixante derniers démarrages sont gardés, chacun comparé au précédent.',
    none: 'Aucun démarrage enregistré pour l’instant. Observer garde les durées de chaque démarrage de FXServer à partir du prochain.',
    tiles: {
        last: 'Dernier démarrage',
        lastNone: 'pas encore prêt',
        lastAbout: (change) => `${change} par rapport au précédent`,
        lastFirst: 'le premier gardé',
        median: 'Démarrage médian',
        medianAbout: (kept) => (kept === 1 ? 'sur le dernier' : `sur les ${number(kept)} derniers`),
        slowest: 'Ressource la plus lente',
        slowestAbout: (resource) => `${resource}, au dernier démarrage`,
        slowestNone: 'aucune mesurée',
        failed: 'N’ont pas démarré',
        failedUnit: (resources) => (resources <= 1 ? 'ressource' : 'ressources'),
        failedAbout: 'au dernier démarrage',
    },
    seconds: 's',
    chart: 'Chaque démarrage, du plus ancien au plus récent',
    chartRestarted: 'Démarré ou redémarré',
    chartRecovery: 'Après un crash',
    chartShown: 'Affiché ci-dessous',
    chartLabel: (kept, last) =>
        `${count(kept, { one: 'démarrage', other: 'démarrages' })}, le dernier ${last}`,
    kinds: { requested: 'Démarré', restart: 'Redémarrage', recovery: 'Après un crash' },
    list: 'Démarrages',
    kept: (kept) => `${number(kept)} gardés`,
    showAll: (kept) => `Afficher les ${number(kept)}`,
    show: (when) => `Afficher le démarrage du ${when}`,
    columns: {
        when: 'Quand',
        kind: 'Comment',
        build: 'Build',
        took: 'Durée',
        resources: 'Ressources',
        slowest: 'La plus lente',
    },
    failedChip: (resources) => `${number(resources)} en échec`,
    didNotStartChip: (resources) => `${number(resources)} non démarrées`,
    resources: (resources) => count(resources, { one: 'ressource', other: 'ressources' }),
    heading: (when) => `Démarrage du ${when}`,
    meta: {
        build: (build) => `build ${build}`,
        started: (resources, failed) =>
            failed === 0
                ? count(resources, { one: 'ressource', other: 'ressources' })
                : `${count(resources, { one: 'ressource', other: 'ressources' })}, ${number(failed)} non démarrée${failed > 1 ? 's' : ''}`,
        cut: 'plus de ressources ont démarré que celles gardées',
    },
    compare: 'Comparé avec',
    before: (when) => `${when} (le précédent)`,
    nothingBefore: 'Aucun démarrage antérieur n’est gardé.',
    sort: 'Trier',
    sorts: { change: 'Par écart', time: 'Par durée', order: 'Dans l’ordre de démarrage' },
    cols: { resource: 'Ressource', time: 'Durée', before: 'Avant', change: 'Écart' },
    didNotStart: 'N’a pas démarré',
    new: 'Nouvelle',
    failedBefore: 'En échec avant',
    same: '±0',
    slower: (change) => `${change} plus lente`,
    faster: (change) => `${change} plus rapide`,
    beforeAt: (time) => `avant ${time}`,
    gone: 'Disparues depuis ce démarrage\u00a0:',
    footnote:
        'La durée d’une ressource est ce qu’a montré la console de FXServer\u00a0: de ce qu’elle disait avant jusqu’à la ligne qui dit que la ressource a démarré. Les ressources démarrent l’une après l’autre\u202f; une ressource sans script serveur démarre presque aussitôt.',
});
