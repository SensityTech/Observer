import type { FindingParams } from '../../api/generated/FindingParams';
import { section } from '../translation';
import { count, list, number } from './words';

const port = (value: number) => new Intl.NumberFormat('fr', { useGrouping: false }).format(value);

const endpointOf = ({ protocol, address }: FindingParams) => {
    const name = protocol === 'udp' ? 'UDP' : 'TCP';
    return address === undefined ? `un point d’accès ${name}` : `le point d’accès ${name} ${address}`;
};

const CFG_FINDINGS = {
    noEndpoint: () =>
        'N’ajoute aucun point d’accès\u00a0: FXServer n’écouterait nulle part, ni les joueurs ni Observer ne pourraient le joindre.',
    endpointInvalid: (params: FindingParams) =>
        `Ajoute ${endpointOf(params)}, qui n’est pas une seule adresse ip:port.`,
    endpointOnPanel: (params: FindingParams) =>
        `Ajoute ${endpointOf(params)} sur le port du panel\u00a0: FXServer et Observer ne peuvent pas y écouter tous les deux.`,
    endpointOnOtherServer: (params: FindingParams) =>
        `Ajoute ${endpointOf(params)}, que le serveur ${params.server ?? ''} ajoute aussi\u00a0: un seul des deux peut y écouter.`,
    endpointUnpaired: (params: FindingParams) =>
        `Ajoute ${endpointOf(params)} sans son jumeau ${params.protocol === 'udp' ? 'TCP' : 'UDP'}\u00a0: les joueurs ne peuvent pas se connecter.`,
    endpointDuplicate: (params: FindingParams) => `Ajoute de nouveau ${endpointOf(params)}.`,
    endpointReserved: (params: FindingParams) =>
        `Ajoute ${endpointOf(params)} parmi les ports de txAdmin, de 40120 à 40150\u00a0: sans souci sous Observer, mais un txAdmin qui tourne sur cet hôte les prend.`,
    portInUse: (params: FindingParams) =>
        `Ajoute ${endpointOf(params)} sur un port où FXServer ne peut pas écouter en ce moment\u00a0: un autre programme le tient, ou le système le réserve.`,
    startsMonitor: (params: FindingParams) =>
        `Lance la ressource ${params.name ?? ''} de txAdmin, qui ne tourne que sous txAdmin.`,
    setsServerMode: () =>
        'Définit txAdminServerMode\u00a0: FXServer lance de lui-même la ressource monitor de txAdmin.',
    setsMonitorMode: () => 'Définit monitorMode, que seul txAdmin lit.',
    setsObserverConvar: (params: FindingParams) =>
        `Définit ${params.name ?? ''}, qu’Observer définit à chaque lancement\u00a0: la valeur d’Observer l’emporte.`,
    plusCommand: (params: FindingParams) =>
        `Écrit ${params.name ?? ''}, que FXServer ne lit que sur sa ligne de commande.`,
    licenceMissing: () => 'Ne définit aucune clé de licence\u00a0: FXServer s’arrête au démarrage.',
    licenceUnusable: (params: FindingParams) =>
        params.licence === 'placeholder'
            ? 'Définit un texte d’exemple comme clé de licence\u00a0: FXServer s’arrête au démarrage.'
            : 'Définit une clé de licence qui ne ressemble pas à celles que donne Cfx.re.',
    maxClientsInvalid: (params: FindingParams) =>
        `Règle sv_maxclients à ${params.value ?? ''}, hors de 1 à 2048.`,
    maxClientsNeedOneSync: (params: FindingParams) =>
        `Autorise ${count(params.count ?? 0, { one: 'joueur', other: 'joueurs' })}\u00a0: plus de 32 demande OneSync activé.`,
    gameInvalid: (params: FindingParams) => `Règle gamename à ${params.value ?? ''}, ni gta5 ni rdr3.`,
    gameTwice: (params: FindingParams) => `Règle de nouveau gamename, à ${params.value ?? ''}.`,
    gameMismatch: (params: FindingParams) =>
        params.value === undefined
            ? 'Ne définit pas gamename\u00a0: FXServer fait tourner GTA V, pas RedM.'
            : `Règle gamename à ${params.value}, un autre jeu que celui de l’édition de ce serveur.`,
    noEffectOnEnhanced: (params: FindingParams) =>
        `Définit ${params.name ?? ''}, qui ne fait rien sur FiveM Enhanced${params.instead === undefined ? '' : `\u00a0: Cfx.re renvoie vers ${params.instead}`}.`,
    removedOnEnhanced: (params: FindingParams) =>
        `Exécute ${params.name ?? ''}, que FiveM Enhanced n’a plus${params.instead === undefined ? '' : `\u00a0: utilisez ${params.instead} à la place`}.`,
    poolFixedOnEnhanced: (params: FindingParams) =>
        `Agrandit le pool ${params.name ?? ''}, que FiveM Enhanced n’agrandit pas.`,
    endpointsOnEnhanced: (params: FindingParams) =>
        `Ajoute un second point d’accès ${params.protocol === 'udp' ? 'UDP' : 'TCP'}, ${params.address ?? ''}\u00a0: FiveM Enhanced en prend un de chaque.`,
    gameBuildOnEnhanced: (params: FindingParams) =>
        `Règle sv_enforceGameBuild à ${params.value ?? ''}\u00a0: FiveM Enhanced fait tourner le dernier build du jeu, ou le jeu de base avec 1.`,
    resourceMissing: (params: FindingParams) =>
        `Lance ${params.name ?? ''}, qui n’est une ressource ni du dossier serveur ni du build.`,
    resourceMissingMore: (params: FindingParams) =>
        `Lance ${count(params.count ?? 0, { one: 'autre ressource absente', other: 'autres ressources absentes' })}.`,
    execMissing: (params: FindingParams) => `Exécute ${params.target ?? ''}, qui ne peut pas être lu.`,
    execOutside: (params: FindingParams) =>
        `Exécute ${params.target ?? ''}, hors du dossier serveur\u00a0: FXServer l’exécute, Observer ne l’a pas vérifié.`,
    execResource: (params: FindingParams) =>
        `Exécute ${params.target ?? ''} depuis une ressource\u00a0: FXServer l’exécute, Observer ne l’a pas vérifié.`,
    execTooDeep: (params: FindingParams) =>
        `Exécute ${params.target ?? ''}, à plus de 5 fichiers de profondeur\u00a0: FXServer l’exécute, Observer ne l’a pas vérifié.`,
    execRepeated: (params: FindingParams) =>
        `Exécute de nouveau ${params.target ?? ''}\u00a0: FXServer l’exécute à chaque fois, et une boucle ne finit jamais.`,
    editedByTxAdmin: (params: FindingParams) =>
        `Contient ${count(params.count ?? 0, { one: 'ligne mise', other: 'lignes mises' })} en commentaire par txAdmin\u00a0: Observer les laisse telles quelles.`,
};

