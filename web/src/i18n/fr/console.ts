import { section } from '../translation';
import { count, list, number } from './words';

const HEALTH_PROBLEMS = {
    httpLate: 'son point d’accès HTTP répond en retard',
    heartbeatLate: 'le battement du bridge est en retard',
    mainThreadStalled: 'son thread principal s’est figé',
    probeUnauthorized: 'sa sonde de performance refuse Observer',
    watchdogBark: 'son watchdog a signalé un thread bloqué',
};

export const SPAWN_FAILURES = {
    notConfigured: 'aucun réglage de lancement n’est enregistré.',
    invalidSettings: 'cet hôte refuse ses réglages de lancement.',
    notABuild: 'le dossier du build ne contient aucun programme FXServer.',
    missingData: 'le dossier de données du serveur n’existe pas.',
    cfgUnreadable: 'le cfg du serveur ne peut pas être lu.',
    bridge: 'le bridge d’Observer n’a pas pu être écrit dans le build.',
    spawn: 'le système a refusé de lancer le processus.',
};

const resource = (value: number) => count(value, { one: 'ressource', other: 'ressources' });

export const server_state = section('server_state', {
    states: {
        stopped: 'Arrêté',
        starting: 'Démarrage',
        online: 'En ligne',
        degraded: 'Dégradé',
        hung: 'Ne répond plus',
        stopping: 'Arrêt en cours',
        crashed: 'Planté',
        crashLoop: 'Crashs en boucle',
    },
    started: (by) => `Démarré par ${by}.`,
    stopped: (by) => `Arrêté par ${by}.`,
    stopping: (by) => `Arrêté par ${by}\u00a0: les ressources sont prévenues d’abord, puis FXServer quitte.`,
    restarting: (by) =>
        `Redémarrage, à la demande de ${by}\u00a0: les ressources sont prévenues d’abord, puis FXServer quitte et redémarre.`,
    restarted: (by) => `Redémarré par ${by}.`,
    restartingOnSchedule:
        'Redémarrage planifié\u00a0: les ressources sont prévenues d’abord, puis FXServer quitte et redémarre.',
    restartedOnSchedule: 'Redémarré comme prévu par le planning.',
    restartingAsPlanned: (by) =>
        `Redémarrage, comme prévu par ${by}\u00a0: les ressources sont prévenues d’abord, puis FXServer quitte et redémarre.`,
    restartedAsPlanned: (by) => `Redémarré comme prévu par ${by}.`,
    observer: 'Observer',
    local: 'quelqu’un sur l’hôte',
    recovery: 'Redémarré après une panne.',
    ready: 'Prêt\u00a0: son point d’accès HTTP répond et le bridge d’Observer remonte.',
    recovered: 'De nouveau en bonne santé.',
    unhealthy: (problems) => `Dégradé\u00a0: ${list(problems)}.`,
    problems: HEALTH_PROBLEMS,
    hangNoHeartbeat:
        'Ne répond plus\u00a0: le bridge d’Observer ne remonte plus. Sa boucle principale est bloquée, ou son démarrage a cessé de lancer des ressources.',
    hangNoHttp: 'Ne répond plus\u00a0: son point d’accès HTTP ne répond plus.',
    hangAdvice: (minutes) =>
        `FXServer est resté silencieux pendant ${count(minutes, { one: 'minute', other: 'minutes' })}, le délai réglé sous Serveur → Détection de blocage. Pendant son démarrage, chaque ressource qu’il lance compte comme signe de vie, et la console nomme la dernière. Une ressource qui prend plus que ce délai, comme un pack de vêtements au premier démarrage, demande de l’augmenter, ou de désactiver la détection de blocage pour ce démarrage.`,
    openHang: 'Ouvrir la détection de blocage',
    exited: (description) => `FXServer est sorti\u00a0: ${description}.`,
    fatalError: (message) => `FXServer a signalé une erreur fatale\u00a0: ${message}`,
    bindError: (address) => `${address} est déjà utilisé par un autre programme.`,
    licenceRejected:
        'La clé de licence a été refusée. FXServer reste arrêté jusqu’à ce que quelqu’un le redémarre.',
    consoleQuit: (by) => `${by} a tapé quit dans la console.`,
    shutdown: 'Observer s’arrête, et FXServer avec lui.',
    crashLoop: (failures) =>
        `${count(failures, { one: 'échec', other: 'échecs' })} d’affilée\u00a0: les redémarrages automatiques sont coupés jusqu’à ce que quelqu’un démarre FXServer.`,
    spawnFailed: (reason) =>
        `FXServer n’a pas pu démarrer\u00a0: ${(SPAWN_FAILURES as Partial<Record<string, string>>)[reason] ?? reason}`,
    restartIn: (delay) => `Redémarrage dans ${delay}.`,
});

