import { section } from '../translation';
import { count, number } from './words';

const seconds = (value: number) => count(value, { one: 'seconde', other: 'secondes' });
const entity = (value: number) => count(value, { one: 'entité', other: 'entités' });

export const map = section('map', {
    title: 'Carte en direct',
    gloss: 'Où sont les joueurs connectés, tels que le serveur les voit.',
    players: (value) => count(value, { one: 'joueur', other: 'joueurs' }),
    placed: (placed, waiting) =>
        waiting === 0
            ? `${number(placed)} placés`
            : `${number(placed)} placés · ${number(waiting)} en attente de leur première position`,
    legend: 'Couleurs selon le temps de jeu',
    tiers: {
        new: 'Nouveau',
        regular: 'Habitué',
        veteran: 'Vétéran',
        unconfirmed: 'Pas encore confirmé',
    },
    tierRange: {
        new: (hours) => `moins de ${number(hours)} h`,
        regular: (from, to) => `${number(from)}–${number(to)} h`,
        veteran: (hours) => `${number(hours)} h et plus`,
    },
    find: 'Trouver un joueur sur la carte',
    findHint: 'Nom ou ID',
    noMatch: 'Aucun joueur de la carte ne correspond.',
    names: 'Noms',
    trails: 'Traces, 5 min',
    style: 'Style de carte',
    styles: { atlas: 'Atlas', satellite: 'Satellite', roads: 'Routes' },
    list: 'Sur la carte',
    nobody: 'Personne n’est sur la carte.',
    listHint:
        'Un clic centre la carte sur un joueur\u202f; Suivre l’y garde. Les traces sont les endroits que cette page a vus depuis son ouverture\u00a0: Observer ne stocke aucune position.',
    area: 'Carte en direct',
    keys: 'Carte sélectionnée, les flèches la déplacent, d’un plus grand pas avec Maj\u202f; + et − zooment et dézooment\u202f; 0 ou Début montre toute la carte.',
    cutting: 'Découpage de l’image en tuiles…',
    follow: 'Suivre',
    following: 'Suivi',
    zoom: 'Zoom',
    zoomIn: 'Zoomer',
    zoomOut: 'Dézoomer',
    fit: 'Montrer tous les joueurs',
    selected: 'Joueur sélectionné',
    close: 'Fermer',
    playTime: 'Temps de jeu',
    session: 'Cette session',
    ping: 'Ping',
    position: 'Position',
    profile: 'Profil',
    dot: (name, tier, playTime) => (playTime === null ? `${name}, ${tier}` : `${name}, ${tier}, ${playTime}`),
    unnamed: (netId) => `Joueur #${netId}`,
    every: (value) =>
        `Positions toutes les ${seconds(value)}, envoyées seulement tant que quelqu’un a cette page ouverte.`,
    updated: (ago) => `Mis à jour il y a ${ago}`,
    waitingFirst: 'En attente des premières positions…',
    tilesUnsent:
        'Les serveurs de Rockstar n’ont pas envoyé la carte\u00a0: la grille montre les coordonnées du jeu.',
    retry: 'Réessayer',
    credit: 'Carte © Rockstar Games, chargée depuis ses serveurs',
    noImage: 'Pas encore d’image de carte\u00a0: la grille montre les coordonnées du jeu.',
    notCalibrated:
        'L’image de la carte n’est pas encore placée dans le jeu\u00a0: la grille montre les coordonnées du jeu.',
    addImage: 'En ajouter une dans Paramètres',
    placeImage: 'La placer dans Paramètres',
    noOneSync:
        'Les positions demandent OneSync, que ce serveur n’utilise pas. Activez-le dans les réglages de lancement.',
    stopped: 'Le serveur ne tourne pas\u00a0: personne n’est sur la carte.',
    scale: (metres) => `${metres} m`,
    unknownPing: 'inconnu',
    entities: {
        layer: 'Entités',
        shown: 'Entités affichées',
        list: 'Liste',
        every: (value) => `Entités toutes les ${seconds(value)}`,
        waiting: 'En attente de la liste des entités du serveur…',
        cells: 'Trop d’entités ici pour les dessiner une à une\u00a0: la carte les compte par carré. Zoomez pour les voir.',
        noOneSync: 'Les entités demandent OneSync, que ce serveur n’utilise pas.',
        otherGame: 'Seuls les serveurs GTA V listent leurs entités.',
        failed: 'Les entités n’ont pas pu être lues.',
        selected: 'Entité sélectionnée',
        script: 'Script',
        bucket: (value) => `Bucket ${number(value)}`,
        inList: 'Dans la liste',
        copyPosition: 'Copier la position',
        gone: 'Cette entité n’est plus sur le serveur.',
        delete: 'Supprimer',
    },
});

