import type { Contest } from '../../api/generated/Contest';
import type { FileProblem } from '../../api/generated/FileProblem';
import type { LeaveReason } from '../../api/generated/LeaveReason';
import type { NotWritable } from '../../api/generated/NotWritable';
import { section } from '../translation';
import { count, list, number } from './words';

const resource = (value: number) => count(value, { one: 'ressource', other: 'ressources' });
const file = (value: number) => count(value, { one: 'fichier', other: 'fichiers' });
const duplicate = (value: number) => count(value, { one: 'doublon', other: 'doublons' });
const fix = (value: number) => count(value, { one: 'correctif', other: 'correctifs' });

const contestText = (by: Contest) => {
    switch (by.kind) {
        case 'sameName':
            return `${by.path} dans ${by.resource} porte le même nom et peut être chargé à sa place`;
        case 'sibling':
            return `${by.path}, du même nom dans la même ressource, peut être envoyé à sa place`;
        case 'requested':
            return `${by.resource} le demande avec DLC_ITYP_REQUEST`;
        case 'manifest':
            return `${by.path} dans ${by.resource} le liste`;
    }
};

const notWritableText = (why: NotWritable) => {
    switch (why.kind) {
        case 'layout':
            return `sa structure n’est pas une de celles où le correctif est prouvé (${why.detail})`;
        case 'readOnly':
            return 'il est en lecture seule';
        case 'linked':
            return 'il est atteint par un lien';
        case 'refused':
            return 'Observer ne le modifie jamais';
    }
};

const leaveReasonText = (reason: LeaveReason) => {
    switch (reason.kind) {
        case 'definitionsDiffer':
            return 'Les copies diffèrent, et seules les copies identiques sont corrigées.';
        case 'severalResources':
            return 'Les copies sont dans plusieurs ressources, qui peuvent démarrer et s’arrêter séparément.';
        case 'escrowed':
            return 'Une copie est dans une ressource protégée par l’asset escrow\u00a0: transmettez ses fichiers et entrées à son auteur.';
        case 'interior':
            return 'Une copie définit un intérieur (un MLO), dont le retrait pourrait faire disparaître tout l’intérieur.';
        case 'mixedSources':
            return 'Une copie en .ytyp rencontre une copie en .meta.';
        case 'contested':
            return `${reason.file}\u00a0: ${contestText(reason.by)}.`;
        case 'manifestDependent':
            return `${reason.file} est listé par ${reason.manifest}, qui peut ne le charger qu’avec les maps qui en ont besoin.`;
        case 'notWritable':
            return `${reason.file} ne peut pas être modifié\u00a0: ${notWritableText(reason.why)}.`;
        case 'excluded':
            return `${reason.resource} est exclue dans les réglages.`;
    }
};

const FILE_FORMATS = {
    rsc7: 'RSC7',
    escrowed: 'escrow',
    pso: 'PSO',
    rbf: 'RBF',
    xml: 'XML',
    empty: 'vide',
    unknown: 'inconnu',
};

const fileProblemText = (problem: FileProblem) => {
    switch (problem.kind) {
        case 'format':
            if (problem.found === 'escrowed') {
                return 'Chiffré par l’asset escrow.';
            }
            return problem.found === 'empty'
                ? 'Le fichier est vide.'
                : `Son format n’est pas un de ceux que l’outil lit\u00a0: ${FILE_FORMATS[problem.found]}.`;
        case 'invalid':
            return `Invalide\u00a0: ${problem.error}`;
        case 'io':
            return `Illisible\u00a0: ${problem.error}`;
    }
};