export const controls = section('controls', {
    label: 'Actions serveur',
    actions: 'Actions',
    start: 'Démarrer',
    stop: 'Arrêter',
    restart: 'Redémarrer',
    notPermitted: 'Votre compte ne peut pas démarrer, arrêter ni redémarrer FXServer.',
    unknown: 'L’état de FXServer n’est pas encore connu.',
    notConfigured: 'FXServer n’a pas encore de réglages de lancement.',
    invalid: 'Les réglages de lancement sont à corriger dans Paramètres, sous Lancement.',
    noBuild:
        'Aucun build n’est sélectionné\u00a0: installez-en ou importez-en un sur la page Builds FXServer.',
    running: 'FXServer tourne déjà.',
    notRunning: 'FXServer ne tourne pas.',
    stopping: 'FXServer s’arrête.',
    restartTitle: 'Redémarrer FXServer\u202f?',
    stopTitle: 'Arrêter FXServer\u202f?',
    connected: (players) =>
        players === 0
            ? 'Aucun joueur n’est connecté.'
            : `${count(players, { one: 'joueur est connecté', other: 'joueurs sont connectés' })}. Ils seront déconnectés.`,
    noticeFirst:
        'Les ressources reçoivent d’abord observer:shuttingDown, puis FXServer quitte\u202f; ce qui ne s’est pas terminé en 15 secondes est arrêté de force.',
    heldBy: (resources) =>
        `${list(resources)} ${resources.length === 1 ? 'retient' : 'retiennent'} l’arrêt\u00a0: FXServer quitte dès ${resources.length === 1 ? 'qu’elle l’a libéré' : 'qu’elles l’ont libéré'}, ou une fois passée la limite des réglages de lancement.`,
    waiting: (resources) => `En attente que ${list(resources)} libère l’arrêt.`,
    quitsIn: (left) => `FXServer quitte dans ${left} au plus tard.`,
    quitsNow: 'FXServer quitte maintenant.',
    quitNow: 'Quitter maintenant',
    quitNowTitle: 'Quitter sans attendre\u202f?',
    quitNowBody: (resources) =>
        `${list(resources)} n’${resources.length === 1 ? 'a' : 'ont'} pas libéré l’arrêt\u00a0: ce ${resources.length === 1 ? 'qu’elle enregistre' : 'qu’elles enregistrent'} encore peut être perdu.`,
    quitNowAudit: 'Le journal d’audit garde qui l’a fait, et les ressources laissées en plan.',
    confirmRestart: 'Redémarrer',
    restartLater: 'Dans quelques minutes…',
    confirmStop: 'Arrêter le serveur',
    keepStoppedTitle: 'Garder FXServer arrêté\u202f?',
    keepStopped:
        'FXServer ne tourne pas. L’arrêter annule tout redémarrage automatique et le laisse arrêté jusqu’à ce que quelqu’un le démarre.',
    confirmKeepStopped: 'Le garder arrêté',
    failed: (action, reason) => `${action} a échoué. ${reason}`,
    unavailable: (action, reason) => `${action} n’est pas disponible. ${reason}`,
    dismiss: 'Fermer',
});