export const serverSetup = section('serverSetup', {
    title: 'Configuration du serveur',
    steps: 'Étapes de configuration',
    stepNames: {
        edition: 'Édition',
        folder: 'Dossier serveur',
        cfg: 'Fichier de config',
        build: 'Build FXServer',
        start: 'Vérifier et démarrer',
    },
    stepHints: {
        edition: 'FiveM Legacy, Enhanced ou RedM',
        folder: 'Choisir un dossier trouvé par Observer, ou un autre',
        cfg: 'Lu dans le dossier',
        build: 'En installer un, ou importer le vôtre',
        start: 'Rien ne tourne avant cette étape',
    },
    stepOf: (step, total, name) => `Étape ${number(step)} sur ${number(total)} · ${name}`,
    stepCount: (step, total) => `Étape ${step} sur ${total}`,
    headings: {
        edition: 'Quel jeu fait tourner votre serveur\u202f?',
        folder: 'Quel serveur Observer doit-il faire tourner\u202f?',
        cfg: 'Choisir le fichier de config',
        build: 'Choisir le build FXServer',
        start: 'Vérifier et démarrer',
    },
    later: 'Configurer plus tard',
    leave: 'Retour au panel',
    promise:
        'Observer fait tourner votre serveur là où il est. Il ne copie rien dans le dossier, et ne modifie votre cfg que pour y écrire une clé de licence que vous lui donnez.',
    promiseNew:
        'Observer n’écrit un nouveau serveur que dans le dossier vide que vous nommez\u00a0: son server.cfg et une ressource d’exemple. Il ne télécharge rien.',
    said: { passed: 'fait', failed: 'échec' },
    back: 'Retour',
    continue: 'Continuer',
    changedElsewhere:
        'Les réglages de lancement ont été modifiés dans une autre session depuis l’ouverture de la configuration. Repartez de ces réglages, puis refaites vos changements.',
    startAgain: 'Repartir des réglages enregistrés',
    edition: {
        lead: 'Chaque édition a son propre programme serveur et ses propres builds. Observer garde celle que vous choisissez\u00a0: seule cette configuration la change.',
        legend: 'Édition',
        selected: 'Sélectionnée',
        earlyAccess: 'Accès anticipé',
        games: {
            fivemLegacy: 'GTA V',
            fivemEnhanced: 'GTA V Enhanced',
            redm: 'Red Dead Redemption 2',
        },
        about: {
            fivemLegacy: 'Ce que font tourner la plupart des serveurs FiveM aujourd’hui.',
            fivemEnhanced: 'FiveM pour GTAV Enhanced, sur un serveur à lui.',
            redm: 'FXServer, avec gamename rdr3 dans le cfg.',
        },
        onesync: {
            fivemLegacy: 'OneSync désactivé, activé ou legacy',
            fivemEnhanced: 'OneSync activé',
            redm: 'OneSync désactivé, activé ou legacy',
        },
        changes: 'Ce qui change avec FiveM Enhanced',
        rows: [
            {
                name: 'Programme serveur',
                text: 'cfx-server, avec des builds numérotés à part de ceux de FXServer, qui restent où ils sont.',
            },
            { name: 'OneSync', text: 'Activé, son seul mode.' },
            {
                name: 'ID serveur',
                text: 'Un ID passe au joueur suivant dès que quelqu’un part. Les kicks et messages vérifient la licence avant d’agir.',
            },
            {
                name: 'Votre cfg',
                text: 'L’étape du fichier de config nomme ce qu’Enhanced lit autrement\u00a0: convars mortes, second point d’accès, build du jeu.',
            },
        ],
        access: 'Cfx.re propose FiveM Enhanced en accès anticipé. Sous Windows, Observer installe les builds cfx-server signés par Rockstar Games, comme ceux de FXServer. Sous Linux, il les liste mais n’en installe pas encore\u00a0: le contenu de leur archive n’a jamais été vérifié.',
        running: (from, to) =>
            `FXServer fait tourner ${from} en ce moment. Arrêtez-le avant de passer ce serveur à ${to}\u00a0: les deux ne partagent jamais un build.`,
    },
    folder: {
        searching:
            'Observer cherche aux endroits habituels de cette machine\u00a0: votre dossier personnel et la racine de chaque lecteur.',
        found: (servers) =>
            servers === 0
                ? 'Observer a cherché aux endroits habituels de cette machine et n’a trouvé aucun serveur. Indiquez-lui le vôtre ci-dessous.'
                : `Observer a cherché aux endroits habituels de cette machine et a trouvé ${count(servers, { one: 'serveur', other: 'serveurs' })}. Choisissez-en un, ou indiquez un autre endroit.`,
        searchStopped:
            'La recherche s’est arrêtée avant d’avoir tout parcouru\u00a0: si le vôtre manque, parcourez jusqu’à lui ou tapez son chemin.',
        searchFailed: (reason) => `Observer n’a pas pu fouiller cette machine. ${reason}`,
        foundHere: 'Trouvés sur cette machine',
        servers: 'Serveurs trouvés',
        selected: 'Sélectionné',
        resourceCount: (resources, truncated) =>
            `${truncated ? 'Au moins ' : ''}${count(resources, { one: 'ressource', other: 'ressources' })}`,
        onesync: {
            off: 'OneSync désactivé',
            on: 'OneSync activé',
            legacy: 'OneSync legacy',
        },
        usedByTxAdmin: 'Dans un profil txAdmin',
        clues: {
            cfxServer: 'cfx-server.exe se trouve dans le dossier.',
            gamename: 'Le cfg définit gamename rdr3.',
            fxServer: 'FXServer.exe se trouve dans le dossier.',
            streamEnhanced: 'Une ressource a un dossier stream_enhanced, que seul FiveM Enhanced lit.',
            nothing: 'Ni cfx-server.exe, ni dossier stream_enhanced, ni gamename rdr3.',
        },
        holdsBuild: {
            cfxServer: 'Contient un build cfx-server',
            fxServer: 'Contient un build FXServer',
        },
        otherEdition: (clue, found, picked) =>
            `${clue} Ce dossier fait tourner ${found}, et l’édition choisie est ${picked}.`,
        switchTo: (edition) => `Passer à ${edition}`,
        buildHere:
            'Ce dossier contient un build FXServer à côté de vos ressources. L’étape du build propose de l’importer\u00a0: Observer copie les fichiers propres au build, ceux de l’archive de Cfx.re, et rien de vos ressources ni de votre cfg.',
        port: (value) => `Port ${port(value)}`,
        portInUse: (value, program) =>
            `Port ${port(value)} ${program === null ? 'utilisé' : `pris par ${program}`}`,
        portTaken: (value, holder, txAdmin) =>
            holder.fxServer
                ? txAdmin
                    ? `FXServer écoute déjà sur le port ${port(value)}, et txAdmin est configuré pour ce serveur. Arrêtez-le dans txAdmin avant le premier démarrage ici, sinon les deux se disputeront le port.`
                    : `Un autre FXServer écoute déjà sur le port ${port(value)}. Arrêtez-le avant le premier démarrage ici, sinon les deux se disputeront le port.`
                : `${holder.program ?? 'Un autre programme'} écoute déjà sur le port ${port(value)}\u00a0: FXServer ne peut pas y démarrer tant que ce programme ne le libère pas.`,
        elsewhere: 'Ou un dossier ailleurs',
        label: 'Dossier de données du serveur',
        placeholder: 'Commencez à taper un chemin',
        hint: 'Le dossier qui contient votre dossier resources et votre server.cfg. Observer liste les dossiers de cette machine pendant la saisie.',
        browse: 'Parcourir…',
        rescan: 'Rechercher de nouveau',
        continueWith: (name) => `Continuer avec ${name}`,
        keys: { tab: 'Tab', enter: 'Entrée', up: '↑', down: '↓' },
        complete: 'compléter',
        move: 'naviguer',
        chooseAndCheck: 'choisir et vérifier',
        suggestions: 'Dossiers',
        shown: (folders, truncated) =>
            truncated
                ? `Les ${count(folders, { one: 'premier dossier', other: 'premiers dossiers' })}\u00a0: continuez à taper pour affiner.`
                : count(folders, { one: 'dossier', other: 'dossiers' }),
        noMatch: 'Aucun dossier ici ne commence ainsi.',
        kinds: {
            server: 'Dossier serveur',
            txAdminData: 'Données txAdmin',
            unreadable: 'Observer ne pourra peut-être pas le lire',
        },
        serverDetail: (resources, cfg) =>
            [resources === null ? null : count(resources, { one: 'ressource', other: 'ressources' }), cfg]
                .filter((part) => part !== null)
                .join(' · '),
        txAdminDetail: 'pas un dossier serveur',
        folderDetail: (folders, serverInside) =>
            `${count(folders, { one: 'dossier', other: 'dossiers' })}${serverInside ? ' · contient un serveur plus bas' : ''}`,
        link: 'lien',
        browser: {
            label: 'Dossiers de cette machine',
            typeInstead: 'Taper un chemin à la place',
            up: 'Dossier parent',
            current: 'Dossier actuel',
            filter: 'Filtrer les dossiers',
            filterPlaceholder: 'Filtrer',
            places: 'Emplacements',
            home: 'Dossier personnel',
            found: 'Serveurs trouvés',
            folders: (name) => `Dossiers de ${name}`,
            open: (name) => `Ouvrir ${name}`,
            holdsServer: 'contient un serveur',
            showSuggestion: 'Le montrer',
            reading: 'Lecture du dossier',
            empty: 'Aucun dossier ici.',
            noMatch: 'Aucun dossier ici ne correspond au filtre.',
            truncated:
                'Seuls les 200 premiers dossiers sont listés\u00a0: tapez le chemin pour atteindre les autres.',
            selection: 'Dossier sélectionné',
            selected: 'Sélectionné',
            checking: 'Vérification du dossier',
            resources: 'Ressources',
            inCategories: (categories) =>
                `dans ${count(categories, { one: 'catégorie', other: 'catégories' })}`,
            cfgCount: 'Fichiers de config',
            cfgFirst: (name) => `${name} en premier`,
            use: 'Utiliser ce dossier',
        },
        problems: {
            invalidPath: 'Ce chemin est inutilisable.',
            missing: 'Rien ne se trouve à ce chemin.',
            notAFolder: 'C’est un fichier, pas un dossier.',
            unreadable: 'Observer ne peut pas lister ce dossier\u00a0: vérifiez ses permissions.',
            insideObserver:
                'C’est le dossier de données d’Observer, ou un dossier dedans\u00a0: utilisez celui de votre serveur.',
            isResources: 'C’est le dossier resources\u00a0: utilisez le dossier qui le contient.',
            noResources: 'Ce dossier ne contient pas de dossier resources.',
            emptyResources: 'Son dossier resources ne contient aucune ressource.',
        },
        suggestion: 'Un dossier voisin contient un serveur\u00a0:',
        useSuggestion: 'Utiliser ce dossier',
        accepted: 'FXServer peut tourner depuis ce dossier',
        countStopped:
            'Observer a arrêté de compter à 250 catégories ou 5 000 fichiers et dossiers\u00a0: le dossier en contient plus.',
        withoutManifestCount: 'Sans manifeste',
        skipped: 'FXServer ne les démarre pas',
        withoutManifest: (names) =>
            `Sans fxmanifest.lua ni __resource.lua, FXServer ne démarre pas ${list(names)}.`,
        cfgFiles: 'Fichiers de config trouvés',
        noCfgFile:
            'Aucun cfg trouvé à la racine ni un dossier plus bas\u00a0: nommez le vôtre à l’étape suivante.',
        modes: { existing: 'Un serveur sur cette machine', new: 'Un nouveau serveur' },
        modeLabel: 'Quel serveur',
        newServer: {
            lead: 'Observer écrit un serveur de zéro dans un dossier vide\u00a0: un server.cfg et une ressource d’exemple. L’étape du fichier de config prend ensuite votre clé de licence, et FXServer vient avec le build que vous choisissez après. Observer ne télécharge rien d’autre.',
            label: 'Dossier du nouveau serveur',
            hint: 'Un dossier vide, ou un nouveau dans un dossier qui existe. Observer liste les dossiers de cette machine pendant que vous tapez.',
            port: 'Port',
            portHint: 'Les joueurs s’y connectent, en TCP et en UDP.',
            players: 'Joueurs',
            playersHint:
                'De 1 à 2\u202f048. Au-delà de 32, il faut OneSync, que vous réglez à la dernière étape.',
            checking: 'Vérification du dossier',
            exists: 'Ce dossier est vide\u00a0: Observer y écrit le serveur.',
            made: (name) => `Observer crée le dossier ${name} et y écrit le serveur.`,
            writes: 'Ce qu’Observer écrit',
            cfg: 'Les endpoints sur votre port, les joueurs, et les ressources qu’il démarre\u00a0: chat, qui vient avec le build, et l’exemple. La clé de licence s’ajoute à l’étape suivante.',
            example:
                'Affiche les événements que lève Observer, pour que vos ressources s’en inspirent. Retirez-la une fois que les vôtres le font.',
            game: 'gamename rdr3, dont RedM a besoin.',
            create: 'Créer le serveur',
            problems: {
                invalidPath: 'Ce chemin ne peut pas être utilisé.',
                parentMissing:
                    'Le dossier au-dessus n’existe pas\u00a0: Observer crée un dossier, pas ceux au-dessus.',
                notAFolder: 'C’est un fichier, pas un dossier.',
                link: 'C’est un lien vers un dossier ailleurs\u00a0: nommez le dossier lui-même.',
                notEmpty:
                    'Ce dossier contient déjà des fichiers\u00a0: choisissez-en un vide, ou un nouveau nom.',
                unreadable:
                    'Observer ne peut pas lire ce dossier ou celui au-dessus\u00a0: vérifiez leurs permissions.',
                insideObserver:
                    'C’est l’un des dossiers d’Observer, ou un dossier dedans\u00a0: choisissez un autre endroit.',
            },
            portProblems: {
                invalid: 'Le port 0 n’est pas un port où les joueurs peuvent se connecter.',
                panel: 'C’est le port du panel\u00a0: choisissez-en un autre.',
                reserved: 'Les ports 40120 à 40150 sont ceux de txAdmin\u00a0: choisissez-en un autre.',
            },
            pathMissing: 'Nommez le dossier du nouveau serveur.',
            portRange: 'Un port est un nombre de 1 à 65\u202f535.',
            playersRange: 'Entre 1 et 2\u202f048.',
        },
    },
    cfg: {
        lead: 'FXServer démarre depuis un cfg, qui exécute les autres. Ouvrez un fichier pour voir ce qu’il règle\u00a0: Observer ne fait que le lire, sauf pour une clé de licence que vous lui donnez, et les corrections se font dans vos fichiers.',
        browser: {
            label: 'Fichiers du dossier serveur',
            tree: 'Dossiers et fichiers',
            side: 'Ce qu’exécute et règle le cfg choisi',
            filter: 'Filtrer les fichiers',
            onlyCfg: 'Fichiers de config uniquement',
            empty: 'Ce dossier est vide.',
            noMatch: 'Aucun fichier ne correspond.',
            truncated: 'Seules les 500 premières entrées sont listées.',
            cannotOpen: 'Observer n’ouvre pas ce dossier.',
            neverRead: 'jamais lu',
            withheld:
                'Il contient des secrets ou appartient à FXServer ou à Observer\u00a0: Observer ne l’ouvre jamais.',
            link: 'Un lien, qu’Observer ne suit pas',
            runs: 'Exécute',
            pick: 'Ouvrez un fichier de config dans l’arborescence.',
            lines: (lines) => count(lines, { one: 'ligne', other: 'lignes' }),
            hidden: 'Secrets masqués',
            secret: 'un secret, masqué par Observer',
            text: (file) => `${file}, tel qu’Observer le lit`,
            longFile: 'Seules les 2 000 premières lignes sont affichées.',
            runBy: (file) =>
                `${file} exécute ce fichier. FXServer démarre depuis le premier fichier de la chaîne.`,
            openMain: (file) => `Ouvrir ${file}`,
            chain: 'Exécute, dans l’ordre',
            typeInstead: 'Taper le chemin à la place',
        },
        label: 'Fichier de config',
        hint: 'Relatif au dossier serveur, comme server.cfg ou configs/live.cfg.',
        checkAgain: 'Vérifier de nouveau',
        checking: 'Lecture du cfg',
        notChecked: 'Vérifiez le cfg pour continuer.',
        blocked: 'Corrigez ce qui bloque dans le cfg, puis vérifiez de nouveau.',
        problems: {
            invalidPath: 'Ce chemin est inutilisable.',
            missing: 'Aucun fichier à ce chemin dans le dossier serveur.',
            notAFile: 'C’est un dossier, pas un fichier.',
            unreadable: 'Observer ne peut pas lire ce fichier\u00a0: vérifiez ses permissions.',
            tooLarge: 'Ce fichier dépasse 1 Mo, plus que ce que contient jamais un cfg.',
        },
        folderRefused: 'Le dossier serveur ne passe plus sa vérification\u00a0: revenez-y.',
        files: 'Fichiers',
        fileStates: {
            read: 'Lu',
            missing: 'Absent',
            outside: 'Hors du dossier, non vérifié',
            resource: 'Dans une ressource, non vérifié',
            tooDeep: 'Trop profond, non vérifié',
            repeated: 'Exécuté de nouveau',
            tooLarge: 'Plus de 1 Mo, non vérifié',
            tooMany: 'Au-delà de 32 fichiers, non vérifié',
        },
        facts: 'Ce que règle le cfg',
        game: 'Jeu',
        games: { gta5: 'GTA V', rdr3: 'RedM' },
        defaultGame: 'GTA V, comme FXServer tourne sans gamename',
        endpoints: 'Points d’accès',
        protocols: { tcp: 'TCP', udp: 'UDP' },
        slots: 'Places',
        onesync: 'OneSync',
        hostname: 'Nom d’hôte',
        licence: 'Clé de licence',
        licenceForm: {
            title: 'Ajouter la clé de licence',
            about: (file) =>
                `FXServer a besoin d’une clé de Cfx.re pour démarrer. Observer l’écrit dans ${file}, conserve le fichier tel qu’il était, et ne montre la clé nulle part.`,
            key: 'Clé de Cfx.re',
            write: 'L’écrire dans le cfg',
            portal: 'Obtenir une clé sur le portail Cfx.re',
            written: (file) => `La clé est dans ${file}.`,
        },
        licences: {
            set: 'Définie',
            missing: 'Absente',
            placeholder: 'Texte d’exemple',
            malformed: 'Pas une clé Cfx.re',
            unknown: 'Introuvable\u00a0: elle est peut-être dans un cfg qu’Observer n’a pas vérifié',
        },
        notSet: 'Non défini',
        none: 'Aucun',
        findings: 'Constats',
        severities: { blocking: 'Bloquant', warning: 'Avertissement', note: 'Remarque' },
        groups: {
            blocking: (value) => `${value > 1 ? 'Bloquants' : 'Bloquant'} · ${number(value)}`,
            warning: (value) => `${value > 1 ? 'Avertissements' : 'Avertissement'} · ${number(value)}`,
            note: (value) => `${value > 1 ? 'Remarques' : 'Remarque'} · ${number(value)}`,
        },
        clean: 'Rien dans le cfg ne va contre Observer.',
        argument: (value) => `Argument supplémentaire ${number(value)} des réglages de lancement`,
        kinds: CFG_FINDINGS,
    },
    build: {
        lead: 'Le build FXServer que démarre Observer. Installez celui que recommande Cfx.re, ou importez un dossier de FXServer que vous avez déjà.',
        leadLatest:
            'Le build cfx-server que démarre Observer. Installez celui que liste Cfx.re, ou importez un dossier de cfx-server que vous avez déjà.',
        selectedBuild: 'Build sélectionné',
        selected: 'Sélectionné',
        startsFromIt: 'FXServer démarre depuis ce build.',
        recommendedBuild: 'Build recommandé',
        recommendedFor: (platform) => `Le build que recommande Cfx.re pour les serveurs ${platform}.`,
        none: 'Aucun build n’est encore sélectionné.',
        unknown: 'Les builds ne sont pas connus tant que le lien en direct est coupé.',
        install: 'Installer',
        catalogLoading: 'Lecture des builds listés par Cfx.re.',
        catalogFailed:
            'Les builds listés par Cfx.re n’ont pas pu être lus\u00a0: importez plutôt un dossier, ou réessayez plus tard.',
        catalogUnreadable:
            'Cfx.re a changé les pages d’où Observer lit ses builds, et cette version d’Observer ne sait pas les lire\u00a0: importez plutôt un dossier.',
        noRecommended:
            'Cfx.re ne recommande aucun build pour ce système en ce moment\u00a0: importez plutôt un dossier.',
        recommendedInstalled: (build) =>
            `Le build que recommande Cfx.re, ${build}, est déjà installé\u00a0: utilisez-le ci-dessous.`,
        latestBuild: 'Dernier build',
        inFolder: 'Dans votre dossier serveur',
        inFolderBadge: 'Recommandé ici',
        inFolderDetail: (path) =>
            `Un build FXServer se trouve dans ${path}. Observer copie ses propres fichiers dans ses builds\u00a0: vos ressources et votre cfg restent où ils sont.`,
        importThis: 'Importer ce build…',
        before: 'Avant le premier démarrage',
        checkAgain: 'Vérifier de nouveau',
        vcInstalled: (version) => `Visual C++ Redistributable ${version} installé`,
        vcEnough: 'Le runtime x64 dont cfx-server a besoin, à partir de Visual C++ 2017.',
        vcMissing: 'Visual C++ Redistributable absent',
        vcTooOld: (version) => `Visual C++ Redistributable ${version} trop ancien`,
        vcNeeded:
            'cfx-server a besoin du Visual C++ 2017 Redistributable x64 de Microsoft, ou d’un plus récent\u00a0: installez-le depuis Microsoft, puis vérifiez de nouveau.',
        pathsShort: 'Chemins assez courts',
        pathsShortDetail:
            'Le dossier des builds laisse les fichiers les plus profonds d’un build sous les 260 caractères de Windows.',
        pathsLong: 'Chemins trop longs',
        pathsLongDetail: (length) =>
            `Le chemin du dossier des builds fait ${length} caractères\u00a0: les fichiers les plus profonds d’un build dépasseraient les 260 de Windows. Déplacez le dossier de données d’Observer vers un chemin plus court.`,
        writable: 'Dossier des builds accessible en écriture',
        writableDetail: 'Observer peut écrire dans le dossier des builds cfx-server.',
        notWritable: 'Dossier des builds non accessible en écriture',
        notWritableDetail:
            'Observer ne peut pas écrire dans le dossier des builds cfx-server\u00a0: donnez ce droit à son compte, puis vérifiez de nouveau.',
        latestFor: (platform) => `Le seul build cfx-server que liste Cfx.re pour les serveurs ${platform}.`,
        noLatest:
            'Cfx.re ne liste aucun build cfx-server pour ce système en ce moment\u00a0: importez plutôt un dossier.',
        latestInstalled: (build) =>
            `Le build que liste Cfx.re, ${build}, est déjà installé\u00a0: utilisez-le ci-dessous.`,
        moving: 'Observer passe aux builds de cfx-server.',
        installed: 'Builds installés',
        use: (build) => `Utiliser le build ${build}`,
        otherWays: 'Autres façons',
        change: 'Changer de build',
        importTitle: 'Importer un build que vous avez',
        importDetail: 'Un dossier de FXServer, copié dans celui d’Observer.',
        choose: 'Choisir…',
        anotherTitle: 'Un autre build',
        anotherDetail: 'Chaque build listé par Cfx.re, sur la page des builds FXServer.',
        latestIs: (build) => `Le dernier est ${build}, plus récent que le recommandé.`,
        seeAll: 'Tout voir',
        goesOn: 'L’installation continue si vous quittez cette page.',
        skip: 'Passer pour l’instant',
    },
    start: {
        how: 'Comment FXServer démarre',
        lead: 'Comment FXServer démarre, puis depuis quoi.',
        summary: 'Récapitulatif',
        folder: 'Dossier serveur',
        cfg: 'Fichier de config',
        build: 'Build',
        noBuild: 'Aucun pour l’instant',
        findings: 'Constats',
        findingCount: (warnings, notes) =>
            warnings + notes === 0
                ? 'Aucun'
                : list(
                      [
                          warnings > 0
                              ? count(warnings, { one: 'avertissement', other: 'avertissements' })
                              : null,
                          notes > 0 ? count(notes, { one: 'remarque', other: 'remarques' }) : null,
                      ].filter((part) => part !== null),
                  ),
        saveAndStart: 'Enregistrer et démarrer',
        saveAndRestart: 'Enregistrer et redémarrer',
        saveOnly: 'Enregistrer seulement',
        saved: 'Enregistré. FXServer utilise ces réglages dès son prochain démarrage, redémarrage après un crash compris.',
        withoutBuild:
            'Aucun build n’est sélectionné\u00a0: FXServer ne peut pas encore démarrer. Enregistrez maintenant, puis démarrez-le une fois un build sélectionné.',
        startFailed: (reason) => `Enregistré, mais FXServer n’a pas démarré. ${reason}`,
        argumentsRefused:
            'Cet hôte refuse les arguments supplémentaires enregistrés avec les réglages de lancement, que la configuration garde tels quels. Corrigez-les dans Paramètres, sous Lancement, puis enregistrez de nouveau ici.',
        openServer: 'Ouvrir les réglages de lancement',
    },
    launch: {
        title: 'Premier lancement',
        steps: {
            started: 'FXServer démarré',
            port: 'Port ouvert',
            licence: 'Licence acceptée',
            bridge: 'Bridge d’Observer connecté',
            ready: 'Serveur prêt',
        },
        ready: 'FXServer est prêt\u00a0: les joueurs peuvent se connecter.',
        unknown: 'L’état de FXServer n’est pas connu tant que le lien en direct est coupé.',
        console:
            'La console montre la sortie de FXServer, et ce qu’Observer a trouvé dans le cfg au démarrage.',
        openConsole: 'Ouvrir la console',
        starting: 'Démarrage de FXServer',
        online: (name) => `${name ?? 'Votre serveur'} est en ligne`,
        failed: 'FXServer n’a pas démarré',
        following: 'Observer suit son premier lancement\u00a0: chaque étape se coche au passage.',
        checked: 'Ce qu’Observer vérifie',
        consoleTitle: 'Console',
        next: 'Ce que font ensuite la plupart des propriétaires',
        nextRestarts: 'Planifier les redémarrages',
        nextRestartsAbout: 'Des heures fixes ou un intervalle, annoncés d’abord à vos ressources.',
        nextStaff: 'Ajouter votre staff',
        nextStaffAbout: 'Un compte chacun, avec seulement les permissions qu’il lui faut.',
        nextBackups: 'Sauvegarder la base de données',
        nextBackupsAbout: 'Avant chaque redémarrage, vers un dossier, en SFTP ou sur S3.',
        backToSettings: 'Retour aux réglages de lancement',
        overview: 'Aller à la vue d’ensemble',
    },
});