export const entities = section('entities', {
    title: 'Entités',
    gloss: 'Les véhicules, peds et objets que tient le serveur.',
    list: 'Entités',
    count: (value) => entity(value),
    playerPeds: (value) =>
        `et ${count(value, { one: 'ped de joueur', other: 'peds de joueurs' })}, jamais listés`,
    filter: 'Type',
    filters: { all: 'Tout', vehicle: 'Véhicules', ped: 'Peds', object: 'Objets' },
    search: 'Chercher',
    searchHint: 'Net id, modèle, ressource ou joueur',
    searchHintNoOwner: 'Net id, modèle ou ressource',
    submit: 'Chercher',
    class: 'Classe',
    createdBy: 'Créée par',
    owner: 'Propriétaire',
    bucket: 'Bucket',
    any: 'Tous',
    anyResource: 'Toutes',
    noResource: 'Aucune ressource',
    anyone: 'Tous',
    noOwner: 'Sans propriétaire',
    someOwner: 'Un joueur',
    player: (netId, name) => (name === null ? `#${netId}` : `#${netId} ${name}`),
    mostCommon: 'Les plus courants',
    modelCount: (model, value) => `${model} ×${number(value)}`,
    showModel: (model) => `Afficher les entités du modèle ${model}`,
    clear: 'Effacer les filtres',
    caption: 'Les entités retenues par les filtres',
    columns: {
        kind: 'Type',
        model: 'Modèle',
        resource: 'Créée par',
        owner: 'Propriétaire',
        position: 'Position',
    },
    actions: 'Actions',
    classes: {
        car: 'Voiture',
        bike: 'Deux-roues',
        boat: 'Bateau',
        helicopter: 'Hélicoptère',
        plane: 'Avion',
        submarine: 'Sous-marin',
        trailer: 'Remorque',
        train: 'Train',
        other: 'Véhicule',
    },
    kindNames: { vehicle: 'Véhicule', ped: 'Ped', object: 'Objet' },
    netId: (value) => `#${value}`,
    lookingUp: 'Recherche',
    playerInside: 'Joueur à bord',
    bucketOf: (value) => `bucket ${number(value)}`,
    named: (kind, model, netId) => `${kind} ${model}, #${netId}`,
    select: (named) => `Sélectionner ${named}`,
    selectPage: 'Sélectionner les entités de cette page',
    never: {
        occupied: 'Un joueur est à bord\u00a0: elle n’est jamais supprimée',
        train: 'Un train n’est jamais supprimé',
    },
    showOnMap: (named) => `Montrer ${named} sur la carte`,
    deleteOne: (named) => `Supprimer ${named}`,
    selected: (value) => `${number(value)} sélectionnée${value > 1 ? 's' : ''}`,
    atMost: (value) => `${number(value)} au plus`,
    clearSelection: 'Effacer',
    deleteSelected: (value) => `Supprimer ${number(value)}`,
    listed: (ago, value) =>
        `Listées il y a ${ago}, toutes les ${seconds(value)} tant que cette page est ouverte`,
    waiting: 'En attente de la liste des entités du serveur…',
    cost: 'Ce qu’a coûté le dernier relevé',
    costOf: (work, frames) =>
        `Le dernier relevé a pris ${work} du thread principal du serveur, sur ${count(frames, { one: 'frame', other: 'frames' })}.`,
    range: (from, to, of) => `${number(from)}–${number(to)} sur ${number(of)}`,
    previous: 'Précédent',
    next: 'Suivant',
    loading: 'Chargement des entités…',
    failed: 'Les entités n’ont pas pu être lues.',
    noMatch: 'Aucune entité ne correspond à ces filtres.',
    none: 'Le serveur ne tient aucune entité en ce moment.',
    stale: (age) =>
        `Cette liste date de ${age}\u00a0: le serveur a cessé de répondre. Rien ne peut en être supprimé tant qu’une nouvelle n’arrive pas.`,
    spaced: (value) =>
        `Lister ses entités coûte plus que prévu à ce serveur\u00a0: il les liste désormais toutes les ${seconds(value)}.`,
    truncated: (value) =>
        `Le dernier relevé s’est arrêté après ${entity(value)} pour ménager le serveur. La liste est partielle\u202f; les totaux sont complets.`,
    unavailable: {
        onesync: {
            title: 'Les entités demandent OneSync',
            body: 'Sans OneSync, le serveur ne connaît pas ses entités\u00a0: il n’y a rien à lister. C’est un des',
            link: 'réglages de lancement',
        },
        game: {
            title: 'Seuls les serveurs GTA V sont lus',
            body: 'Ce serveur fait tourner un autre jeu, dont Observer ne liste pas les entités.',
        },
    },
    stopped: {
        title: 'Le serveur ne tourne pas',
        body: 'Ses entités sont listées tant que FXServer tourne et que cette page est ouverte.',
    },
    deleted: (deleted, asked) =>
        deleted === asked
            ? `${count(asked, { one: 'entité supprimée', other: 'entités supprimées' })}.`
            : `${number(deleted)} supprimée${deleted > 1 ? 's' : ''} sur ${entity(asked)}.`,
    dialog: {
        title: (value) => `Supprimer ${entity(value)}\u202f?`,
        titleOne: (kind) => `Supprimer ce ${kind.toLowerCase()}\u202f?`,
        body: 'C’est définitif. Les joueurs à proximité les voient disparaître, et un script qui en utilise encore une peut échouer.',
        bodyOne:
            'C’est définitif. Les joueurs à proximité la voient disparaître, et un script qui l’utilise encore peut échouer.',
        times: (value) => `×${number(value)}`,
        more: (value) => `et ${count(value, { one: 'autre', other: 'autres' })}, en plus petits groupes`,
        scripted: (value) =>
            `${number(value)} ${value > 1 ? 'ont été créées' : 'a été créée'} par un script.`,
        scriptedWhy: 'Un garage, un job ou une ressource de persistance peut encore les attendre.',
        owned: (value) =>
            `${number(value)} ${value > 1 ? 'sont simulées' : 'est simulée'} par le jeu d’un joueur connecté.`,
        createdBy: (resource) => `Elle a été créée par ${resource}`,
        createdByWhy: ', qui peut encore l’attendre.',
        ownedOne: 'Le jeu d’un joueur connecté la simule.',
        word: 'SUPPRIMER',
        type: (word, value) => `Tapez ${word} pour supprimer ${entity(value)}`,
        confirm: (value) => `Supprimer ${number(value)}`,
        confirmOne: 'Supprimer',
    },
    kinds: { vehicle: 'véhicule', ped: 'ped', object: 'objet' },
    group: (value, model, kind, resource) =>
        `${number(value)} × ${model} ${kind}${resource === null ? '' : ` (${resource})`}`,
    notDeleted: {
        unconfirmed: (value) => `${number(value)} ${value > 1 ? 'sont toujours là' : 'est toujours là'}`,
        unanswered: (value) => `le serveur n’a pas répondu pour ${number(value)}`,
        gone: (value) => `${number(value)} ${value > 1 ? 'avaient déjà disparu' : 'avait déjà disparu'}`,
        changed: (value) =>
            `${number(value)} ${value > 1 ? 'n’étaient plus les entités listées' : 'n’était plus l’entité listée'}`,
        player: (value) =>
            `${number(value)} ${value > 1 ? 'sont des peds de joueurs' : 'est le ped d’un joueur'}`,
        occupied: (value) => `${number(value)} avai${value > 1 ? 'ent' : 't'} un joueur à bord`,
        train: (value) => `${number(value)} ${value > 1 ? 'sont des trains' : 'est un train'}`,
        late: (value) => `le serveur a lu la demande trop tard pour ${number(value)}`,
        error: (value) => `${number(value)} en échec`,
    },
});

