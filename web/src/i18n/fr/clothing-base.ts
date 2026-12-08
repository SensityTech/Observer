import type { VersionCause } from '../../api/generated/clothing/VersionCause';
import type { Messages } from '../en';
import { piece } from '../translation';
import { count, list, number } from './words';

type Clothing = Messages['clothing'];

const garment = (value: number) => count(value, { one: 'vêtement', other: 'vêtements' });

const EDIT_NAMES: Record<string, string> = {
    removeItems: 'une suppression',
    replaceWithDummies: 'une réservation de places',
    renameItem: 'un renommage',
    moveItem: 'un déplacement dans l’emplacement',
    changeSlot: 'un changement d’emplacement',
    changeGender: 'un changement de genre',
    setSkin: 'un changement de teint',
    setHighHeels: 'une hauteur de talon',
    setHairSwitch: 'les cheveux sous un masque',
    setHairScale: 'les cheveux sous un chapeau',
    setPropRenderAlpha: 'la transparence d’un prop',
    setAudioPreset: 'un son',
    setBehaviourFlags: 'les flags',
    setShopHidden: 'les magasins',
    setTags: 'les tags',
    setCreator: 'le créateur',
    duplicateItems: 'une copie',
    addDummies: 'des places réservées ajoutées',
    removeTexture: 'une texture retirée',
    moveTexture: 'une texture déplacée',
    addDummyTexture: 'une lettre réservée',
    transferTexture: 'une texture donnée à un autre vêtement',
    sortTextures: 'les textures réordonnées',
    addTextures: 'des textures ajoutées',
    replaceTexture: 'une texture remplacée',
    attachEnhanced: 'des fichiers Gen9 ajoutés',
    clearEnhanced: 'des fichiers Gen9 retirés',
    attachFirstPerson: 'un modèle première personne ajouté',
    clearFirstPerson: 'un modèle première personne retiré',
    attachPhysics: 'une physique de tissu ajoutée',
    clearPhysics: 'une physique de tissu retirée',
    addPack: 'un nouveau pack',
    updatePack: 'les réglages d’un pack',
    removePack: 'un pack retiré',
    moveToPack: 'un déplacement vers un autre pack',
    compactPacks: 'les packs compactés',
    rebalanceProps: 'les props rééquilibrés',
    setOptions: 'les options de construction',
    setDetails: 'les détails de la ressource',
    setDuplicateExclusions: 'les doublons gardés',
    setFormat: 'un format de sortie',
    removeFormat: 'un format de sortie retiré',
    duplicateTexture: 'une texture dupliquée',
    optimiseTextures: 'des textures optimisées',
    cleanModels: 'des modèles nettoyés',
    changeModels: 'un modèle changé',
    replaceEmbedded: 'une texture embarquée remplacée',
    generateLods: 'des niveaux de détail créés',
    setDisabledRules: 'les vérifications désactivées',
    setWaiver: 'une vérification laissée passer',
    mergeAddonPacks: 'les packs addon fusionnés',
    keepSuiteNames: 'les noms des collections suivantes déjà construites gardés',
};

