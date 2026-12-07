import type { Messages } from '../en';
import { piece } from '../translation';
import { count, number } from './words';

type Clothing = Messages['clothing'];

const garment = (value: number) => count(value, { one: 'vêtement', other: 'vêtements' });

export const clothingFlow = piece<Clothing>()({
    importPage: {
        crumb: 'Import',
        title: 'Importer des vêtements',
        lead: 'Observer lit le genre, l’emplacement, le teint et les lettres de texture dans les noms de fichiers, et ne vous demande que ce qu’il ne peut pas lire. Rien ne change dans la ressource avant l’import.',
        steps: 'Étapes de l’import',
        stepNames: ['Déposer les fichiers', 'Vérifier ce qu’Observer a lu', 'Importer'],
        into: 'Dans',
        firstWithRoom: 'Le premier pack qui a de la place',
        gender: 'Genre',
        fromNames: 'Lu dans les noms',
        allOf: (gender) => `Tous ${gender}`,
        drop: 'Déposez des fichiers YDD, YTD et YLD, des dossiers ou un .zip',
        dropAbout:
            'Un dossier de ressource FiveM fonctionne tel quel. Les fichiers .vestfile de Vestium et .dctpackage de DurtyClothTool arrivent entiers, déposés seuls.',
        packagesAlone:
            'Déposez les fichiers .vestfile et .dctpackage seuls\u00a0: ils arrivent entiers, les autres fichiers par leurs noms.',
        packagesTitle: 'Vêtements ajoutés',
        packagesDone: (garments) =>
            `${count(garments, { one: 'vêtement ajouté', other: 'vêtements ajoutés' })} depuis des fichiers Vestium et DurtyClothTool`,
        skipped: {
            dummies: (value) =>
                `${count(value, { one: 'place réservée laissée', other: 'places réservées laissées' })} de côté\u00a0: elles ne veulent rien dire une fois ajoutées à la suite`,
            invalid: (value) =>
                `${garment(value)} dont l’emplacement, le genre ou le modèle n’a pas pu être lu`,
            decorations: (value) =>
                `${count(value, { one: 'tatouage laissé', other: 'tatouages laissés' })} de côté\u00a0: une ressource ne contient pas de tatouages`,
            facialOverlays: (value) =>
                `${count(value, { one: 'overlay facial laissé', other: 'overlays faciaux laissés' })} de côté`,
            unresolvedFiles: (value) =>
                `${count(value, { one: 'fichier', other: 'fichiers' })} qu’un vêtement nomme mais que le paquet ne contient pas`,
            excessTextures: (value) =>
                `${count(value, { one: 'texture', other: 'textures' })} au-delà des 26 lettres, abandonnée${value > 1 ? 's' : ''}`,
        },
        seeGarments: 'Voir les vêtements',
        importMore: 'Importer d’autres',
        chooseFiles: 'Choisir des fichiers',
        chooseFolder: 'Choisir un dossier',
        limits: 'Un .zip à la fois. Les fichiers déjà dans la ressource sont reconnus par leur contenu et laissés de côté.',
        oneZip: 'Déposez un .zip à la fois\u00a0: un import lit une seule archive.',
        sending: 'Envoi des fichiers',
        reading: 'Lecture des dossiers',
        sent: (sent, total) => `${sent} sur ${total} envoyés`,
        namesTitle: 'Noms que lit Observer',
        names: [
            ['mp_m_freemode_01_mp_m_pack^jbib_042_u.ydd', 'Homme · Hauts · teint universel'],
            ['jbib_diff_042_a_uni.ytd', 'Texture a de ce haut'],
            ['jbib_042_u_1.ydd', 'Son modèle à la première personne'],
            ['jbib_042_u.yld', 'Sa physique de tissu'],
            ['p_head_007.ydd · p_head_diff_007_b.ytd', 'Un chapeau et sa texture b'],
        ],
        tiles: {
            garments: 'Vêtements',
            garmentsNote: (placed, waiting) => `${number(placed)} placés, ${number(waiting)} vous attendent`,
            textures: 'Textures',
            texturesNote: 'Les images deviennent des dictionnaires de textures',
            others: 'Autres fichiers',
            othersNote: 'Ni modèles ni textures\u00a0: laissés de côté',
            duplicates: 'Déjà dans la ressource',
            duplicatesNote: 'Même contenu\u00a0: laissés de côté',
        },
        unplaced: (value) =>
            `${count(value, { one: 'vêtement ne trouve', other: 'vêtements ne trouvent' })} de place dans aucun pack\u00a0: ajoutez un pack, ou libérez des places, puis importez de nouveau.`,
        needYou: 'Vous attendent',
        files: (value) => count(value, { one: 'fichier', other: 'fichiers' }),
        needYouAbout:
            'Choisissez ce qui manque\u202f; sélectionnez plusieurs lignes pour les régler d’un coup.',
        selected: (value) =>
            `${number(value)} sélectionnés\u00a0: ce que vous choisissez sur l’un s’applique à tous`,
        select: (file) => `Sélectionner ${file}`,
        reasons: {
            'unrecognized-name': 'Pas d’emplacement dans le nom',
            'missing-gender': 'Pas de genre dans le nom',
            'orphan-texture': 'Texture sans son modèle',
            'orphan-linked': 'Fichier sans son modèle',
            'conflicting-file': 'Un second fichier pour le même modèle',
            'unsupported-extension': 'Pas un fichier que lit Observer',
        },
        linked: (value) => `${count(value, { one: 'fichier', other: 'fichiers' })} avec lui`,
        genderPick: 'Genre',
        slot: 'Emplacement',
        slotPick: 'Emplacement',
        leaveOut: (file) => `Laisser de côté ${file}`,
        placed: 'Placés par Observer',
        into2: (pack, overflowed) =>
            overflowed ? `dans ${pack}, le pack demandé étant plein` : `dans ${pack}`,
        waiting: (value) =>
            `${count(value, { one: 'fichier vous attend', other: 'fichiers vous attendent' })} encore, ou laissez-les de côté.`,
        ready: 'Tout est réglé.',
        again: 'Déposer d’autres fichiers',
        import: (value) => `Importer ${garment(value)}`,
    },
    changes: {
        title: {
            new: 'Pas encore construit',
            building: 'Construction',
            ready: 'Prêt pour le prochain redémarrage',
            heldByErrors: 'Retenu par des erreurs',
            failed: 'La construction a échoué',
            deployed: 'En place',
            inError: 'En erreur depuis le redémarrage',
            rollingBack: 'Retour à la version précédente',
        },
        new: 'Rien n’a encore été construit\u00a0: le premier changement lance une construction.',
        building: (version, done, total) =>
            `La version ${number(version)} est en construction\u00a0: ${number(done)} fichiers sur ${number(total)}.`,
        ready: (version, at) =>
            `La version ${number(version)} a été construite à ${at}. FXServer la reçoit à son prochain démarrage.`,
        held: (errors, ready) =>
            `${count(errors, { one: 'erreur bloque', other: 'erreurs bloquent' })} les derniers changements. ${ready === null ? 'Rien n’est encore prêt pour le prochain démarrage.' : `Le prochain démarrage prend la version ${number(ready)}, construite avant eux.`}`,
        failed: (version, at) =>
            `La version ${number(version)} n’a pas pu être construite à ${at}. Rien n’a changé dans le dossier serveur.`,
        deployed: (version, at) => `La version ${number(version)} est en place depuis ${at}.`,
        inError: (version, since) =>
            `FXServer a signalé la ressource en erreur après la mise en place de la version ${number(version)}, à ${since}. La version précédente revient au prochain démarrage.`,
        rollingBack: (version, since) =>
            `Quelqu’un a demandé à ${since} la version d’avant ${number(version)}\u00a0: elle revient au prochain démarrage.`,
        rollback: 'Remettre la version précédente',
        rollbackAbout:
            'Au prochain démarrage de FXServer, la ressource telle qu’elle était avant cette version revient.',
        discard: 'Abandonner les changements',
        steps: [
            'Avant le démarrage de FXServer, Observer remplace la ressource du dossier serveur par la version prête, et garde celle qu’il remplace.',
            'Si FXServer ne la démarre pas, ou la signale en erreur, la version précédente revient au prochain démarrage. Tant qu’une version est en place, cette page peut aussi remettre la précédente.',
        ],
        changedTitle: 'Vêtements modifiés',
        neverDeployed: 'Depuis le début\u00a0: rien n’a encore été déployé',
        since: (version) => `Depuis la version ${number(version)}, en place`,
        nothingChanged: 'Rien n’a changé depuis la version en place.',
        where: (slot, position, gender) => `${slot} ${position} · ${gender}`,
        deploymentsTitle: 'Déploiements',
        noDeployments:
            'Aucun déploiement pour l’instant\u00a0: le premier arrive au prochain démarrage de FXServer.',
        outcomes: {
            placed: 'Mise en place',
            started: 'Démarrée',
            failed: 'Échec',
            rolledBack: 'Remise',
            rollBackAsked: 'Remise demandée',
            notStarted: 'Non démarrée',
        },
        discardTitle: 'Abandonner les changements\u202f?',
        discardAbout: (garments, version) =>
            `${count(garments, { one: 'vêtement revient', other: 'vêtements reviennent' })} à l’état de la version ${number(version)}. Cela crée une nouvelle version\u00a0: Annuler la retire.`,
        discardConfirm: (version) => `Revenir à la version ${number(version)}`,
    },
    history: {
        versions: 'Versions',
        versionsAbout: 'Chaque changement en crée une, gardée avec ses fichiers',
        head: 'Actuelle',
        inPlace: 'En place',
        by: (who, what, items) => `${who ?? 'Observer'} · ${what} · ${garment(items)}`,
        restore: 'Restaurer',
        restoreAbout:
            'Restaurer crée une nouvelle version à partir d’une ancienne\u00a0: elle attend le prochain redémarrage comme tout changement, et Annuler la retire.',
        trash: 'Corbeille',
        trashAbout: 'Les vêtements supprimés, jusqu’à ce que quelqu’un les remette',
        emptyTrash: 'La corbeille est vide.',
        deleted: (slot, at, who) => `${slot} · supprimé ${at}${who === null ? '' : ` par ${who}`}`,
        putBack: 'Remettre',
    },
    preview: {
        label: 'Le vêtement en 3D\u00a0: faites glisser pour le tourner, utilisez la molette pour zoomer',
        loading: 'Chargement du modèle…',
        level: 'Niveau de détail affiché',
        stop: 'Arrêter la rotation',
        turn: 'Tourner',
        wireframe: 'Fil de fer',
        reset: 'Revenir à la première vue',
        onPed: 'Sur le ped',
        clip: 'Clip joué par le ped',
        noClip: 'Immobile',
        playClip: 'Lire le clip',
        pauseClip: 'Mettre le clip en pause',
        clipTime: 'Temps dans le clip',
        clipAt: (at, of) => `${at}/${of} s`,
        noPed: 'Aucun ped envoyé\u00a0: envoyez ses fichiers dans Paramètres',
        onPedAbout:
            'Dessine le vêtement sur le ped freemode, à partir des fichiers de votre jeu envoyés dans les réglages des vêtements.',
        hint: 'Glisser pour tourner · molette pour zoomer',
    },
});