export const allowlist = section('allowlist', {
    title: 'Liste blanche',
    gloss: 'Qui peut entrer.',
    on: 'Activée · joueurs approuvés uniquement',
    off: 'Désactivée · tout le monde entre',
    offNotice:
        'La liste blanche est désactivée\u00a0: tous les joueurs entrent, bans mis à part. Approuvez d’abord des joueurs ici, puis activez-la dans ses réglages.',
    openSettings: 'Ouvrir les réglages',
    approveLicence: 'Approuver une licence',
    search: 'Chercher',
    searchHint: 'Un ID de demande, un nom, une note ou une licence\u00a0: les deux listes suivent.',
    submit: 'Chercher',
    clear: 'Effacer',
    today: 'aujourd’hui',
    ago: (span) => `il y a ${span}`,
    requests: {
        title: 'Demandes',
        waiting: (value) => `${number(value)} en attente`,
        caption: 'Demandes en attente de réponse, dernier essai d’abord',
        player: 'Joueur',
        code: 'ID de demande',
        firstAsked: 'Première demande',
        lastTry: 'Dernier essai',
        answer: 'Réponse',
        tries: (value) => count(value, { one: 'essai', other: 'essais' }),
        noName: 'Sans nom',
        copyCode: 'Copier l’ID de demande',
        approve: 'Approuver',
        deny: 'Refuser',
        approveOf: (who) => `Approuver ${who}`,
        denyOf: (who) => `Refuser ${who}`,
        denyAll: 'Tout refuser',
        emptyOff:
            'Aucune demande. Avec la liste blanche activée, un joueur non approuvé est refusé, et sa demande apparaît ici.',
        emptyOn: 'Aucune demande en attente. Un joueur non approuvé est refusé, et sa demande apparaît ici.',
        noMatch: 'Aucune demande ne correspond à cette recherche.',
        loading: 'Chargement des demandes',
        failed: 'Les demandes n’ont pas pu être lues.',
        kept: 'Une demande attend jusqu’à ce que quelqu’un y réponde. Un joueur refusé peut redemander, et reçoit un nouvel ID.',
        shown: (value) => `${number(value)} affichées`,
        allShown: (value) => `Les ${number(value)} sont affichées`,
        loadMore: 'Charger plus',
    },
    approved: {
        title: 'Approuvés',
        players: (value) => count(value, { one: 'joueur', other: 'joueurs' }),
        caption: 'Joueurs approuvés, les plus récents d’abord',
        player: 'Joueur',
        by: 'Approuvé par',
        when: 'Quand',
        fromRequest: (code) => `demande ${code}`,
        ahead: 'avant une première visite',
        noName: 'Pas encore de nom',
        remove: 'Retirer',
        removeOf: (who) => `Retirer ${who}`,
        empty: 'Personne n’est approuvé. Approuvez une demande, ou une licence avec le bouton ci-dessus.',
        noMatch: 'Aucun joueur approuvé ne correspond à cette recherche.',
        loading: 'Chargement des joueurs approuvés',
        failed: 'Les joueurs approuvés n’ont pas pu être lus.',
        kept: 'Un joueur approuvé entre jusqu’à ce qu’il soit retiré. Les bans passent avant.',
        shownOf: (value, total) => `${number(value)} sur ${number(total)} affichés`,
        allShown: (value) => `Les ${number(value)} sont affichés`,
        loadMore: 'Charger plus',
    },
    approvedNotice: (who) => `${who} est approuvé\u00a0: il entre dès sa prochaine connexion.`,
    deniedNotice: (who) => `La demande de ${who} est refusée. Il peut redemander, sous un nouvel ID.`,
    deniedAllNotice: (value) => `${count(value, { one: 'demande refusée', other: 'demandes refusées' })}.`,
    licenceNotice: 'Licence approuvée\u00a0: son joueur entre dès sa prochaine connexion.',
    removedNotice: (who) => `${who} est retiré\u00a0: le serveur le refuse dès sa prochaine connexion.`,
    dialog: {
        title: 'Approuver une licence',
        lead: 'Le joueur entre dès sa prochaine connexion, sans demander d’abord.',
        licence: 'Licence',
        licenceHint:
            'license: et 40 chiffres hexadécimaux, comme le montre le profil d’un joueur. Les 40 chiffres seuls marchent aussi.',
        licenceWrong: 'Donnez license: et ses 40 chiffres hexadécimaux, ou les 40 chiffres seuls.',
        note: 'Nom ou note',
        noteHint: 'Qui c’est, pour le staff. Son nom FiveM s’affiche à côté une fois qu’il s’est connecté.',
        noteTooLong: (max) => `${number(max)} caractères au plus.`,
        submit: 'Approuver',
    },
    denyAllDialog: {
        title: (value) => `Refuser ${count(value, { one: 'demande', other: 'demandes' })}\u202f?`,
        lead: 'Chacun de ces joueurs peut redemander, et reçoit un nouvel ID. Une demande faite depuis la lecture de cette liste reste.',
        submit: 'Tout refuser',
    },
    removeDialog: {
        title: (who) => `Retirer ${who} de la liste blanche\u202f?`,
        lead: 'Le serveur le refuse dès sa prochaine connexion. S’il est connecté, il reste jusqu’à ce qu’il parte.',
        submit: 'Retirer',
    },
});