export const clothingBase = piece<Clothing>()({
    slots: {
        head: 'Tête',
        berd: 'Masques',
        hair: 'Cheveux',
        uppr: 'Bras',
        lowr: 'Jambes',
        hand: 'Sacs',
        feet: 'Chaussures',
        teef: 'Colliers',
        accs: 'Sous-hauts',
        task: 'Gilets',
        decl: 'Décalcomanies',
        jbib: 'Hauts',
        p_head: 'Chapeaux',
        p_eyes: 'Lunettes',
        p_ears: 'Boucles d’oreilles',
        p_mouth: 'Bouche',
        p_lhand: 'Main gauche',
        p_rhand: 'Main droite',
        p_lwrist: 'Montres',
        p_rwrist: 'Bracelets',
        p_hip: 'Hanche',
        p_lfoot: 'Pied gauche',
        p_rfoot: 'Pied droit',
        p_unk1: 'Autre prop 1',
        p_unk2: 'Autre prop 2',
    },
    flags: {
        bulky: 'Volumineux',
        notInCar: 'Retiré en véhicule',
        armoured: 'Blindé',
        lightlyArmoured: 'Légèrement blindé',
        defaultHelmet: 'Casque de moto',
        randomHelmet: 'Casque aléatoire',
        flightHelmet: 'Équipement de vol',
        hideInFirstPerson: 'Masqué en vue à la première personne',
        usePhysicsHat: 'Physique du chapeau',
        pilotHelmet: 'Équipement de pilote',
    },
    severities: {
        error: 'Erreur',
        warning: 'Avertissement',
        message: 'Remarque',
    },
    issues: {
        'invalid-resource-name': {
            title: 'Nom de ressource refusé',
            about: 'Un nom de ressource ne prend que des minuscules, des chiffres et _\u00a0: FiveM casse sur tout le reste.',
        },
        'duplicate-item-id': {
            title: 'Deux vêtements partagent un ID',
            about: 'Le projet a été modifié hors d’Observer.',
        },
        'missing-skin-type': {
            title: 'Pas de teint',
            about: 'Un composant demande _u (universel) ou _r (teint)\u00a0: la construction ne peut pas nommer son fichier.',
        },
        'unexpected-skin-type': { title: 'Teint sur un prop', about: 'Les props ne prennent pas de teint.' },
        'missing-asset': {
            title: 'Modèle absent',
            about: 'Le vêtement n’a pas de .ydd\u00a0: importez-le de nouveau.',
        },
        'unexpected-asset': {
            title: 'Place réservée avec un fichier',
            about: 'Une place réservée ne contient aucun modèle.',
        },
        'texture-missing-asset': {
            title: 'Texture absente',
            about: 'Une texture n’a pas de .ytd\u00a0: importez-la de nouveau.',
        },
        'texture-unexpected-asset': {
            title: 'Lettre réservée avec un fichier',
            about: 'Une lettre réservée ne contient aucune texture.',
        },
        'too-many-textures': {
            title: 'Plus de 26 textures',
            about: 'Le jeu prend 26 textures par vêtement, de a à z.',
        },
        'texture-order-mismatch': {
            title: 'Lettres dans le désordre',
            about: 'Les noms de fichiers donnent d’autres lettres que la liste\u202f; la construction suit la liste.',
        },
        'no-textures': { title: 'Aucune texture', about: 'Le vêtement n’affiche rien en jeu.' },
        'invalid-pack-name': {
            title: 'Nom de pack refusé',
            about: 'Un nom de collection ne prend que des minuscules, des chiffres et _.',
        },
        'duplicate-pack-id': {
            title: 'Deux packs partagent un ID',
            about: 'Le projet a été modifié hors d’Observer.',
        },
        'duplicate-pack-name': {
            title: 'Deux packs partagent un nom',
            about: 'Chaque collection a besoin de son propre nom.',
        },
        'duplicate-replace-target': {
            title: 'Deux packs remplacent une même collection',
            about: 'Un seul pack peut prendre la place d’une collection de Rockstar.',
        },
        'missing-replace-target': {
            title: 'Remplacement sans cible',
            about: 'Choisissez la collection qu’il remplace.',
        },
        'unexpected-replace-target': {
            title: 'Addon avec une cible',
            about: 'Un pack addon ne remplace rien.',
        },
        'unknown-pack': { title: 'Vêtement dans un pack inconnu', about: 'Déplacez-le dans l’un des packs.' },
        'item-without-pack': {
            title: 'Vêtement mis de côté',
            about: 'Il attend hors de tout pack\u00a0: déplacez-le dans un pack.',
        },
        'pack-slot-overflow': {
            title: 'Au-delà de la limite de l’emplacement',
            about: 'Le jeu ne charge que les premières places d’un emplacement\u00a0: les dernières ne peuvent pas être construites.',
        },
        'pack-props-overflow': {
            title: 'Trop de props',
            about: 'Le pack contient plus de props que ce que lit le jeu.',
        },
        'ymt-budget-exceeded': {
            title: 'Trop de fichiers YMT',
            about: 'Le build du jeu du serveur laisse moins de fichiers YMT que ce dont les packs ont besoin. Fusionnez des packs, ou remplacez des collections de Rockstar.',
        },
        'duplicate-model': {
            title: 'Même modèle deux fois',
            about: 'Ces vêtements portent exactement le même .ydd.',
        },
        'asset-unreadable': {
            title: 'Fichier illisible',
            about: 'Observer n’a pas pu le lire comme un fichier du jeu.',
        },
        'file-too-large': {
            title: 'Fichier de plus de 16 Mo',
            about: 'FiveM ne streame pas un fichier aussi gros\u00a0: le vêtement s’affiche sans lui.',
        },
        'model-no-drawables': { title: 'Modèle vide', about: 'Le .ydd ne contient aucun drawable.' },
        'model-no-lod': {
            title: 'Pas de niveaux de détail inférieurs',
            about: 'Le modèle s’affiche en pleine définition, quelle que soit la distance.',
        },
        'model-polys': {
            title: 'Trop de triangles',
            about: 'Un niveau de détail est plus lourd que ce dont un vêtement a besoin.',
        },
        'model-not-skinned': {
            title: 'Modèle non skinné',
            about: 'Aucune partie n’est liée à un os\u00a0: le vêtement ne suivra pas le ped.',
        },
        'model-lod-same-poly': {
            title: 'Niveaux de détail aussi lourds que le plus haut',
            about: 'Ils n’allègent rien à distance.',
        },
        'model-no-samplers': {
            title: 'Aucune texture liée',
            about: 'Aucun shader du modèle n’échantillonne de texture.',
        },
        'model-missing-sampler': {
            title: 'Emplacement de texture manquant',
            about: 'Un shader ne lie aucune texture diffuse, normale ou spéculaire.',
        },
        'model-invalid-shader': {
            title: 'Shader pas fait pour les peds',
            about: 'Seuls les shaders de ped s’affichent sur un ped.',
        },
        'embedded-invalid-name': {
            title: 'Texture embarquée sans nom',
            about: 'Le jeu ne peut pas la lier.',
        },
        'embedded-illegal-symbols': {
            title: 'Nom de texture embarquée',
            about: 'Lettres, chiffres et soulignés uniquement.',
        },
        'embedded-unused': {
            title: 'Texture embarquée inutilisée',
            about: 'Le modèle porte une texture qu’aucun shader ne lie.',
        },
        'texture-not-pow2': {
            title: 'Taille qui n’est pas une puissance de deux',
            about: 'Les textures doivent faire 256, 512, 1024 ou 2048 pixels de large et de haut.',
        },
        'texture-dimensions-too-big': {
            title: 'Texture trop grande',
            about: 'Au-dessus de la taille que prend le jeu.',
        },
        'texture-ultra-hd': {
            title: 'Très grande texture',
            about: 'Elle coûte de la mémoire pour des détails que personne ne voit.',
        },
        'texture-bigger-than-needed': {
            title: 'Plus grande que nécessaire',
            about: 'Une taille plus petite rend pareil en jeu.',
        },
        'texture-zero-mipmaps': {
            title: 'Pas de mipmaps',
            about: 'Vu de loin, le vêtement scintille et prend plus de mémoire.',
        },
        'texture-bc2': { title: 'Texture BC2', about: 'BC1, BC3 ou BC7 rendent pareil et pèsent moins.' },
        'texture-uncompressed': { title: 'Texture non compressée', about: 'Elle pèse plusieurs fois plus.' },
        'ytd-extra-textures': {
            title: 'Textures en trop dans un .ytd',
            about: 'Le jeu lit ici une texture par dictionnaire.',
        },
        'asset-memory-high': { title: 'Vêtement lourd', about: 'Il prend beaucoup de mémoire en jeu.' },
        'enhanced-model-missing': {
            title: 'Pas de modèle Enhanced',
            about: 'La ressource streame vers FiveM Enhanced, et ce vêtement n’a que son modèle Legacy. Joignez ses fichiers Gen9.',
        },
        'asset-memory-excessive': {
            title: 'Vêtement très lourd',
            about: 'Il prend bien trop de mémoire en jeu.',
        },
        'texture-dictionaries-over-budget': {
            title: 'Budget de textures dépassé',
            about: 'Toutes les ressources de vêtements ensemble streament plus de dictionnaires de textures que les réglages ne le permettent.',
        },
        'stream-over-budget': {
            title: 'Budget de streaming dépassé',
            about: 'Toutes les ressources de vêtements ensemble streament plus de mégaoctets que les réglages ne le permettent.',
        },
        'txd-store-pool': {
            title: 'Pool de textures non agrandi',
            about: 'Chaque .ytd prend une place dans le pool TxdStore du jeu, que le jeu, les véhicules et les cartes remplissent aussi. Quand les vêtements streament plus que ce que le cfg ajoute au pool, les joueurs peuvent planter sur « TxdStore Pool Full » en se connectant.',
        },
    },
    textures: (value) => count(value, { one: 'texture', other: 'textures' }),
    reserved: 'Place réservée',
    marks: { new: 'Nouveau', changed: 'Modifié' },
    findings: { error: 'A une erreur', warning: 'A un avertissement' },
    noPreview: 'Pas encore d’aperçu',
    grid: (slot) => `${slot}\u00a0: vêtements`,
    places: {
        label: (slot) => `${slot}\u00a0: places`,
        kinds: {
            garment: 'Vêtement',
            reserved: 'Réservée',
            free: 'Libre',
            locked: 'Bloquée par le jeu',
        },
        place: (position, what) => `Place ${position}, ${what}`,
        picked: 'sélectionnée',
    },
    rows: {
        heading: (name, code, held, cap) => `${name} (${code}) — ${number(held)}/${number(cap)}`,
        left: (left) => (left <= 0 ? 'Plein' : `${number(left)} restantes`),
        place: (position) => `[R${position}]`,
        textures: (value) => `${number(value)} tex`,
        reservedBadge: 'réservée',
        findingBadges: { error: 'Erreur', warning: 'À voir' },
        sort: 'Ordre de la liste',
        sorts: {
            place: 'Par place',
            name: 'Par nom',
            weight: 'Les plus lourds d’abord',
            polygons: 'Le plus de triangles d’abord',
            textures: 'Le plus de textures d’abord',
        },
    },
    menu: {
        copyToOther: (value) =>
            value === 1 ? 'Copier vers l’autre genre' : `Copier ${number(value)} vers l’autre genre`,
        duplicate: (value) => (value === 1 ? 'Dupliquer' : `Dupliquer ${number(value)}`),
        reserve: (value) =>
            value === 1
                ? 'Remplacer par une place réservée'
                : `Remplacer ${number(value)} par des places réservées`,
        delete: (value) =>
            value === 1 ? 'Supprimer, vers la corbeille' : `Supprimer ${number(value)}, vers la corbeille`,
    },
    garments: {
        packs: 'Pack',
        replaces: (target) => `Remplace ${target}`,
        gender: 'Genre',
        search: 'Nom, numéro ou fichier',
        only: 'Afficher',
        filters: {
            all: 'Tout',
            changed: 'Modifiés',
            findings: 'Constats',
            reserved: 'Réservées',
            noGen9: 'Sans Gen9',
        },
        view: 'Vue',
        views: { grid: 'Vêtements', places: 'Places' },
        showAll: (shown) => `Afficher les ${number(shown)}`,
        empty: 'Aucun vêtement dans ce pack pour ce genre pour l’instant. Importez-en, ou déposez des fichiers sur la page.',
        noMatch: (query) => `Rien ne correspond à «\u00a0${query}\u00a0».`,
        reserveOne: 'Réserver une place',
        reserveUpTo: (position) => `Réserver les places libres jusqu’à ${position}`,
        reserveCount: (places) => `Réserver ${places === 1 ? 'celle-ci' : `les ${number(places)}`}`,
        clear: 'Effacer',
    },
    targets: {
        legacy: 'Legacy',
        enhanced: 'Enhanced',
        both: 'Legacy et Enhanced',
    },
    states: {
        new: 'Pas encore construit',
        building: (percent) => `Construction · ${number(percent)} %`,
        ready: 'Prêt pour le prochain redémarrage',
        held: (errors) => `Retenu par ${count(errors, { one: 'erreur', other: 'erreurs' })}`,
        failed: 'Construction échouée',
        deployed: 'Déployé',
        inError: (since) => `En erreur depuis ${since}`,
        rollingBack: 'Retour en arrière au prochain redémarrage',
    },
    list: {
        title: 'Vêtements',
        lead: 'Les ressources de vêtements qu’Observer garde pour ce serveur. Un changement est construit en arrière-plan et mis en place avant le prochain démarrage de FXServer\u202f; le dossier dans le serveur n’est que ce qu’écrit la construction.',
        takeOver: 'Reprendre une ressource',
        create: 'Nouvelle ressource',
        loadFailed: 'Les ressources de vêtements n’ont pas pu être lues.',
        nextRestart: (names) =>
            `${count(names.length, { one: 'ressource change', other: 'ressources changent' })} au prochain redémarrage\u00a0: ${list(names)}.`,
        garments: (value) => garment(value),
        textures: (value) => count(value, { one: 'texture', other: 'textures' }),
        gen9: (covered, garments) => `Gen9 ${number(covered)}/${number(garments)}`,
        gen9About:
            'Les vêtements que FiveM pour GTAV Enhanced peut afficher\u00a0: avec leur propre modèle Gen9 ou porté à côté du modèle Legacy.',
        frozen: 'figé',
        open: 'Ouvrir',
        addon: 'Addon',
        replaces: (target) => `Remplace ${target}`,
        slotOf: (slot, gender) => `${slot}, ${gender}`,
        emptyPack: 'Pas encore de vêtement',
        packs: (value) => count(value, { one: 'pack', other: 'packs' }),
        errors: (value) => count(value, { one: 'erreur', other: 'erreurs' }),
        warnings: (value) => count(value, { one: 'avertissement', other: 'avertissements' }),
        notes: (value) => count(value, { one: 'remarque', other: 'remarques' }),
        noFindings: 'Aucun constat',
        emptyTitle: 'Pas encore de ressource de vêtements',
        emptyLead:
            'Commencez-en une nouvelle, ou reprenez une ressource que le serveur fait déjà tourner\u00a0: Observer lit ses modèles, textures et fichiers YMT, et garde chaque vêtement à son numéro.',
        emptyReadOnly: 'Personne n’a encore commencé de ressource de vêtements ici.',
        startTitle: 'Commencer une nouvelle ressource',
        startLead:
            'Donnez-lui un nom et un dossier dans le serveur, puis importez des vêtements. Son premier pack, un addon, est créé pour vous.',
        takeOverTitle: 'Reprendre une ressource',
        takeOverLead:
            'Trouvées dans le dossier serveur. Observer copie ce qu’il lit et n’y change rien jusqu’au prochain déploiement.',
        noCandidates: 'Aucune autre ressource du serveur ne streame de vêtements pour les peds freemode.',
        candidate: (models, textures, ymts) =>
            `${models} modèles · ${textures} textures · ${ymts} fichiers YMT`,
        take: 'Reprendre',
        singlePack: 'Faire de ses collections addon un seul pack',
        singlePackAbout:
            'Chaque vêtement des collections après la première prend un autre numéro\u00a0: les magasins, les tenues enregistrées et les scripts qui en nomment un doivent être refaits.',
        newTitle: 'Nouvelle ressource de vêtements',
        resourceName: 'Nom de la ressource',
        resourceHint: 'Lettres minuscules, chiffres et _, comme le dossier sera nommé.',
        category: 'Dossier sous resources/',
        categoryHint: 'Comme [clothes]\u202f; vide la place directement sous resources/.',
        target: 'Streame vers',
    },
    off: {
        title: 'Les vêtements sont désactivés',
        about: 'Rien ne tourne et rien n’est lu tant qu’ils sont désactivés\u00a0: aucune construction, aucune route, aucun dossier.',
        turnOn: 'Activer',
        ownerOnly: 'Le propriétaire les active, ici ou dans Paramètres, sous Fonctionnalités.',
        locked: 'observer.toml désactive les vêtements sur cet hôte\u00a0: seule une modification de ce fichier les active.',
        changes: 'Ce que l’activation change',
        points: [
            {
                title: 'Les ressources vivent dans le dossier de données d’Observer',
                text: 'Les vêtements, leurs fichiers sources et chaque version restent dans le dossier de données, avec le reste de ce que garde Observer.',
            },
            {
                title: 'Un dossier par ressource dans le serveur',
                text: 'Observer n’écrit que les ressources qu’il gère, avant le démarrage de FXServer, et garde la version que chacune remplace.',
            },
            {
                title: 'Des fichiers envoyés depuis le navigateur',
                text: 'Observer lit ce que vous importez avec des limites de taille et vérifie une archive avant de l’ouvrir.',
            },
            {
                title: 'Trois permissions',
                text: 'Voir les vêtements permet de regarder\u202f; Gérer les vêtements permet d’importer et de modifier\u202f; Déployer les vêtements permet de revenir à une version antérieure.',
            },
        ],
    },
    count: (value) => number(value),
    severityPlurals: { error: 'Erreurs', warning: 'Avertissements', message: 'Remarques' },
    causes: (cause: VersionCause) => {
        switch (cause.kind) {
            case 'created':
                return 'la création';
            case 'takenOver':
                return `la reprise de ${cause.resource}`;
            case 'imported':
                return `l’import de ${garment(cause.garments)}`;
            case 'edited': {
                const what = EDIT_NAMES[cause.edit] ?? cause.edit;
                return cause.count > 1 ? `${what} (${number(cause.count)} changements)` : what;
            }
            case 'restored':
                return `le retour à la version ${number(cause.from)}`;
            case 'takenFromTrash':
                return `${garment(cause.items)} remis`;
        }
    },
    project: {
        loadFailed: 'Cette ressource de vêtements n’a pas pu être lue.',
        said: {
            done: (what) => `Fait\u00a0: ${what}`,
            undone: (what) => `Annulé\u00a0: ${what}`,
            redone: (what) => `Rétabli\u00a0: ${what}`,
        },
        undo: (what) => (what === null ? 'Rien à annuler' : `Annuler ${what} · Ctrl Z`),
        redo: (what) => (what === null ? 'Rien à rétablir' : `Rétablir ${what} · Ctrl Y`),
        parts: 'Parties de la ressource',
        editor: 'Éditeur',
        editorAbout: 'Ouvrir l’éditeur, disposé comme Vestium',
        export: 'Télécharger',
        exportAbout: 'La ressource telle que sa dernière construction l’a écrite, en zip',
        import: 'Importer des vêtements',
        tabs: {
            garments: 'Vêtements',
            findings: 'Constats',
            duplicates: 'Doublons',
            changes: 'Fichiers modifiés',
            history: 'Historique',
            formats: 'Formats de sortie',
            settings: 'Réglages',
        },
    },
    gauges: {
        fullest: 'Emplacement le plus plein',
        of: (cap) => `sur ${cap}`,
        left: (slot, gender, left) =>
            left < 0
                ? `${slot}, ${gender}\u00a0: ${number(-left)} au-delà de la limite`
                : `${slot}, ${gender}\u00a0: ${count(left, { one: 'place restante', other: 'places restantes' })}`,
        ymt: 'Fichiers YMT',
        perGender: 'par genre',
        unknownBuild: 'Le build du jeu du serveur n’est pas un de ceux que connaît Vestium.',
        ymtNote: (build) => (build === null ? 'Par genre' : `Par genre, build du jeu ${build}`),
        dictionaries: 'Dictionnaires de textures',
        shared: 'Partagés avec les véhicules et les cartes',
        pool: (base, increase) => `Pool TxdStore : ${base}, plus ${increase} ajoutés par le cfg`,
        poolUnmeasured: (increase) => `Le cfg ajoute ${increase} au pool TxdStore`,
        largest: 'Plus gros dictionnaire',
        gen9: 'Fichiers Gen9',
        gen9Missing: (missing) => `${garment(missing)} sans\u00a0: FiveM Enhanced ne peut pas les afficher`,
        gen9All: 'Chaque vêtement peut streamer vers FiveM Enhanced',
        tooLarge: 'Trop gros pour streamer',
        underLimit: 'Sous la limite de streaming',
    },
    facts: {
        drawables: (value) => count(value, { one: 'drawable', other: 'drawables' }),
        triangles: (value) => count(value, { one: 'triangle', other: 'triangles' }),
        enhanced: 'Enhanced',
        texture: (index) => `Texture ${'abcdefghijklmnopqrstuvwxyz'[index] ?? '?'}`,
        unread: 'Pas encore lu',
        texturePlain: (width, height, kind, size) =>
            `${number(width)} × ${number(height)} · ${kind} · ${size}`,
    },
    findingsView: {
        clean: (models) => `Nettoyer ${count(models, { one: 'modèle', other: 'modèles' })}`,
        cleanAbout:
            'Refait chaque modèle sans les textures embarquées qu’aucun shader ne lie. Cela crée une version, qu’Annuler retire.',
        cleaned: (models, textures, before, after, failed) =>
            `${count(models, { one: 'modèle nettoyé', other: 'modèles nettoyés' })}, ${count(textures, { one: 'texture embarquée retirée', other: 'textures embarquées retirées' })}\u00a0: ${before} avant, ${after} maintenant.${failed > 0 ? ` ${count(failed, { one: 'modèle n’a', other: 'modèles n’ont' })} pas pu être refait${failed > 1 ? 's' : ''}.` : ''}`,
        pass: 'La laisser passer',
        passLabel: (rule) => `Laisser passer «\u00a0${rule}\u00a0»`,
        waive: (garments) => (garments === 1 ? 'Pour ce vêtement' : `Pour ces ${number(garments)} vêtements`),
        turnOff: 'Désactiver cette vérification pour la ressource',
        errorsHold: (errors) =>
            `${count(errors, { one: 'erreur bloque', other: 'erreurs bloquent' })} la construction\u00a0: tant qu’elles ne sont pas corrigées, le prochain redémarrage garde la version construite avant.`,
        show: 'Afficher',
        all: 'Tout',
        fixAll: (edits) => `Corriger les ${number(edits)} qui peuvent l’être`,
        none: 'Rien trouvé\u00a0: les vérifications passent.',
        garment: (slot, position) => `${slot} ${position}`,
        more: (value) => `et ${number(value)} de plus`,
        txdStore: (dictionaries, increase) =>
            increase === 0
                ? `Toutes les ressources de vêtements streament ${count(dictionaries, { one: 'dictionnaire de textures', other: 'dictionnaires de textures' })}, et le cfg n’agrandit pas le pool.`
                : `Toutes les ressources de vêtements streament ${count(dictionaries, { one: 'dictionnaire de textures', other: 'dictionnaires de textures' })}, et le cfg agrandit le pool de ${number(increase)}.`,
        txdStoreLine: 'Ajoutez cette ligne au cfg, puis redémarrez le serveur :',
        txdStoreCopy: 'Copier la ligne',
        txdStoreMax: (left) =>
            `FiveM n’accepte pas de hausse plus grande : ${count(left, { one: 'dictionnaire prend', other: 'dictionnaires prennent' })} encore la place du jeu. Retirez des vêtements, ou regroupez leurs textures dans moins de fichiers.`,
        fix: (code, edits) => {
            const what = code === 'duplicate-model' ? 'Garder les deux' : 'Trier par nom de fichier';
            return edits > 1 ? `${what} (${number(edits)})` : what;
        },
        undoHint:
            'Chaque correction est un changement\u00a0: Ctrl Z l’annule, et il est construit comme les autres.',
    },
});
