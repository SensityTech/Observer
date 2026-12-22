import { section } from '../translation';
import { count, list, number } from './words';

export const cfg = section('cfg', {
    title: 'server.cfg',
    meta: (lines, started) =>
        `${count(lines, { one: 'ligne', other: 'lignes' })} · ${count(started, { one: 'lance', other: 'lancent' })} une ressource`,
    modified: (when) => `modifié ${when}`,
    viewLabel: 'Mode d’édition',
    views: { guided: 'Guidé', file: 'Fichier' },
    intro: 'Chaque champ est une ligne de votre fichier, et dit laquelle. Un enregistrement ne réécrit que ce que vous avez changé, garde vos commentaires et leur ordre, et conserve le fichier tel qu’il était. Ce qui n’est pas montré ici se modifie sous Fichier.',
    secrets: (secrets) =>
        `${count(secrets, {
            one: 'secret du fichier n’est jamais montré\u00a0: il',
            other: 'secrets du fichier ne sont jamais montrés\u00a0: chacun',
        })} apparaît dans le texte sous la forme <<secret-1>>, et reste tel quel tant que vous ne le remplacez pas.`,
    reading: 'Nouvelle lecture du texte…',
    done: {
        saved: 'Enregistré. FXServer lit son cfg au démarrage\u00a0: le changement s’applique à son prochain démarrage.',
        restored: 'La version est remise en place. Elle s’applique au prochain démarrage de FXServer.',
    },
    conflict:
        'Le fichier a changé sur le disque depuis sa lecture ici\u00a0: rien n’a été enregistré. Copiez ce qu’il vous faut depuis la vue Fichier, puis relisez le fichier.',
    moved: 'Le fichier a changé sur le disque pendant que vous le modifiiez\u00a0: un enregistrement serait refusé. Copiez ce qu’il vous faut depuis la vue Fichier, puis relisez le fichier.',
    readAgain: 'Relire le fichier',
    failed: (reason) => `Rien n’a été enregistré. ${reason}`,
    openSetup: 'Ouvrir la configuration du serveur',
    refused: {
        notConfigured:
            'FXServer n’a pas encore de réglages de lancement\u00a0: la configuration du serveur indique à Observer votre dossier serveur et son cfg.',
        missing: 'Le cfg des réglages de lancement n’est pas dans le dossier serveur.',
        notAFile:
            'Le cfg des réglages de lancement est un lien ou un dossier\u00a0: Observer n’écrit qu’un fichier ordinaire.',
        unreadable: 'Observer ne peut pas lire le cfg des réglages de lancement.',
        readOnly:
            'Le cfg est en lecture seule sur l’hôte\u00a0: un enregistrement n’a pas pu l’écrire. Retirez cet attribut, puis relisez-le.',
        tooLarge: 'Le cfg dépasse 512 Kio, plus que ce que cette page modifie\u00a0: changez-le sur l’hôte.',
        notUtf8:
            'Le cfg n’est pas du texte UTF-8\u00a0: un enregistrement d’ici changerait ses lettres accentuées. Enregistrez-le en UTF-8 sur l’hôte, puis relisez-le.',
        holdsMarks:
            'Le cfg contient du texte écrit comme les repères qui remplacent ses secrets ici (<<secret-1>>)\u00a0: cette page ne pourrait pas les distinguer. Modifiez cette ligne sur l’hôte.',
    },
    guided: {
        list: 'Ce que voient les joueurs dans la liste des serveurs',
        access: 'Places, adresse et clés',
        fields: {
            sv_hostname: 'Nom du serveur',
            sv_projectName: 'Nom du projet',
            sv_projectDesc: 'Description',
            tags: 'Tags',
            locale: 'Langue',
            sv_maxclients: 'Places',
            sv_enforceGameBuild: 'Build du jeu',
            sv_licenseKey: 'Clé de licence',
            steam_webApiKey: 'Clé Steam Web API',
        },
        at: (written, line) => `${written} · ligne ${line}`,
        lastOf: (written, line, times) =>
            `${written} · ligne ${line}, la dernière des ${number(times)}, celle que garde FXServer`,
        absent: (line) => `absent du fichier\u00a0: un enregistrement ajoute une ligne ${line}`,
        unwritable:
            'Un cfg ne peut pas contenir de guillemet double ni de saut de ligne dans une valeur. Modifiez cette ligne sous Fichier.',
        secretKept: 'Défini dans le fichier, et jamais montré.',
        replace: 'Remplacer',
        keepSecret: 'Garder celui du fichier',
        endpoint: 'Adresse de jeu',
        endpointAt: (tcp, udp) => `endpoint_add_tcp, endpoint_add_udp · lignes ${tcp} et ${udp}`,
        endpointLine: (protocol, address, line) => `${protocol} ${address} · ligne ${line}`,
        noEndpoint: 'Le fichier n’ouvre aucune adresse.',
        endpointsInFile:
            'Un seul champ modifie l’adresse quand le fichier ouvre la même en TCP et en UDP, une fois chacune. Tout autre cas se modifie sous Fichier.',
        resources: 'Ressources lancées, dans l’ordre',
        resourcesHint: 'Désactivé met la ligne en commentaire.',
        missing: 'Absente du dossier serveur',
        starts: (name) => `Lancer ${name}`,
        shared: 'Cette ligne contient plus d’une commande\u00a0: modifiez-la sous Fichier.',
        added: 'Ajoutée',
        remove: (name) => `Ne pas ajouter ${name}`,
        noResource: 'Le fichier ne lance aucune ressource.',
        missingCount: (missing) =>
            missing === 1
                ? 'Une ligne lance quelque chose que le dossier serveur ne contient pas\u00a0: FXServer la saute à chaque démarrage.'
                : `${number(missing)} lignes lancent quelque chose que le dossier serveur ne contient pas\u00a0: FXServer les saute à chaque démarrage.`,
        truncated: 'Le fichier a plus de lignes que celles listées ici.',
        add: 'Lancer une autre ressource',
        addHint: 'chat, ou [maps]',
        addAction: 'Ajouter',
        notAName:
            'Un nom de ressource ne contient ni espace, ni guillemet, ni point-virgule, ni signe de commentaire.',
        alreadyStarted: (name) => `${name} est déjà lancée.`,
    },
    file: {
        label: 'Le fichier',
        text: (file) => `Texte de ${file}`,
        caret: (line, column) => `ligne ${line}, colonne ${column}`,
        find: 'Chercher',
        notFound: 'Introuvable',
    },
    checks: {
        title: 'Vérifications',
        hint: 'Relu pendant la saisie.',
        checking: 'Lecture…',
        commentOut: 'Mettre la ligne en commentaire',
        summary: (findings) =>
            `${count(findings, { one: 'vérification', other: 'vérifications' })} à regarder dans la vue Fichier`,
    },
    bar: {
        unchanged: 'Aucun changement',
        changed: (lines) => `${count(lines, { one: 'ligne modifiée', other: 'lignes modifiées' })}`,
        pending: 'Changements non enregistrés',
        applies:
            'Un enregistrement s’applique au prochain démarrage de FXServer, demande votre mot de passe, et conserve le fichier tel qu’il était.',
        changes: 'Voir les changements',
        discard: 'Abandonner',
        versions: (kept) => (kept === 0 ? 'Versions précédentes' : `Versions précédentes · ${number(kept)}`),
        save: 'Enregistrer',
    },
    changes: {
        title: 'Ce que change un enregistrement',
        none: 'Rien\u00a0: le fichier contient déjà ce texte.',
        lineEnds: 'Seules les fins de ligne diffèrent.',
        summary: (added, removed) =>
            `${count(added, { one: 'ligne ajoutée', other: 'lignes ajoutées' })}, ${number(removed)} retirée${removed > 1 ? 's' : ''}. Les secrets apparaissent comme [REDACTED].`,
        more: 'D’autres changements suivent, qui ne sont pas montrés ici.',
        lines: 'Lignes modifiées',
    },
    versions: {
        title: 'Versions précédentes',
        intro: 'Le fichier tel qu’il était avant chaque enregistrement depuis cette page, les 20 derniers. En remettre une garde aussi le fichier actuel comme version.',
        none: 'Aucune pour l’instant\u00a0: le premier enregistrement conserve le fichier tel qu’il est.',
        row: (by, lines, size) =>
            `remplacé par ${by} · ${count(lines, { one: 'ligne', other: 'lignes' })} · ${size}`,
        compare: 'Comparer avec le fichier',
        hide: 'Masquer',
        putBack: 'Remettre',
        dirty: 'Enregistrez ou abandonnez vos changements avant de remettre une version.',
        failed: (reason) => `La version n’a pas été remise. ${reason}`,
        lines: 'Lignes que la remise change',
    },
});