export const maintenance = section('maintenance', {
    button: 'Maintenance',
    on: 'Le mode maintenance est activé',
    since: (when, by) => `depuis ${when}, par ${by}.`,
    refused: (passes) =>
        passes === 0
            ? 'Les joueurs sont refusés, et personne n’est sur la liste de ceux qui entrent quand même.'
            : `Les joueurs sont refusés\u202f; ${count(passes, { one: 'personne entre', other: 'personnes entrent' })} quand même.`,
    end: 'Terminer la maintenance',
    endFailed: 'La maintenance n’a pas pu être terminée.',
    dialog: {
        title: 'Activer la maintenance\u202f?',
        lead: (passes) =>
            passes === 0
                ? 'Le serveur refuse chaque joueur qui se connecte\u00a0: personne n’est sur la liste de maintenance. Cela tient à travers les redémarrages de FXServer et d’Observer, jusqu’à ce que quelqu’un y mette fin.'
                : `Le serveur refuse chaque joueur qui se connecte, sauf les ${count(passes, { one: 'personne', other: 'personnes' })} de la liste de maintenance. Cela tient à travers les redémarrages de FXServer et d’Observer, jusqu’à ce que quelqu’un y mette fin.`,
        preview: 'Ce que lit un joueur refusé',
        previewFailed: 'Le message de maintenance n’a pas pu être lu.',
        listed: (name) =>
            `Dans la liste des serveurs de FiveM, le serveur prend le nom «\u00a0\u00a0\u00a0\u00a0\u00a0${name}\u00a0\u00a0\u00a0\u00a0\u00a0».`,
        connected: 'Les joueurs connectés restent jusqu’à ce qu’ils partent.',
        change: 'Changer le message ou la liste',
        submit: 'Activer la maintenance',
    },
});