export const console = section('console', {
    title: 'Console',
    gloss: 'La sortie de FXServer, en direct.',
    card: 'Console',
    search: 'Filtrer la sortie',
    streams: 'Flux affichés',
    kinds: {
        stdout: 'stdout',
        stderr: 'stderr',
        command: 'commandes',
        observer: 'observer',
    },
    observerTag: 'observer',
    stderrTag: 'stderr',
    link: {
        connecting: 'connexion',
        live: 'en direct',
        offline: 'hors ligne',
        refused: 'rechargement nécessaire',
    },
    paused: 'en pause',
    held: 'défilement arrêté',
    pause: 'Pause',
    resume: 'Reprendre',
    download: 'Télécharger les journaux',
    output: (lines) => `Sortie de FXServer, ${count(lines, { one: 'ligne', other: 'lignes' })}`,
    empty: 'Aucune ligne ne correspond à la recherche et aux flux affichés.',
    nothingYet: 'FXServer n’a encore rien écrit.',
    gap: 'Les lignes plus anciennes ne sont plus dans la mémoire d’Observer\u00a0: les fichiers journaux les gardent.',
    restarted:
        'Observer a redémarré ici\u00a0: ce que le précédent a écrit après la ligne ci-dessus est dans les fichiers journaux.',
    newLines: (lines) => count(lines, { one: 'nouvelle ligne', other: 'nouvelles lignes' }),
    newest: 'Dernière ligne',
    commandLabel: 'Commande à envoyer à FXServer',
    enterKey: 'Entrée',
    send: 'pour envoyer',
    history: 'historique',
    complete: {
        label: 'Suggestions',
        hint: 'compléter',
        tabKey: 'Tab',
        escapeKey: 'Échap',
        kinds: {
            command: 'commande',
            convar: 'convar',
            resource: 'ressource',
        },
        more: (value) => `${number(value)} de plus\u00a0: tapez plus du nom pour affiner`,
        move: 'naviguer',
        choose: 'remplir',
        close: 'fermer',
        shown: (value) => count(value, { one: 'suggestion', other: 'suggestions' }),
    },
    stopped: 'FXServer est arrêté.',
    notRunning: 'FXServer ne tourne pas.',
    stopping: 'FXServer s’arrête\u00a0: il prend des commandes jusqu’à ce qu’il ait quitté.',
    stateUnknown: 'L’état de FXServer n’est pas connu\u00a0: Observer répond à l’envoi.',
    readOnly: 'Lecture seule\u00a0: votre compte ne peut pas envoyer de commandes.',
    sent: (command) => `Envoyé\u00a0: ${command}`,
    sentMasked: 'Envoyée. Son secret est masqué dans la console et le journal d’audit.',
    pending:
        'FXServer n’a pas encore lu la commande\u00a0: elle s’exécute quand le serveur relit sa console.',
    busy: 'FXServer ne lit pas sa console\u00a0: la commande n’a pas été envoyée. Réessayez dans un instant.',
    summary: (lines, errors) =>
        errors === 0
            ? count(lines, { one: 'nouvelle ligne', other: 'nouvelles lignes' })
            : `${count(lines, { one: 'nouvelle ligne', other: 'nouvelles lignes' })}, ${count(errors, { one: 'erreur', other: 'erreurs' })}`,
    unavailable: 'La console revient dès que le lien en direct est rétabli.',
    logs: {
        title: 'Fichiers journaux de la console',
        body: 'Un fichier par jour, continué dans un nouveau au-delà de 256 Mo, sans couleurs. Les plus anciens partent après 14 jours, ou plus tôt une fois que l’ensemble dépasse 2 Go. Le plus récent est en premier.',
        caption: 'Fichiers journaux de la console, les plus récents d’abord',
        name: 'Fichier',
        size: 'Taille',
        modified: 'Dernière écriture',
        actions: 'Actions',
        download: (name) => `Télécharger ${name}`,
        none: 'Aucun fichier journal pour l’instant.',
        loadFailed: 'Les fichiers journaux n’ont pas pu être listés.',
    },
});