export const overview = section('overview', {
    title: 'Vue d’ensemble',
    verdict: {
        fine: 'tout va bien',
        look: (things) =>
            `${count(things, { one: 'point demande', other: 'points demandent' })} un coup d’œil`,
        unknown: 'état pas encore connu',
        stopped: 'le serveur est arrêté',
        starting: 'le serveur démarre',
        stopping: 'le serveur s’arrête',
    },
    comingUp: {
        title: 'À venir',
        recovery: 'Redémarrage après la panne',
        restart: 'Redémarrage planifié',
        afterBackup: (restart) => `${restart}, après sauvegarde`,
        backup: 'Sauvegarde de la base',
        oneOff: 'Redémarrage prévu à la main',
        delayed: (time) => `Redémarrage planifié, décalé de ${time}`,
        nextStart: (build) => `Build ${build} au prochain démarrage`,
        pending: (build) => `Build ${build} au prochain redémarrage planifié`,
        probation: (build) => `Fin de la période d’essai du build ${build}`,
        nothing: 'Rien de prévu.',
    },
    recent: {
        title: 'Récemment',
        started: (build) => (build === null ? 'Démarré' : `Démarré sur le build ${build}`),
        resources: (started) => count(started, { one: 'ressource', other: 'ressources' }),
        start: 'Démarré',
        restart: 'Redémarré',
        crash: 'Planté',
        backup: (size) => (size === null ? 'Sauvegarde de la base' : `Sauvegarde de la base · ${size}`),
        copies: (stored, total) => `${number(stored)} sur ${count(total, { one: 'copie', other: 'copies' })}`,
        backOnline: (after) => `de retour après ${after}`,
        nothing: 'Rien sur les dernières 24 heures.',
    },
    measures: 'Toutes les mesures de FXServer, de l’hôte et d’Observer',
    period: {
        label: 'Période',
        choices: { '24h': 'Dernières 24 h', '7d': '7 derniers jours' },
        over: { '24h': 'les dernières 24 h', '7d': 'les 7 derniers jours' },
    },
    sections: { players: 'Joueurs', stability: 'Stabilité' },
    dropsChart: {
        unavailable: 'Le graphique du taux de départs n’a pas pu s’afficher. Rechargez la page pour le voir.',
        loading: 'Chargement du graphique du taux de départs',
    },
    figures: {
        unknown: 'n/d',
        failed: 'Lecture impossible',
        dropsOff: 'Les départs des joueurs sont désactivés',
        online: 'En ligne',
        of: (max) => `/ ${max}`,
        peak: (players, when) => `Pic de ${players} ${when}`,
        peakAt: (time) => `à ${time}`,
        peakOn: (day, time) => `le ${day} à ${time}`,
        noPeak: (over) => `Personne sur ${over}`,
        playersToday: 'Joueurs aujourd’hui',
        playersWeek: 'Joueurs, 7 jours',
        newToday: (fresh, yesterday) =>
            `${count(fresh, { one: 'nouveau', other: 'nouveaux' })} · ${number(yesterday)} hier`,
        newWeek: (fresh, before) =>
            `${count(fresh, { one: 'nouveau', other: 'nouveaux' })} · ${number(before)} la semaine d’avant`,
        session: 'Session typique',
        sessionLonger: (limit) => `${limit}+`,
        sessions: (sessions, played) =>
            `${count(sessions, { one: 'session', other: 'sessions' })} · ${played} joués`,
        noSession: 'Aucune session terminée',
        ping: 'Ping',
        ms: 'ms',
        slowest: (ms) => `Les 5 % les plus lents : ${ms} ms ou plus`,
        noPing: 'Personne de connecté',
        drops: 'Départs inattendus',
        ofSessions: 'des sessions',
        crashShare: (share) => `Dont ${share} de crashs`,
        noDrop: 'Aucun départ inattendu',
        kicks: 'Kicks et bans',
        kicksUnit: (kicks) => (kicks < 2 ? 'kick' : 'kicks'),
        byStaff: (kicks, bans) =>
            `${number(kicks)} par le staff · ${count(bans, { one: 'ban', other: 'bans' })}`,
        staffKicks: 'par le staff',
        bansOnly: (bans) => count(bans, { one: 'ban', other: 'bans' }),
        server: 'Serveur',
        onlineUnit: 'en ligne',
        runs: (crashes, hangs, restarts) =>
            [
                count(crashes, { one: 'crash', other: 'crashs' }),
                count(hangs, { one: 'blocage', other: 'blocages' }),
                count(restarts, { one: 'redémarrage', other: 'redémarrages' }),
            ].join(' · '),
        notWatched: 'Observer ne tournait pas',
        tick: 'Tick du serveur',
        faster: '95 % des ticks plus rapides',
        overBudget: (share, budget) => `${share} au-delà du budget de ${budget} ms`,
        noTick: 'Aucun tick mesuré',
    },
    attention: {
        title: 'À regarder',
        meta: (items, over) => `${number(items)} sur ${over}`,
        nothing: (over) => `Rien à regarder sur ${over}.`,
        foot: 'Les crashs, blocages et alertes des dernières 24 h, l’état des sauvegardes et du disque, puis ce qui s’est dégradé sur la période.',
        chips: {
            backup: 'Sauvegarde',
            disk: 'Disque',
            rising: 'En hausse',
            newCrash: 'Nouveau crash',
            crashAgain: 'Crashs répétés',
            kicks: 'Kicks',
            errors: 'Erreurs',
            memory: 'Mémoire',
            handles: 'Handles',
        },
        backupFailed: 'La dernière sauvegarde de la base de données a échoué.',
        backupPartial: (stored, total) =>
            `La dernière sauvegarde de la base de données n’est arrivée que dans ${number(stored)} de ses ${number(total)} destinations.`,
        copyFailed: (destination, problem) => `${destination}\u00a0: ${problem}`,
        stateCopyLate: (last) =>
            last === null
                ? 'La copie quotidienne de la base d’Observer, qui contient les comptes et les bans, n’a encore jamais pu être faite\u00a0: le journal d’Observer dit pourquoi.'
                : `La copie quotidienne de la base d’Observer, qui contient les comptes et les bans, n’a pas été faite depuis le ${last}\u00a0: le journal d’Observer dit pourquoi.`,
        diskFull: (free, total) =>
            `Le disque du dossier de données d’Observer est presque plein\u00a0: il reste ${free} sur ${total}.`,
        dropsRising: (change, now, before) =>
            `Les départs inattendus ont augmenté de ${change} : ${now} pour 100 heures-joueur, contre ${before} avant.`,
        newCrash: (crashes, players) =>
            `${count(crashes, { one: 'crash', other: 'crashs' })}, ${count(players, { one: 'joueur', other: 'joueurs' })}.`,
        afterChange: (after, names) =>
            names === null
                ? `Il a commencé ${after} après un changement.`
                : `Il a commencé ${after} après un changement de ${names}.`,
        repeat: (players) =>
            `${count(players, { one: 'joueur a', other: 'joueurs ont' })} crashé 3 fois ou plus sur les 7 derniers jours.`,
        kicking: (kicks, change) =>
            `a kické ${count(kicks, { one: 'joueur', other: 'joueurs' })}, ${change} par rapport à avant.`,
        errors: (errors, resources) =>
            resources.length === 0
                ? `${count(errors, { one: 'erreur', other: 'erreurs' })} dans la console depuis le démarrage de FXServer.`
                : `${count(errors, { one: 'erreur', other: 'erreurs' })} dans la console depuis le démarrage de FXServer, dans ${list(resources)}.`,
        memory: (rate) =>
            `La mémoire de FXServer augmente de ${rate} par heure depuis le démarrage : fuite possible.`,
        handles: (rate) =>
            `Les handles de FXServer augmentent de ${rate} par heure depuis le démarrage : fuite possible.`,
        links: {
            diagnostics: 'Diagnostics',
            stability: 'Stabilité',
            signatures: 'Signatures de crash',
            kicking: 'Ressources qui kickent',
            findings: 'Constats de la console',
            measures: 'Mesures',
        },
    },
    availability: {
        title: 'Disponibilité',
        online: (share, over) => `En ligne ${share} sur ${over}`,
        notWatched: (over) => `Observer n’a pas tourné sur ${over}`,
        states: {
            up: 'En ligne toute l’heure',
            part: 'Hors ligne une partie de l’heure',
            down: 'Hors ligne la plus grande partie de l’heure',
            none: 'Observer ne tournait pas',
        },
        cell: (hour, state) => `${hour} · ${state}`,
        offlineFor: (cell, offline) => `${cell}, hors ligne ${offline}`,
        caption: 'Les heures où le serveur n’a pas été en ligne tout du long',
        allOnline: (over) => `Le serveur a été en ligne tout du long sur ${over}.`,
        restart: (time) => `Redémarrage ${time}`,
        crash: (time) => `Crash ${time}`,
        crashBack: (time, after) => `Crash ${time}, de retour après ${after}`,
        hang: (time) => `Blocage ${time}`,
        stop: (time) => `Arrêt ${time}`,
        restarts: (value) => count(value, { one: 'redémarrage', other: 'redémarrages' }),
        crashes: (value) => count(value, { one: 'crash', other: 'crashs' }),
        hangs: (value) => count(value, { one: 'blocage', other: 'blocages' }),
        stops: (value) => count(value, { one: 'arrêt', other: 'arrêts' }),
        degraded: (total, parts) =>
            parts.length === 0 ? `Dégradé ${total}` : `Dégradé ${total} : ${parts.join(', ')}`,
        neverDegraded: 'Jamais dégradé',
        problem: (word, duration) => `${word} ${duration}`,
        problems: {
            mainThreadStalled: 'thread principal figé',
            heartbeatLate: 'heartbeat en retard',
            watchdogBark: 'watchdog en alerte',
            httpLate: 'endpoint HTTP en retard',
        },
    },
    start: {
        title: (started) => `${count(started, { one: 'ressource démarrée', other: 'ressources démarrées' })}`,
        ofPlanned: (planned) => `sur les ${number(planned)} que lance le cfg`,
        ofFound: (found) =>
            `sur les ${number(found)} trouvées par FXServer\u202f; le cfg décide combien il en lance`,
        progress: 'Ressources démarrées',
        progressText: (started, of) => `${number(started)} sur ${number(of)}`,
        now: 'En cours de démarrage',
        nowAt: (file, line, lasted) => `${file} ligne ${number(line)}, depuis ${lasted}`,
        nowOf: (done, of) => `${number(done)} sur ses ${number(of)} sont prêtes`,
        nowScripts: (resource) => `FXServer charge les scripts serveur de ${resource}.`,
        quiet: 'FXServer n’écrit rien pendant qu’il démarre une ressource\u00a0: une ressource avec des milliers de fichiers streamés peut prendre des minutes.',
        unread: 'Observer n’a pas pu lire toutes les commandes du cfg\u00a0: il ne peut pas dire où en est FXServer.',
        over: 'Toutes les commandes du cfg qui lancent une ressource ont été exécutées. FXServer termine son démarrage.',
        last: 'Dernière démarrée',
        lastAgo: (ago, warnings) =>
            warnings === 0
                ? `il y a ${ago}`
                : `il y a ${ago}, avec ${count(warnings, { one: 'avertissement', other: 'avertissements' })}`,
        none: 'Aucune pour l’instant.',
        failed: (failed) =>
            `${count(failed, { one: 'ressource n’a', other: 'ressources n’ont' })} pas démarré.`,
        openConsole: 'La console dit pourquoi',
        silent: (silence, left) =>
            `Aucune ressource n’a démarré depuis ${silence}. Dans ${left}, Observer considère ce démarrage comme bloqué et le relance.`,
        overdue: (silence) =>
            `Aucune ressource n’a démarré depuis ${silence}. Observer considère ce démarrage comme bloqué.`,
        silence: 'Silence avant de considérer le démarrage comme bloqué',
        extend: (minutes) => `Donner ${number(minutes)} min de plus à ce démarrage`,
        extendFailed: (reason) => `Ce démarrage n’a pas reçu plus de temps. ${reason}`,
        hangDetection: 'Détection de blocage',
        slowest: 'Les plus lentes jusqu’ici',
        slowestHint: 'de la ressource démarrée avant chacune jusqu’à son propre démarrage',
        seconds: (seconds) => `${seconds} s`,
    },
    stateTitle: 'FXServer',
    notConfigured: 'FXServer n’a pas encore de réglages de lancement.',
    notConfiguredOwner: 'La configuration du serveur indique à Observer votre dossier serveur et son cfg.',
    notConfiguredOther: 'Le propriétaire les enregistre dans la configuration du serveur.',
    invalid: 'Cet hôte refuse les réglages de lancement enregistrés.',
    invalidOwner: 'Corrigez-les dans Paramètres, sous Lancement, avant le prochain démarrage.',
    invalidOther: 'Le propriétaire les corrige dans Paramètres, sous Lancement.',
    noBuild: 'Aucun build n’est encore sélectionné.',
    noBuildHint: 'Installez-en ou importez-en un sur la page Builds FXServer.',
    openServer: 'Ouvrir les réglages de lancement',
    openSetup: 'Configurer le serveur',
    openArtifacts: 'Ouvrir la page Builds FXServer',
    buildProbation: (build, until) => `Build ${build}, en période d’essai jusqu’à ${until}`,
    buildProbationWaiting: (build) => `Build ${build}, en période d’essai`,
    buildBack: (build, from) => `Build ${build}, revenu de ${from}`,
    buildNextStart: (build, next) => `Build ${build}, ${next} au prochain démarrage`,
    buildPending: (build, pending) => `Build ${build}, ${pending} au prochain redémarrage planifié`,
    buildPassed: (build, at) => `Build ${build}, période d’essai validée ${at}`,
    utcClock: (clock) => `${clock} UTC`,
});