export const bans = section('bans', {
    title: 'Bans',
    gloss: 'Qui le serveur refuse, et pourquoi.',
    banIdentifiers: 'Bannir des identifiants',
    list: 'Bans',
    filter: 'Afficher',
    filters: {
        active: 'Actifs',
        ended: 'Terminés',
        lifted: 'Levés',
        all: 'Tous',
    },
    states: {
        active: 'Actif',
        ended: 'Terminé',
        lifted: 'Levé',
    },
    search: 'Chercher',
    searchHint: 'Un morceau d’un nom, même ancien, ou d’une raison, une licence, ou un ID de ban.',
    searchHintIdentifiers:
        'Un morceau d’un nom, même ancien, ou d’une raison, une licence ou un autre identifiant, ou un ID de ban.',
    submit: 'Chercher',
    clear: 'Effacer',
    caption: (filter) => `Bans\u00a0: ${filter.toLowerCase()}, les plus récents d’abord`,
    player: 'Joueur',
    reason: 'Raison',
    ends: 'Fin',
    lifted: 'Levé',
    by: 'Par',
    code: 'ID de ban',
    noProfile: 'Sans profil',
    fromHub: 'Venu du hub, qui seul le lève ou le modifie',
    fromTxadmin: (by) => `${by} (txAdmin)`,
    scopeEvery: 'Sur tous les serveurs',
    scopeOnly: (server) => `Sur ${server} seulement`,
    held: (identifiers, tokens) =>
        `${count(identifiers, { one: 'identifiant', other: 'identifiants' })} et la licence, ${count(tokens, { one: 'jeton', other: 'jetons' })}`,
    heldTyped: (identifiers, tokens) =>
        `${count(identifiers, { one: 'identifiant', other: 'identifiants' })}, ${count(tokens, { one: 'jeton', other: 'jetons' })}`,
    permanent: 'Permanent',
    endsIn: (left) => `dans ${left}`,
    endedAt: 'Terminé',
    liftedBy: (by) => `par ${by}`,
    refused: (times) =>
        times === 0
            ? 'N’a jamais refusé personne'
            : `A refusé ${count(times, { one: 'fois', other: 'fois' })}`,
    empty: {
        active: 'Personne n’est banni. Bannissez un joueur depuis le menu à côté de son nom, ou des identifiants avec le bouton ci-dessus.',
        ended: 'Aucun ban n’est encore arrivé à son terme.',
        lifted: 'Aucun ban n’a été levé.',
        all: 'Aucun ban pour l’instant. Bannissez un joueur depuis le menu à côté de son nom, ou des identifiants avec le bouton ci-dessus.',
    },
    noMatch: 'Aucun ban ne correspond à cette recherche.',
    loading: 'Chargement des bans',
    failed: 'Les bans n’ont pas pu être lus.',
    shown: (value) => `${number(value)} affichés`,
    allShown: (value) => count(value, { one: 'ban', other: 'bans' }),
    loadMore: 'Afficher plus',
    kept: 'Les bans terminés et levés restent dans la liste, avec qui les a levés et pourquoi.',
    actions: (code) => `Actions pour le ban ${code}`,
    openProfile: 'Ouvrir le profil',
    copyCode: 'Copier l’ID de ban',
    actionsHead: 'Actions',
    edit: 'Modifier le ban…',
    lift: 'Lever le ban…',
    edits: {
        summary: (times, by) =>
            times === 1
                ? `Modifié par ${by}`
                : `Modifié ${count(times, { one: 'fois', other: 'fois' })}, dernièrement par ${by}`,
        by: (by, when) => `${by} · ${when}`,
        reason: (before) => `Raison avant\u00a0: ${before}`,
        ends: (before, after) => `Fin\u00a0: ${before} → ${after}`,
        forGood: 'jamais',
    },
    dialog: {
        titlePlayer: (name) => `Bannir ${name}`,
        titleIdentifiers: 'Bannir des identifiants',
        licence: (licence, online) => (online ? `${licence} · connecté` : licence),
        template: 'Modèle',
        noTemplate: 'Aucun',
        templateOption: (reason, length) => `${reason} · ${length}`,
        templateHint: 'Remplit la durée et la raison, que vous pouvez encore changer.',
        length: 'Durée',
        lengths: {
            hour: '1 heure',
            day: '1 jour',
            threeDays: '3 jours',
            week: '1 semaine',
            month: '1 mois',
            permanent: 'Permanent',
            other: 'Autre',
        },
        amount: 'Durée',
        units: { minutes: 'Minutes', hours: 'Heures', days: 'Jours' },
        unit: 'Unité',
        ends: (when, zone) => `Se termine ${when}, ${zone}.`,
        never: 'Ne se termine jamais\u00a0: levez-le à la main pour le laisser revenir.',
        outOfRange: 'Un ban dure d’une minute à dix ans, ou pour toujours.',
        reason: 'Raison',
        reasonHint: 'Le joueur la lit quand le serveur le refuse.',
        reasonMissing: 'Dites pourquoi\u00a0: le joueur le lit.',
        counter: (used, max) => `${number(used)} / ${number(max)}`,
        holds: 'Ce que couvre le ban',
        holdsProfile:
            'La licence, et tous les autres identifiants et jetons matériels liés au profil de ce joueur. Un second compte qui partage les jetons est refusé aussi.',
        identifiers: 'Identifiants',
        identifiersHint:
            'Un par ligne\u00a0: license:…, license2:…, discord:…, steam:…, fivem:…, xbl:…, live:…, ou un jeton matériel. Les adresses ne sont jamais bannies.',
        identifiersMissing: 'Donnez au moins un identifiant.',
        online: (name) =>
            `${name} est connecté\u00a0: le serveur le déconnecte tout de suite, avec le message de refus.`,
        scope: 'Où il vaut',
        scopes: { everyServer: 'Tous les serveurs', thisServer: 'Ce serveur' },
        scopeEvery:
            'Refusé sur tous les serveurs qu’Observer fait tourner, y compris ceux ajoutés plus tard.',
        scopeThis: (server) =>
            `Refusé sur ${server} seulement\u00a0: les autres serveurs le laissent entrer.`,
        submit: (length) => `Bannir pour ${length}`,
        submitPermanent: 'Bannir définitivement',
        submitNoLength: 'Bannir',
    },
    banned: (code) => `Banni. L’ID du ban est ${code}.`,
    editedNotice: (code) => `Ban ${code} modifié.`,
    liftedNotice: (code) => `Ban ${code} levé.`,
    editDialog: {
        title: (name) => `Modifier le ban de ${name}`,
        titleCode: (code) => `Modifier le ban ${code}`,
        ends: 'Fin',
        keep: 'Inchangée',
        stillEnds: (when, zone) => `Se termine toujours ${when}, ${zone}.`,
        stillNever: 'Ne se termine toujours jamais.',
        endsNow: (when, zone, before) =>
            before === null
                ? `Compté à partir de maintenant\u00a0: se termine ${when}, ${zone}. Il ne se terminait jamais avant.`
                : `Compté à partir de maintenant\u00a0: se termine ${when}, ${zone}, au lieu de ${before}.`,
        neverNow: (before) =>
            `Ne se termine jamais, au lieu de ${before}\u00a0: levez-le à la main pour le laisser revenir.`,
        unchanged: 'Rien à enregistrer\u00a0: changez la raison ou la fin.',
        everyServer: 'Ce ban vaut sur tous les serveurs\u00a0: le changement s’applique à tous.',
        submit: 'Enregistrer les changements',
    },
    liftDialog: {
        title: (name) => `Lever le ban de ${name}\u202f?`,
        titleCode: (code) => `Lever le ban ${code}\u202f?`,
        lead: 'Il peut se reconnecter tout de suite. Le ban reste dans la liste comme levé, avec votre nom.',
        why: 'Pourquoi',
        whyHint: 'Gardé avec le ban et dans le journal d’audit.',
        everyServer: 'Ce ban vaut sur tous les serveurs\u00a0: le lever le laisse entrer sur tous.',
        submit: 'Lever le ban',
    },
    profile: {
        banned: 'Banni',
        title: 'Bans',
        meta: (all, active) =>
            `${number(all)}, ${active === 0 ? 'aucun actif' : `${number(active)} actif${active > 1 ? 's' : ''}`}`,
        until: (when, left) => `Refusé à chaque connexion jusqu’au ${when}, dans ${left}.`,
        forGood: 'Refusé à chaque connexion, définitivement.',
        madeBy: (by, when, code) => `Banni par ${by} le ${when} · ban ${code}`,
        length: 'Durée',
        state: 'État',
    },
    lengthOf: (minutes) => {
        if (minutes === null) {
            return 'Permanent';
        }
        if (minutes % (24 * 60) === 0) {
            return count(minutes / (24 * 60), { one: 'jour', other: 'jours' });
        }
        if (minutes % 60 === 0) {
            return count(minutes / 60, { one: 'heure', other: 'heures' });
        }
        return count(minutes, { one: 'minute', other: 'minutes' });
    },
});