export const tools = section('tools', {
    title: 'Outils',
    gloss: 'Les problèmes du dossier serveur que FXServer ne signale pas.',
    loadFailed: 'Les outils n’ont pas pu être chargés.',
    stopFirst:
        'Arrêtez FXServer pour corriger ou annuler\u00a0: les outils ne modifient des fichiers que lorsqu’il est arrêté.',
    stateUnknown:
        'Corriger et Annuler attendent l’état de FXServer, qui n’est pas connu tant que le lien en direct est coupé.',
    archetypes: {
        title: 'Archetypes en double',
        about: 'Le client FiveM écrit un avertissement Duplicate Archetype quand deux fichiers qu’il charge définissent le même modèle de prop, de véhicule, d’arme ou de ped. Par défaut, l’outil ne corrige que les copies identiques au sein d’une même ressource. Il garde l’original de chaque fichier qu’il modifie, pour que chaque correctif puisse être annulé.',
        scan: 'Analyser maintenant',
        fix: 'Corriger',
        fixPlan: (groups, removals, files) =>
            `Corriger retire ${count(removals, { one: 'copie', other: 'copies' })} de ${file(files)}, pour ${duplicate(groups)}.`,
        fixWaits: (groups) =>
            `${count(groups, { one: 'doublon est prêt', other: 'doublons sont prêts' })} à corriger, et FXServer tourne\u00a0: les outils ne modifient des fichiers que lorsqu’il est arrêté. Arrêtez FXServer, puis appuyez sur Corriger.`,
        noReport: 'Analysez d’abord\u00a0: Corriger applique le plan du dernier rapport.',
        nothingToFix: 'Le dernier rapport n’a rien à corriger.',
        applied: 'Les correctifs du dernier rapport sont écrits. Analysez maintenant pour voir ce qui reste.',
        outdated:
            'Des fichiers ont été remis depuis le dernier rapport, qui ne les connaît pas. Analysez maintenant pour voir ce qui est de nouveau corrigeable.',
        scanned: (groups, fixable) =>
            groups === 0
                ? 'Analyse terminée\u00a0: aucun archetype n’est enregistré plus d’une fois.'
                : `Analyse terminée\u00a0: ${duplicate(groups)}, dont ${number(fixable)} corrigeables.`,
        fixed: (groups, files) =>
            `${count(groups, { one: 'doublon corrigé', other: 'doublons corrigés' })} dans ${file(files)}. FXServer les charge au prochain démarrage de leurs ressources.`,
        ended: (outcome, problem) => (problem === null ? `${outcome}.` : `${outcome}\u00a0: ${problem}`),
        lastRun: 'Dernier passage',
        noRun: 'Aucun passage pour l’instant. Analyser maintenant lit le dossier serveur et n’écrit rien.',
        when: 'Quand',
        by: 'Lancé par',
        mode: 'Mode',
        outcome: 'Résultat',
        took: (time, took) => `${time}, en ${took}`,
        triggers: {
            start: 'Observer, avant un démarrage de FXServer',
            panel: 'La page Outils',
            cli: 'La ligne de commande',
        },
        byActor: (actor) => `${actor}, sur la page Outils`,
        modes: { report: 'Rapport', fix: 'Correction', heal: 'Réparation', undo: 'Annulation' },
        outcomes: {
            done: 'Terminé',
            cancelled: 'Annulé',
            timedOut: 'Délai dépassé',
            failed: 'Échec',
        },
        running: 'En cours',
        summary: {
            groups: 'Doublons',
            fixable: 'Corrigeables',
            fixed: 'Corrigés',
            left: 'Laissés',
            filesChanged: 'Fichiers écrits',
            removals: 'Copies retirées',
            filesRestored: 'Fichiers remis',
            openChanges: 'Modifications ouvertes',
        },
        reportFrom: (time) =>
            `Les groupes ci-dessous viennent du rapport de ${time}\u00a0: le dernier passage n’en a fait aucun.`,
        stage: (groups) => `Préparer ${fix(groups)} pour le prochain redémarrage`,
        stageWaits: (groups) =>
            `${count(groups, { one: 'doublon est prêt', other: 'doublons sont prêts' })} à corriger, et FXServer tourne\u00a0: les outils ne modifient des fichiers que lorsqu’il est arrêté. Préparez le correctif et Observer l’écrit avant le prochain démarrage, ou arrêtez FXServer et appuyez sur Corriger.`,
        staged: (groups) =>
            `Préparé\u00a0: ${fix(groups)} ${groups > 1 ? 'seront écrits' : 'sera écrit'} avant le prochain démarrage de FXServer, si l’analyse prévoit alors la même chose.`,
        stagedBy: (groups, by) =>
            `${fix(groups)} ${groups > 1 ? 'préparés' : 'préparé'} par ${by}\u00a0: écrit avant le prochain démarrage de FXServer, si l’analyse prévoit alors la même chose.`,
        unstage: 'L’abandonner',
        steps: {
            label: 'Étapes',
            step: (position, title) => `${number(position)} · ${title}`,
            scanned: 'Analysé',
            review: 'Revoir',
            fix: 'Corriger',
            notScanned: 'Pas encore. Analyser maintenant lit le dossier serveur et n’écrit rien.',
            read: (resources, archetypes) =>
                `${resource(resources)}, ${count(archetypes, { one: 'archetype', other: 'archetypes' })} lus. Rien d’écrit.`,
            afterScan: 'L’analyse liste chaque doublon, avec ce qu’un correctif garderait et retirerait.',
            found: (groups, fixable, left) =>
                groups === 0
                    ? 'Aucun archetype n’est enregistré plus d’une fois.'
                    : `${duplicate(groups)}\u00a0: ${number(fixable)} prêts à corriger, ${number(left)} laissés tels quels.`,
            written: 'Écrit. Analysez maintenant pour voir ce qui reste.',
            staged: 'Préparé\u00a0: écrit avant le prochain démarrage.',
            nothing: 'Rien à corriger.',
            running:
                'FXServer tourne\u00a0: préparez le correctif pour le prochain redémarrage, ou arrêtez-le et corrigez tout de suite.',
            ready: 'Prêt\u00a0: l’original de chaque fichier modifié est gardé.',
        },
        left: {
            title: (left) =>
                `Pourquoi ${count(left, { one: 'doublon est laissé', other: 'doublons sont laissés' })}, et ce qui le changerait`,
            hint: 'Un doublon peut avoir plusieurs raisons. Deux d’entre elles sont à votre décision.',
            nothing: 'Rien à décider',
            below: 'À régler à la main, depuis la liste ci-dessous',
            escrowed: {
                title: 'Dans une ressource sous asset escrow',
                text: 'Son auteur fournit le correctif. Modifier une telle ressource est à votre décision\u00a0: Observer garde son original, comme pour tout fichier.',
                control: 'Modifier les ressources sous escrow',
            },
            differ: {
                title: 'Les copies diffèrent',
                text: 'Le jeu utilise la dernière copie enregistrée. Un correctif garde celle-ci et retire les autres, ce qui ne change rien seulement si l’ordre prévu est juste.',
                control: 'Les corriger aussi, en gardant la copie la plus récente',
            },
            manifest: {
                title: 'Listé par un manifeste de map',
                text: 'Un .ymf ou un _cache_y.dat nomme les deux fichiers, qui peuvent ne se charger qu’avec les maps qui en ont besoin. Laissé exprès.',
            },
            byHand: {
                title: 'Plusieurs ressources, un nom contesté, un intérieur ou un fichier impossible à écrire',
                text: 'Arrêter une ressource sur deux, renommer un fichier ou réparer un dossier n’est pas un changement qu’un outil doit faire de lui-même.',
            },
        },
    },
    hub: {
        lead: 'Chaque outil lit d’abord, montre ce qu’il changerait, et garde l’original de chaque fichier qu’il modifie.',
        show: 'Afficher',
        filters: {
            all: (shown) => `Tous ${number(shown)}`,
            attention: (shown) => `À regarder ${number(shown)}`,
            never: (shown) => `Jamais lancés ${number(shown)}`,
        },
        running:
            'FXServer tourne. Les outils lisent à tout moment et n’écrivent que lorsqu’il est arrêté\u00a0: un correctif préparé maintenant est mis en attente, et écrit avant le prochain démarrage.',
        kinds: { assets: 'assets', server: 'serveur', resources: 'ressources' },
        open: 'Ouvrir',
        list: 'Voir la liste',
        noneShown: 'Aucun outil dans cet état.',
        neverScanned: 'Pas encore analysé',
        noStart: 'Aucun démarrage vu depuis le lancement d’Observer',
        noStartLong:
            'Observer n’a pas démarré FXServer depuis son propre lancement. Cette liste se remplit avec ce qu’écrit FXServer en démarrant ses ressources.',
        fromStart: (when) => `d’après ce qu’a dit FXServer au démarrage du ${when}`,
        breadcrumb: 'Fil d’Ariane',
        search: 'Ressource ou fichier',
        noMatch: 'Aucun résultat.',
        more: (rows) => `Afficher plus, ${number(rows)} restants`,
        truncated: 'FXServer a averti de plus qu’Observer n’en garde.',
        columns: {
            resource: 'Ressource',
            file: 'Fichier',
            size: 'Taille',
            memory: 'Mémoire',
            asked: 'Demandé comme',
            named: 'Nommé dans',
        },
        archetypes: {
            about: 'Deux fichiers définissent le même prop, véhicule, arme ou ped. Le client avertit et en garde un.',
            none: 'Aucun doublon',
            found: (groups, fixable) => `${duplicate(groups)} · ${number(fixable)} prêts à corriger`,
            fixed: (fixed, left) =>
                left === 0
                    ? `${count(fixed, { one: 'doublon corrigé', other: 'doublons corrigés' })}`
                    : `${number(fixed)} corrigés · ${number(left)} laissés tels quels`,
            scanned: (when, took, resources) => `analysé ${when} · ${took} · ${resource(resources)}`,
            review: 'Revoir et corriger',
            again: 'Analyser de nouveau',
        },
        heavy: {
            title: 'Assets lourds',
            about: 'Les modèles et textures que FXServer juge trop lourds pour bien se streamer, comme il le dit au démarrage de leur ressource.',
            long: 'FXServer mesure chaque fichier streamé au démarrage d’une ressource, et avertit de ceux qui prennent beaucoup de mémoire\u00a0: au-delà d’une taille, il dit qu’ils peuvent empêcher des modèles de se charger. Voici cette liste, les plus lourds d’abord.',
            none: 'FXServer n’en a signalé aucun',
            found: (files, oversized) =>
                oversized === 0
                    ? count(files, { one: 'fichier lourd', other: 'fichiers lourds' })
                    : `${count(files, { one: 'fichier lourd', other: 'fichiers lourds' })} · ${number(oversized)} trop gros`,
            count: (files) => count(files, { one: 'fichier lourd', other: 'fichiers lourds' }),
            onlyOversized: 'Trop gros uniquement',
            oversized: 'Trop gros',
            size: (mib) => `${mib}\u00a0Mio`,
            memory: { physical: 'Physique', virtual: 'Virtuelle' },
            next: 'Observer allège les dictionnaires de textures (.ytd), sur FiveM pour GTAV Legacy\u00a0: cochez-les ci-dessus. Les modèles (.ydr, .ydd, .yft) ne sont pas réécrits\u00a0; un modèle s’allège dans un outil de modélisation.',
        },
        cfg: {
            title: 'Vérification du cfg',
            about: 'Les lignes du cfg qui lancent une ressource absente du dossier, règlent deux fois la même chose, ou vont contre Observer.',
            none: 'Rien à corriger',
            unread: 'Le cfg n’est pas encore lu',
            unheld: (lines) =>
                `${count(lines, { one: 'ligne lance', other: 'lignes lancent' })} une ressource absente`,
            found: (findings) =>
                `${count(findings, { one: 'vérification', other: 'vérifications' })} à regarder`,
            source: (cfgFile) => `${cfgFile}, lu à l’ouverture de cette page`,
            open: 'Ouvrir dans l’éditeur',
        },
        missing: {
            title: 'Fichiers manquants',
            about: 'Les fichiers qu’un manifeste nomme et que sa ressource ne fournit pas\u00a0: le client les demande et ne reçoit rien.',
            long: 'En démarrant une ressource, FXServer dit quels fichiers nommés par son manifeste ne sont pas dans son dossier. Un script manquant ne tourne jamais\u202f; un fichier de données manquant est demandé par chaque client qui se connecte.',
            none: 'FXServer a trouvé chaque fichier',
            found: (files, resources) =>
                `${file(files)} manquant${files > 1 ? 's' : ''} dans ${resource(resources)}`,
            count: (files) => count(files, { one: 'fichier manquant', other: 'fichiers manquants' }),
            named: (manifest, line) => `${manifest}:${line}`,
            next: 'Chacun se corrige dans sa ressource\u00a0: remettez le fichier, ou retirez sa ligne du manifeste.',
        },
        readiness: {
            about: 'Ce qui, dans les ressources et le cfg, ne passera pas tel quel sur FiveM pour GTAV Enhanced, et quoi faire.',
            none: 'Rien à changer',
            found: (blocking, convert, check) =>
                `${number(blocking)} bloquants · ${number(convert)} à convertir · ${number(check)} à vérifier`,
            source: (resources, when, elapsed) => `dans ${resource(resources)} · lu ${when}, en ${elapsed}`,
            notRead: 'Pas lu depuis le lancement d’Observer',
            open: 'Ouvrir le rapport',
            readNow: 'Lire maintenant',
        },
        staged: {
            title: 'En attente du prochain redémarrage',
            none: 'Rien en attente. Un correctif préparé pendant que FXServer tourne attend ici, et est écrit avant le prochain démarrage.',
            fix: (fixes, tool, by, when) => `${fix(fixes)} de ${tool}, préparé par ${by} le ${when}.`,
            written:
                'Avant le prochain démarrage, le dossier est analysé de nouveau\u00a0: le correctif est écrit si l’analyse prévoit la même chose, et abandonné sinon.',
            drop: 'L’abandonner',
        },
        beforeStart: {
            title: 'Avant chaque démarrage',
            label: (tool) => `${tool} avant chaque démarrage`,
            modes: { off: 'Désactivé', report: 'Rapport', fix: 'Correction' },
            hint: 'Ce que fait chaque outil avant le démarrage de FXServer. Le changer demande votre mot de passe\u202f; un démarrage n’attend jamais un outil plus longtemps que le temps qui lui est donné.',
        },
        runs: {
            title: 'Derniers passages',
            none: 'Aucun passage pour l’instant.',
            run: (tool, mode) => `${tool} · ${mode}`,
            audit: 'Chaque passage qui a écrit, dans le journal d’audit',
        },
    },
    readiness: {
        title: 'Préparation à Enhanced',
        titleEnhanced: 'Reste à finir sur Enhanced',
        lead: 'Ce qui, dans les ressources et le cfg de ce serveur, ne passera pas tel quel sur FiveM pour GTAV Enhanced, ressource par ressource, et quoi faire. Observer ne fait que lire\u00a0: rien ne change dans le dossier serveur.',
        leadEnhanced:
            'Ce serveur fait tourner FiveM pour GTAV Enhanced. Ce qui suit fonctionne encore à la manière de Legacy, ou pas du tout\u00a0: chaque constat dit quoi faire, et d’où il vient.',
        readAgain: 'Relire',
        reading: 'Lecture du dossier serveur…',
        read: (when, resources, files, elapsed) =>
            `Lu à ${when} · ${resource(resources)}, ${count(files, { one: 'script ou page', other: 'scripts et pages' })} en ${elapsed}`,
        severities: {
            blocking: 'Bloquant',
            convert: 'À convertir',
            check: 'À vérifier',
        },
        severityHints: {
            blocking: 'Ne fonctionne pas tel quel sur Enhanced',
            convert: 'Doit être converti ou migré',
            check: 'Peut se comporter autrement\u00a0: à regarder d’abord',
        },
        chipCount: (findings, severity) => `${number(findings)} ${severity.toLowerCase()}`,
        server: 'Serveur et cfg',
        serverMeta: 'Le cfg, les fichiers qu’il exécute, les réglages de lancement et le dossier serveur',
        serverNone: 'Rien dans le cfg, les réglages de lancement ou le dossier serveur.',
        resources: 'Ressources',
        resourcesMeta: (found, read) => `${number(found)} sur ${number(read)} avec des constats`,
        show: 'Afficher',
        all: 'Tout',
        rule: 'Règle',
        allRules: 'Toutes les règles',
        startedOnly: 'Démarrées uniquement',
        search: 'Ressource ou fichier',
        noMatch: 'Aucun résultat.',
        none: 'Aucune ressource n’a rien à changer.',
        notStarted: 'non démarrée',
        more: (resources) => `Afficher plus, ${resource(resources)} restante${resources > 1 ? 's' : ''}`,
        morePlaces: (places) => `${number(places)} de plus`,
        fewerPlaces: 'Afficher moins',
        launchSettings: 'réglages de lancement',
        resourceFolder: 'dossier de la ressource',
        docs: 'Docs Cfx.re',
        measured: 'Mesuré sur cfx-server, le 4 décembre 2026',
        notMeasured:
            'Non mesuré pour ce type\u00a0: cfx-server a signalé des fichiers AUDIO_GAMEDATA et AUDIO_DYNAMIXDATA manquants.',
        rules: {
            streamFolder: {
                title: 'Assets Gen8 dans stream/',
                todo: 'Convertissez-les avec Alchemist dans stream_enhanced/. stream/ se charge encore tant que stream_enhanced/ manque, mais il est obsolète.',
            },
            escrowed: {
                title: 'Protégée par l’asset escrow',
                todo: 'L’asset escrow n’est pas encore implémenté sur Enhanced. Demandez une version Enhanced à son auteur. Ses scripts sont chiffrés\u00a0: rien d’autre n’en est vérifié ici.',
            },
            csharpScript: {
                title: 'Script C# compilé pour Mono',
                todo: 'Mono est remplacé par .NET sur Enhanced\u00a0: recompilez-le avec le SDK .NET 10.',
            },
            builder: {
                title: 'La ressource est un builder',
                todo: 'Les ressources ne peuvent plus être des builders. Compilez à l’avance et livrez le résultat.',
            },
            needsBuilder: {
                title: 'Compilée au démarrage du serveur',
                todo: 'cfx-server ne fournit ni yarn ni webpack, et les ressources ne peuvent plus être des builders\u00a0: compilez-la à l’avance et retirez la dépendance.',
            },
            kvpScript: {
                title: 'Stocke des données clé-valeur sur le serveur',
                todo: 'Ses valeurs vivent dans la base clé-valeur du serveur\u00a0: migrez-la avec kvdb-migrator avant le premier démarrage sur Enhanced.',
            },
            mumbleNative: {
                title: 'Appelle des natives Mumble',
                todo: 'Mumble est obsolète au profit du nouveau système vocal.',
            },
            nuiCallbacks: {
                title: 'Enregistre des callbacks NUI',
                todo: 'Le mode strict est activé par défaut\u00a0: seule l’interface de cette ressource peut les appeler. Ajoutez nui_callback_strict_mode ’false’ à son manifeste si une autre interface le doit.',
            },
            nuiOtherResource: {
                title: 'L’interface appelle le callback d’une autre ressource',
                todo: 'Le mode strict le refuse sur Enhanced. Passez l’appel par un export de cette ressource, ou sortez-la du mode strict.',
            },
            deprecatedNative: {
                title: 'Native sans effet',
                todo: 'cfx-server dit qu’elle est obsolète et sans effet. Utilisez plutôt SetEntityDistanceCullingRadius sur les entités.',
            },
            audioDataFile: {
                title: 'Données audio Gen8',
                todo: 'cfx-server a signalé ce fichier de données manquant, là où FXServer charge son fichier .rel. Il lui faut une version Enhanced.',
            },
            kvpDatabase: {
                title: 'Base clé-valeur à migrer',
                todo: 'Passez-y kvdb-migrator une fois, avant le premier démarrage sur Enhanced.',
            },
            onesyncMode: {
                title: 'OneSync pas en mode big',
                todo: 'Enhanced ne fait tourner OneSync qu’en mode big\u00a0: réglez OneSync sur Activé dans les réglages de lancement. Observer le définit à chaque lancement, par-dessus le cfg.',
            },
            endpoints: {
                title: 'Un second point d’accès',
                todo: 'Enhanced prend un point d’accès par endpoint_add_tcp et endpoint_add_udp\u00a0: gardez-en un.',
            },
            removedConvar: {
                title: 'Réglage supprimé',
                todo: 'Il n’existe plus sur Enhanced\u00a0: retirez la ligne.',
            },
            noEffectConvar: {
                title: 'Réglage sans effet',
                todo: 'Gardé pour compatibilité, il ne fait rien\u00a0: retirez la ligne.',
            },
            replacedConvar: {
                title: 'Réglage remplacé',
                todo: 'Il n’a pas d’effet sur Enhanced\u00a0: réglez son remplaçant à la place.',
            },
            devMode: {
                title: 'Mode développeur via moo',
                todo: 'Supprimé\u00a0: mettez sv_devMode true dans le cfg à la place.',
            },
            commandNotFound: {
                title: 'Commande inconnue de cfx-server',
                todo: 'cfx-server refuse la ligne avec «\u00a0\u00a0\u00a0Command not found\u00a0\u00a0\u00a0»\u00a0: retirez-la.',
            },
            poolNotAllowed: {
                title: 'Pool qui ne peut pas grandir',
                todo: 'cfx-server refuse d’agrandir ce pool\u00a0: retirez la ligne.',
            },
            gameBuild: {
                title: 'Build du jeu plus ancien',
                todo: 'Enhanced ne prend en charge que le dernier build du jeu, chargé par défaut\u202f; sv_enforceGameBuild 1 charge le jeu de base.',
            },
        },
        replaced: (convar) =>
            convar === 'sv_useAccurateSends'
                ? 'Obsolète\u00a0: réglez plutôt sv_syncTickRate, de 1 à 120 (60 par défaut).'
                : convar === 'sv_protectServerEntities'
                  ? 'Non implémenté sur Enhanced\u00a0: utilisez sv_entityLockdown. Le message de cfx-server parle du mode orphelin.'
                  : null,
        webpackConfig:
            'Elle nomme une config webpack, que rien ne compile sur Enhanced\u00a0: livrez les fichiers compilés avec elle.',
        notes: {
            cfgUnread:
                'Le cfg n’a pas pu être lu\u00a0: chaque ressource compte comme démarrée, et aucune de ses lignes n’est vérifiée.',
            cfgIncomplete:
                'Un fichier exécuté par le cfg n’a pas été lu\u00a0: ce qu’il règle n’est pas vérifié.',
            fileTooLarge: 'Un script ou une page de plus de 8 Mio n’a pas été lu.',
            folderTooLarge: 'Un dossier de ressource contient plus de fichiers que ceux lus.',
            manifestUnreadable: 'Un manifeste n’a pas pu être lu\u00a0: ses scripts ne sont pas vérifiés.',
            manifestNotFollowed:
                'Un manifeste nomme ses scripts d’une façon qu’Observer ne suit pas\u00a0: certains peuvent manquer.',
        },
        notesTitle: (notes) => count(notes, { one: 'limite de ce rapport', other: 'limites de ce rapport' }),
        unchecked: {
            title: 'Non vérifié ici',
            items: [
                'Les ID de joueurs sont réutilisés dès qu’un joueur part.',
                'OneSync en mode big n’envoie les événements de connexion et de déconnexion d’un joueur qu’à portée.',
                'Les state bags ne se déclenchent que pour les entités qui existent, et ne répliquent que ce qui est défini.',
                'Les commandes à distance ne renvoient plus le journal\u00a0: PrintRemoteCommandLog le fait.',
                'Le mode pur est toujours actif\u00a0: pas de mods graphiques.',
            ],
            said: 'Cela dépend de ce que font les scripts à l’exécution. Cfx.re les liste dans',
            page: 'What’s Changed in FiveM for GTAV Enhanced',
        },
    },
    groups: {
        title: 'Groupes',
        meta: (total) => duplicate(total),
        noReport:
            'Pas encore de rapport\u00a0: Analyser maintenant liste chaque archetype enregistré plus d’une fois.',
        none: 'Aucun archetype n’est enregistré plus d’une fois.',
        search: 'Chercher des noms, hashes, ressources et fichiers',
        actionFilters: 'Filtrer par action',
        reasonFilters: 'Filtrer par raison',
        noMatch: 'Aucun groupe ne correspond à la recherche et aux filtres.',
        caption: 'Archetypes enregistrés plus d’une fois, avec leurs copies et ce que fait l’outil',
        archetype: 'Archetype',
        copies: 'Copies',
        difference: 'Différence',
        action: 'Action',
        sameFile: 'un seul fichier',
        escrowed: 'escrow',
        kept: 'gardée',
        removed: 'retirée',
        entry: (index) => `entrée #${index}`,
        archetypeTypes: { base: null, time: 'archetype horaire', mlo: 'intérieur' },
        item: (kind, position, line) => `élément ${kind} #${position}, ligne ${number(line)}`,
        modelInfoKinds: { weapon: 'arme', vehicle: 'véhicule', ped: 'ped' },
        differences: {
            identical: 'Identiques',
            minor: 'Distances d’affichage et limites',
            major: 'Différentes',
        },
        actions: { fixed: 'Corrigé', toFix: 'À corriger', left: 'Laissé' },
        keeps: (kept, removed) =>
            `Garde la copie ${kept}, retire ${removed.length === 1 ? 'la copie' : 'les copies'} ${list(removed.map(String))}.`,
        reasons: {
            definitionsDiffer: 'Copies différentes',
            severalResources: 'Plusieurs ressources',
            escrowed: 'Escrow',
            interior: 'Intérieur',
            mixedSources: '.ytyp et .meta',
            contested: 'Nom contesté',
            manifestDependent: 'Listé par un manifeste',
            notWritable: 'Non modifiable',
            excluded: 'Exclu',
        },
        reason: (reason) => leaveReasonText(reason),
        shown: (shown, total) =>
            shown === total
                ? `${count(total, { one: 'groupe affiché', other: 'groupes affichés' })}`
                : `${number(shown)} sur ${count(total, { one: 'groupe', other: 'groupes' })} affichés`,
        showMore: 'Afficher plus',
        truncated: (listed, total) =>
            `Le rapport liste les ${number(listed)} premiers sur ${count(total, { one: 'groupe', other: 'groupes' })}.`,
    },
    report: {
        label: 'Ce qu’a lu l’analyse',
        resources: (found, started, client, escrowed) =>
            `${resource(found)}\u00a0: ${number(started)} devraient démarrer, ${number(client)} envoyées aux clients, ${number(escrowed)} d’entre elles sous escrow`,
        ytyp: (loaded, shadowed, unreadable) =>
            `Fichiers .ytyp\u00a0: ${number(loaded)} chargés, ${number(shadowed)} masqués, ${number(unreadable)} illisibles`,
        modelInfo: (loaded, unreadable) =>
            `Fichiers .meta de model-info\u00a0: ${number(loaded)} chargés, ${number(unreadable)} illisibles`,
        registrations: (value) =>
            count(value, { one: 'archetype enregistré', other: 'archetypes enregistrés' }),
        took: (time) => `lu en ${time}`,
        shadowed: (value) => `Fichiers masqués (${number(value)})`,
        shadowedHint: 'Les clients chargent un autre fichier du même nom à leur place.',
        shadowedBy: (path, owner) => `chargé à la place\u00a0: ${path} dans ${owner}`,
        unreadable: (value) => `Fichiers illisibles (${number(value)})`,
        unreadableHint: 'Les archetypes que ces fichiers définissent sont inconnus.',
        problem: (problem) => fileProblemText(problem),
        notes: (value) => `Remarques (${number(value)})`,
        notesHint:
            'Ce qui limite la prévision des ressources qui démarrent et des fichiers que les clients chargent.',
        noteKinds: {
            orderNotGuaranteed:
                'Ce système liste les dossiers sans ordre fixe\u00a0: lequel de deux fichiers stream du même nom FXServer envoie peut différer de la prévision.',
            cfgIncomplete:
                'Un fichier exécuté par le cfg n’a pas été lu\u00a0: les ressources qu’il démarre ou arrête manquent.',
            allResources:
                'Aucun cfg n’a été lu\u00a0: chaque ressource acceptée par FXServer est considérée comme démarrée, dans l’ordre des noms.',
            unsupportedGame: 'Le cfg fait tourner un autre jeu que GTA V\u00a0: l’outil n’y fait rien.',
            missingResource: 'Le cfg nomme une ressource que FXServer ne trouve pas.',
            missingDependency:
                'Une ressource dépend d’une autre que FXServer ne trouve pas, et ne démarre pas.',
            dependencyNotStarted: 'Une dépendance d’une ressource ne démarre pas, elle non plus donc.',
            constraintNotChecked:
                'Une dépendance envers le serveur lui-même, que seul FXServer décide, est considérée comme remplie.',
            duplicateResourceName:
                'Deux dossiers de ressource portent le même nom\u00a0: FXServer utilise le premier trouvé.',
            noManifest:
                'Un dossier de ressource n’a ni fxmanifest.lua ni __resource.lua, et ne démarre jamais.',
            manifestRefused: 'FXServer refuse ce manifeste\u00a0: la ressource ne démarre jamais.',
            manifestEncrypted:
                'Le manifeste est chiffré par l’asset escrow\u00a0: ses dépendances et fichiers de données sont inconnus.',
            manifestUnreadable: 'Le manifeste n’a pas pu être lu.',
            manifestNote: 'Le manifeste utilise quelque chose que l’outil ne suit pas.',
            rpfInStream: 'Un .rpf dans stream/, que le client refuse.',
            rpfDataFile:
                'Un fichier de données RPF_FILE, dont l’archive peut définir des archetypes que l’outil ne voit pas.',
            dataFileMissing:
                'Un fichier de données model-info ne nomme aucun fichier fourni par la ressource.',
            dataFileMismatch: 'Le type d’un fichier de données model-info diffère de celui du fichier.',
            folderTooLarge:
                'Un dossier contient plus d’entrées que l’outil n’en liste\u00a0: ce qui se trouve au-delà est inconnu.',
            referenceUnreadable:
                'Un manifeste .ymf ou un _cache_y.dat n’a pas pu être lu\u00a0: les fichiers qu’il nomme sont inconnus.',
            baseGameUnseen:
                'Les archetypes de GTA V lui-même et des mises à jour de Rockstar ne sont pas lus\u00a0: une ressource qui en redéfinit un n’est pas vue.',
        },
        found: (times) => `trouvé ${count(times, { one: 'fois', other: 'fois' })}`,
        more: (value) => `et ${number(value)} de plus`,
    },
    textures: {
        title: 'Alléger les textures',
        about: 'Cochez les dictionnaires de textures à alléger, et choisissez le plus grand côté qu’une texture garde. Chaque texture qui le dépasse est divisée par deux jusqu’à tenir, dans son propre format, ses mips refaites\u00a0; les autres gardent leurs pixels. Rien n’est écrit avant le prochain démarrage de FXServer, et chaque fichier est gardé tel qu’il était, pour une annulation.',
        side: 'Plus grand côté',
        pixels: (side) => `${number(side)}\u00a0px`,
        ticked: (files) => count(files, { one: '.ytd coché', other: '.ytd cochés' }),
        noneTicked: 'Cochez un .ytd dans la liste pour le planifier.',
        tooMany: (files, most) =>
            `${count(files, { one: '.ytd coché', other: '.ytd cochés' })}\u00a0: un plan en prend ${number(most)} au plus.`,
        tick: (name) => `Alléger ${name}`,
        tickAll: 'Cocher tous les .ytd affichés',
        plan: 'Planifier',
        planned: (textures, files) =>
            textures === 0
                ? 'Rien à alléger dans les fichiers cochés.'
                : `${count(textures, { one: 'texture', other: 'textures' })} à réduire dans ${file(files)}.`,
        report: 'Dernier plan',
        reportMeta: (side, when) => `${side} · planifié ${when}`,
        caption:
            'Les fichiers planifiés, les textures que chacun réduit, et la mémoire que chacun prend avant et après',
        file: 'Fichier',
        textures: 'Textures au-delà du côté',
        weight: 'Mémoire',
        weighs: (before, after) => `${before} → ${after}`,
        texture: (width, height, newWidth, newHeight) => `${width}×${height} → ${newWidth}×${newHeight}`,
        kept: (width, height) => `${width}×${height}, gardée\u00a0: Observer n’encode pas son format`,
        left: {
            notFound:
                'Introuvable\u00a0: sa ressource, ou le fichier dans son dossier stream, n’est plus dans le dossier serveur.',
            notYtd: 'Ce n’est pas un dictionnaire de textures.',
            escrowed: 'L’escrow de FiveM protège sa ressource\u00a0: Observer ne la modifie pas.',
            linked: 'Atteint par un lien ou une jonction\u00a0: Observer n’y écrit pas.',
            refused: 'Un chemin où Observer n’écrit jamais.',
            enhanced:
                'Organisé pour GTAV Enhanced\u00a0: Observer ne réécrit pas cette organisation tant qu’elle n’est pas mesurée.',
            unreadable: 'Illisible.',
            small: 'Aucune texture ne dépasse le côté.',
            notReducible: 'Ses textures au-delà du côté sont dans des formats qu’Observer n’encode pas.',
            noGain: 'Ne prendrait pas moins de mémoire tel qu’Observer l’écrit : laissé tel quel.',
        },
        totals: (textures, files, saved) =>
            `${count(textures, { one: 'texture', other: 'textures' })} dans ${file(files)}, ${saved} de mémoire en moins`,
        stage: 'Écrire avant le prochain démarrage',
        staged: (by, when) =>
            `Mis en attente par ${by} ${when}\u00a0: écrit avant le prochain démarrage de FXServer, si les fichiers sont toujours tels que planifiés.`,
        stagedNow: (textures) =>
            `${count(textures, { one: 'texture sera allégée', other: 'textures seront allégées' })} avant le prochain démarrage de FXServer.`,
        otherStaged: 'Un plan précédent est en attente\u00a0: écrire celui-ci le remplace.',
        dropped:
            'Un démarrage a retiré ce plan sans l’écrire, ses fichiers ayant changé depuis\u00a0: planifiez-les de nouveau.',
        written: (files, when) => `Écrit dans ${file(files)} avant le démarrage du ${when}.`,
        unstage: 'Retirer',
        enhanced:
            'Observer ne réécrit pas encore les textures de FiveM pour GTAV Enhanced\u00a0: leur organisation n’est pas mesurée.',
    },
    changes: {
        title: 'Fichiers modifiés',
        backups: (bytes) => `Les copies de sauvegarde occupent ${bytes}`,
        none: 'Aucun fichier n’est modifié. Chaque correctif apparaît ici, avec la copie du fichier tel qu’il était.',
        caption: 'Fichiers modifiés par l’outil, avec les copies retirées et leurs sauvegardes',
        file: 'Fichier',
        entries: 'Copies retirées',
        backup: 'Sauvegarde',
        changed: 'Modifié',
        actions: 'Annuler',
        copyBackup: (path) => `Copier le nom de la sauvegarde de ${path}, sous data/tools/backups`,
        pending: 'En cours d’écriture',
        notYet: 'pas encore',
        keptHere: (index) => `gardée\u00a0: #${index} dans ce fichier`,
        keptIn: (path, index) => `gardée\u00a0: ${path} #${index}`,
        showAll: (value) => `Afficher les ${number(value)}`,
        showFewer: 'Afficher moins',
        undo: 'Annuler',
        undoAll: 'Tout annuler',
        undoFile: (path) => `Annuler la modification de ${path}`,
        runs: 'Modifications ouvertes par passage',
        run: (id, files, removals) =>
            `Passage ${id}\u00a0: ${file(files)}, ${count(removals, { one: 'copie retirée', other: 'copies retirées' })}`,
        undoRun: (id) => `Annuler le passage ${id}`,
        elsewhere:
            'Certains fichiers se trouvent dans un autre dossier serveur que celui des réglages de lancement. Tout annuler les laisse\u00a0: annulez-les par fichier ou par passage, dans leur propre dossier.',
        unreachable:
            'Son dossier n’existe plus, ou est désormais un autre dossier\u00a0: aucune annulation ne l’atteint. Recopiez sa sauvegarde à la main.',
        undone: (files) =>
            files === 0
                ? 'Rien n’a été remis.'
                : `${count(files, { one: 'fichier remis', other: 'fichiers remis' })}. FXServer les charge au prochain démarrage de leurs ressources.`,
        closed: 'Récemment closes',
        closedCaption: 'Modifications closes sur les 30 derniers jours, les plus récentes d’abord',
        closeReasons: {
            undone: 'Annulée',
            healed: 'Réparée',
            stale: 'Modifiée par quelqu’un d’autre',
            restored: 'Remise hors d’Observer',
            abandoned: 'Jamais écrite',
        },
        halved: (levels) =>
            levels === 1 ? 'côtés divisés par deux' : `côtés divisés par deux ${number(levels)} fois`,
        textures: {
            none: 'Aucune texture n’est allégée. Chaque plan écrit apparaît ici, avec la copie du fichier tel qu’il était.',
            caption:
                'Dictionnaires de textures allégés par Observer, avec les textures réduites et leurs sauvegardes',
            entries: 'Textures réduites',
            run: (id, files, textures) =>
                `Passage ${id}\u00a0: ${file(files)}, ${count(textures, { one: 'texture réduite', other: 'textures réduites' })}`,
        },
        formats: { ytyp: '.ytyp', modelInfo: '.meta de model-info', ytd: 'dictionnaire de textures' },
    },
    settings: {
        atStartModes: { off: 'Désactivé', report: 'Rapport', fix: 'Correction' },
        differencesModes: {
            identical: 'Identiques uniquement',
            keepLatest: 'Garder la copie la plus récente',
        },
        escrowedModes: { skip: 'Ignorer', allow: 'Autoriser' },
        excludedInvalid: 'Chaque nom fait 1 à 255 caractères sans / ni \\, et 1 000 noms au plus.',
        saved: 'Réglages enregistrés. La prochaine analyse, la prochaine correction et le prochain démarrage les utilisent.',
        changedElsewhere:
            'Ces réglages ont été modifiés dans une autre session depuis leur ouverture. Abandonnez vos changements pour voir les siens, puis refaites les vôtres.',
    },
});