export const resources = section('resources', {
    title: 'Ressources',
    lead: 'Chaque ressource que connaît FXServer, telle qu’elle est maintenant. Ce qui est démarré ou arrêté ici tient jusqu’au prochain redémarrage\u00a0: c’est le cfg qui décide de ce qui démarre avec le serveur.',
    rescan: 'Réanalyser',
    filtersLabel: 'Ressources affichées',
    filters: {
        all: 'Toutes',
        started: 'Démarrées',
        stopped: 'Arrêtées',
        failed: 'Non démarrées',
        warned: 'Avec avertissements',
    },
    find: 'Chercher une ressource',
    noMatch: 'Aucune ressource ne correspond.',
    none: 'FXServer ne connaît aucune ressource.',
    orderLabel: 'Ordre de la liste',
    orders: { folder: 'Par dossier', cost: 'Par temps serveur' },
    cost: {
        about: (span) =>
            `Le temps serveur est la durée pendant laquelle les threads Lua de chaque ressource démarrée ont tourné eux-mêmes, par seconde, sur ${span}, tel que le débogage les mesure.`,
        aboutCapture: (at) =>
            ` Une ressource dont le débogage ne mesure pas les threads montre son temps dans la capture du profileur de ${at}.`,
        threadsPage: 'Threads',
        figure: (ms) => `${ms} ms/s`,
        fromCapture: 'profileur',
        threads: (ms, span) => `Ses threads Lua ont tourné eux-mêmes ${ms} ms par seconde, sur ${span}.`,
        capture: (ms, at, ticks) =>
            `Dans la capture du profileur de ${at}, sur ${ticks} ticks\u00a0: ${ms} ms par seconde, ses ticks et ses événements.`,
        paused: 'Sa mesure s’est mise en pause un moment\u00a0: ses threads ont tourné au moins aussi longtemps.',
        doubt: 'Un de ses relevés contenait plus de temps que sa seconde\u00a0: le chiffre est douteux.',
        ranked: 'Tous les dossiers',
        label: 'Temps serveur',
    },
    states: {
        started: 'Démarrée',
        starting: 'Démarrage',
        stopped: 'Arrêtée',
        stopping: 'Arrêt en cours',
        unknown: 'État inconnu',
    },
    didNotStart: 'N’a pas démarré',
    folder: {
        started: (started, total) => `${number(started)} sur ${number(total)} démarrées`,
        build: 'Celles de FXServer',
    },
    verbs: { start: 'Démarrer', stop: 'Arrêter', restart: 'Redémarrer' },
    actionsOn: (name) => `Actions sur ${name}`,
    consoleOnly: 'Console uniquement',
    consoleOnlyTip:
        'Observer ne nomme une ressource dans une commande console qu’avec des lettres, des chiffres, _, . et -. Démarrez et arrêtez celle-ci depuis la console.',
    ago: (duration) => (duration === null ? 'à l’instant' : `il y a ${duration}`),
    last: {
        started: 'démarrée',
        stopped: 'arrêtée',
        restarted: 'redémarrée',
    },
    happened: (what, by, along, ago) => {
        const how = [along !== null && `avec ${along}`, by !== null && `par ${by}`]
            .filter((part) => part !== false)
            .join(' ');
        return how === '' ? `${what} ${ago}` : `${what} ${how}, ${ago}`;
    },
    couldNotStart: (ago) => `FXServer n’a pas pu la démarrer, ${ago}`,
    asked: {
        start: (by) => `démarrage demandé par ${by}`,
        stop: (by) => `arrêt demandé par ${by}`,
        restart: (by) => `redémarrage demandé par ${by}`,
    },
    warnings: (value) => count(value, { one: 'avertissement', other: 'avertissements' }),
    warned: (times) =>
        times === 1
            ? 'FXServer a averti une fois en la démarrant\u00a0:'
            : `FXServer a averti ${number(times)} fois en la démarrant\u00a0:`,
    heavy: (files, oversized) => {
        const streamed = count(files, { one: 'fichier streamé est', other: 'fichiers streamés sont' });
        if (oversized >= files) {
            return `${streamed} trop gros`;
        }
        return oversized === 0
            ? `${streamed} lourds`
            : `${streamed} lourds, dont ${number(oversized)} trop gros`;
    },
    missing: (files) =>
        `${count(files, { one: 'fichier nommé par son manifeste est', other: 'fichiers nommés par son manifeste sont' })} absent${files > 1 ? 's' : ''}`,
    otherWarnings: (value) =>
        `${count(value, { one: 'autre avertissement', other: 'autres avertissements' })}, dans la console`,
    restartTitle: (name) => ['Redémarrer ', name, '\u202f?'],
    stopTitle: (name) => ['Arrêter ', name, '\u202f?'],
    restartStops: (dependants, name) => [
        'Quand FXServer arrête une ressource, il arrête aussi toutes celles qui en dépendent, et ne les redémarre pas. ',
        count(dependants, { one: 'ressource démarrée dépend', other: 'ressources démarrées dépendent' }),
        ' de ',
        name,
        '\u00a0:',
    ],
    stopStops: (dependants, name) => [
        'Quand FXServer arrête une ressource, il arrête aussi toutes celles qui en dépendent. ',
        count(dependants, { one: 'ressource démarrée dépend', other: 'ressources démarrées dépendent' }),
        ' de ',
        name,
        dependants === 1 ? ' et s’arrête avec elle\u00a0:' : ' et s’arrêtent avec elle\u00a0:',
    ],
    again: (dependants, name) =>
        dependants === 1
            ? `La redémarrer une fois ${name} revenue`
            : `Les redémarrer une fois ${name} revenue`,
    againHint: (dependants) =>
        dependants === 1
            ? 'Sans cela, la ressource reste arrêtée jusqu’à ce que quelqu’un la démarre, ou que le serveur redémarre.'
            : 'Sans cela, elles restent arrêtées jusqu’à ce que quelqu’un les démarre, ou que le serveur redémarre.',
    stayStopped: (dependants) =>
        dependants === 1
            ? 'Elle reste arrêtée jusqu’à ce que quelqu’un la démarre, ou que le serveur redémarre.'
            : 'Elles restent arrêtées jusqu’à ce que quelqu’un les démarre, ou que le serveur redémarre.',
    confirmRestart: (name, total) =>
        total > 1 ? `Redémarrer ${number(total)} ressources` : `Redémarrer ${name}`,
    confirmStop: (name, total) => (total > 1 ? `Arrêter ${number(total)} ressources` : `Arrêter ${name}`),
    rescanned: {
        nothing: 'FXServer a relu ses dossiers\u00a0: rien de nouveau.',
        found: (what) => ['FXServer a relu ses dossiers\u00a0: ', what, '.'],
        added: (value) => count(value, { one: 'nouvelle ressource', other: 'nouvelles ressources' }),
        more: (value) => `${number(value)} de plus`,
        changed: (value) => count(value, { one: 'manifeste modifié', other: 'manifestes modifiés' }),
        and: ', et ',
    },
    ordering: {
        start: (name) => `Démarrage de ${name}`,
        stop: (name) => `Arrêt de ${name}`,
        restart: (name) => `Redémarrage de ${name}`,
    },
    rescanning: 'La réanalyse',
    orderFailed: (what, why) => `${what} n’a pas abouti. ${why}`,
    truncated: (listed) => `FXServer connaît plus de ressources que les ${number(listed)} listées ici.`,
    unavailable: 'Les ressources reviennent dès que le lien en direct est rétabli.',
    disk: {
        lead: 'FXServer est arrêté. Voici son dossier serveur tel que FXServer le lirait à son prochain démarrage\u00a0: aucune de ces ressources ne tourne.',
        build: 'Les ressources propres au build apparaissent une fois qu’il tourne.',
        readAgain: 'Relire',
        readFailed: 'Le dossier serveur n’a pas pu être lu.',
        filters: {
            all: 'Toutes',
            starts: 'Démarrent avec le cfg',
            notStarted: 'Non démarrées',
            problems: 'Problèmes',
        },
        notRunning: 'Ne tourne pas',
        starts: {
            starts: 'Démarre avec le cfg',
            notStarted: 'Le cfg ne la démarre pas',
            refused: 'FXServer refuse son manifeste',
            noManifest: 'Pas de fxmanifest.lua\u00a0: FXServer ne la charge pas',
            duplicate: 'Un autre dossier porte son nom\u00a0: FXServer charge le premier qu’il trouve',
        },
        folder: (starts, total) => `${number(starts)} sur ${number(total)} démarrent`,
        cfg: {
            incomplete:
                'Le cfg exécute un fichier qu’Observer n’a pas pu lire\u00a0: plus de ressources peuvent démarrer que ne le dit cette liste.',
            unreadable: 'Le cfg n’a pas pu être lu\u00a0: on ne sait pas ce qui démarre.',
        },
        missing: (names) =>
            `Le cfg démarre ${list(names)}, qu’aucun dossier ne contient\u00a0: FXServer dira ${names.length === 1 ? 'qu’il ne la trouve pas' : 'qu’il ne les trouve pas'}.`,
        truncated: (listed) =>
            `Le dossier contient plus de ressources que les ${number(listed)} listées ici.`,
        none: 'Le dossier serveur ne contient aucune ressource.',
        problems: {
            launchNotConfigured:
                'Configurez d’abord le serveur\u00a0: ses ressources apparaissent ici une fois qu’Observer connaît son dossier.',
            folderUnreadable:
                'Le dossier serveur n’a pas pu être lu\u00a0: ses ressources apparaissent une fois que FXServer tourne.',
            unsupportedGame:
                'Observer ne lit que les dossiers des serveurs GTA V\u00a0: les ressources de ce serveur apparaissent une fois que FXServer tourne.',
        },
    },
    empty: {
        stopped: {
            title: 'Le serveur ne tourne pas',
            text: 'Ses ressources apparaissent ici une fois qu’il a démarré et exécuté son cfg.',
        },
        starting: {
            title: 'Le serveur démarre',
            text: (up, total) => {
                if (up === null) {
                    return 'Ses ressources apparaissent ici une fois son cfg exécuté.';
                }
                return total === null
                    ? `Ses ressources apparaissent ici une fois son cfg exécuté\u00a0: ${resource(up)} prête${up > 1 ? 's' : ''} jusqu’ici.`
                    : `Ses ressources apparaissent ici une fois son cfg exécuté\u00a0: ${number(up)} sur ${number(total)} prêtes jusqu’ici.`;
            },
        },
        unreported: {
            title: 'FXServer n’a pas listé ses ressources',
            text: 'La liste vient du bridge d’Observer une fois le cfg exécuté. Si elle n’arrive pas, le bridge ne remonte pas\u00a0: la vue d’ensemble dit ce que fait le serveur.',
        },
    },
});