export const moderation = section('moderation', {
    actions: (name) => `Actions pour ${name}`,
    openProfile: 'Ouvrir le profil',
    kick: 'Kick…',
    ban: 'Bannir…',
    message: 'Message…',
    more: 'Plus d’actions serveur',
    counter: (used, max) => `${number(used)} / ${number(max)}`,
    player: (id, licence) => (licence === null ? `ID serveur ${id}` : `ID serveur ${id} · ${licence}`),
    raised: (event) =>
        `Observer n’en montre rien aux joueurs\u00a0: il lève ${event}, et les ressources de votre serveur l’affichent. Sans ressource qui le traite, personne ne le lit.`,
    kickDialog: {
        title: (name) => `Kicker ${name}`,
        reason: 'Raison',
        reasonHint: 'Le joueur la lit dans le message de kick, et peut se reconnecter tout de suite.',
        reasonMissing: 'Dites pourquoi\u00a0: le joueur le lit.',
        submit: 'Kicker',
        done: (name) => `Le serveur a reçu l’ordre de kicker ${name}.`,
    },
    kickAll: {
        menu: 'Kicker tout le monde…',
        title: 'Kicker tout le monde\u202f?',
        lead: (online) =>
            online === 0
                ? 'Aucun joueur n’est connecté.'
                : `${count(online, { one: 'joueur est connecté', other: 'joueurs sont connectés' })}. Chacun est déconnecté avec le message de kick, et peut se reconnecter tout de suite.`,
        reason: 'Raison',
        reasonHint: 'Chaque joueur la lit dans le message de kick.',
        reasonMissing: 'Dites pourquoi\u00a0: chaque joueur le lit.',
        submit: 'Kicker tout le monde',
        done: (online) =>
            online === 0
                ? 'Personne n’était connecté.'
                : `Le serveur a reçu l’ordre de kicker ${online === 1 ? 'le joueur connecté' : `les ${number(online)} joueurs connectés`}.`,
    },
    announce: {
        menu: 'Envoyer une annonce…',
        title: 'Envoyer une annonce',
        text: 'Annonce',
        missing: 'Écrivez l’annonce.',
        submit: 'Envoyer',
        done: 'L’annonce a été envoyée au serveur.',
    },
    messageDialog: {
        title: (name) => `Message à ${name}`,
        text: 'Message',
        missing: 'Écrivez le message.',
        submit: 'Envoyer',
        done: (name) => `Le message pour ${name} a été envoyé au serveur.`,
    },
});
