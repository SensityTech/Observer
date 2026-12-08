import { section } from '../translation';
import { count, number } from './words';

const explanation = (value: number) => count(value, { one: 'explication', other: 'explications' });
const finding = (value: number) => count(value, { one: 'constat', other: 'constats' });

export const crashKnowledge = section('crashKnowledge', {
    title: 'Explications des crashs',
    gloss: 'Ce que le staff a découvert sur chaque crash.',
    open: 'Explications des crashs',
    loading: 'Lecture des explications des crashs',
    failed: 'Les explications des crashs n’ont pas pu être lues.',
    off: 'Les explications des crashs sont désactivées. Le propriétaire les active dans Paramètres, sous Fonctionnalités.',
    offOwner: 'Les explications des crashs sont désactivées.',
    turnOn: 'Les activer',
    search: 'Chercher dans les explications',
    searchHint: 'Un titre, une cause, un correctif, un module, un nom de code ou une ressource.',
    noMatch: 'Aucune explication ne correspond à cette recherche.',
    empty: 'Aucune explication pour l’instant. Écrivez-en une depuis une signature de crash dans Statistiques › Stabilité, ou importez un fichier partagé par un autre serveur.',
    emptyReader:
        'Aucune explication pour l’instant. Le staff les écrit depuis les signatures de crash dans Statistiques › Stabilité.',
    count: (notes) => explanation(notes),
    coverageTitle: 'Crashs expliqués',
    coverageCounts: (explained, crashes, range) =>
        `Sur ${range}, ${number(explained)} sur ${count(crashes, { one: 'crash', other: 'crashs' })} ont une explication.`,
    coverageNone: 'Aucun crash sur cette période.',
    coverageOff: 'Les déconnexions sont désactivées\u00a0: on ne sait pas quels crashs la base explique.',
    explainedMeta: (share) => `${share} expliqués`,
    write: 'Nouvelle explication',
    explain: 'Expliquer ce crash',
    explained: 'Expliqué',
    read: (title) => `Lire l’explication\u00a0: ${title}`,
    readShort: 'Lire',
    more: (others) => `et ${count(others, { one: 'autre', other: 'autres' })}`,
    import: 'Importer un fichier',
    export: 'Exporter',
    exportHint:
        'Télécharge les explications de ce serveur dans un fichier, sans ce que le staff a trouvé sur les crashs des joueurs.',
    exportFailed: 'Le fichier n’a pas pu être téléchargé.',
    edit: 'Modifier',
    delete: 'Supprimer',
    origins: {
        shipped: 'Livrée avec Observer',
        server: 'Écrite ici',
        imported: 'Importée',
    },
    confidences: { suspected: 'Supposée', likely: 'Probable', confirmed: 'Confirmée' },
    confidenceHint: {
        suspected: 'Une piste à vérifier.',
        likely: 'S’est vérifiée plus d’une fois.',
        confirmed: 'Ce qu’elle dit a corrigé le crash.',
    },
    written: (author, when) => `Par ${author}, ${when}`,
    edited: (author, when) => `modifiée par ${author}, ${when}`,
    cause: 'Cause probable',
    playerFix: 'Ce que le joueur peut faire',
    serverFix: 'Ce que le serveur peut faire',
    blames: 'Ressource en cause',
    links: 'En savoir plus',
    matches: 'Correspond à',
    untrusted:
        'Écrite par une personne\u00a0: lisez-la comme tout conseil, et vérifiez un lien avant de l’ouvrir.',
    match: {
        signature: 'Cette signature',
        form: (form) => `forme «\u00a0${form}\u00a0»`,
        label: (label) => `nom de code ${label}`,
        module: (module) => `module ${module}`,
        build: (build) => `build du jeu ${build}`,
        offsets: (from, to) => `offset de ${from} à ${to}`,
        resource: (resource) => `asset de ${resource}`,
        code: (code) => `code ${code}`,
    },
    findings: {
        title: 'Ce que le staff a trouvé',
        empty: 'Rien de noté pour l’instant.',
        count: (findings) => finding(findings),
        loading: 'Lecture des constats',
        failed: 'Les constats n’ont pas pu être lus.',
        add: 'Noter ce que vous avez trouvé',
        text: 'Ce que vous avez trouvé',
        textHint:
            'Ce que le joueur avait, ce que vous avez essayé et ce qui a corrigé le crash. 2\u202f000 caractères au plus.',
        about: (name) => `Sur le crash de ${name}`,
        aboutHint: 'Le constat nomme ce joueur pour qui voit les joueurs. Oublier le joueur le supprime.',
        unnamed: 'Un joueur',
        hiddenPlayer: 'un joueur',
        by: (by, when) => `${by}, ${when}`,
        save: 'Le noter',
        delete: 'Supprimer ce constat',
        missing: 'Écrivez ce que vous avez trouvé.',
    },
    editor: {
        create: 'Nouvelle explication',
        edit: 'Modifier l’explication',
        matchKind: 'Quels crashs elle explique',
        kinds: { signature: 'Une signature', pattern: 'Un motif' },
        signature: 'Signature',
        signatureHint: 'Telle que l’écrit la carte Signatures de crash\u00a0: hash:GTA5_b3095.exe+1A2B3C.',
        patternHint:
            'Chaque partie remplie doit correspondre\u202f; une au moins. Une partie vide correspond à tout.',
        form: 'Forme',
        anyForm: 'Toute forme',
        label: 'Nom de code',
        module: 'Module',
        moduleHint: 'Sans le build du jeu\u00a0: GTA5.exe, gta-streaming-five.dll.',
        build: 'Build du jeu',
        offsetFrom: 'Offset de',
        offsetTo: 'Offset à',
        offsetHint:
            'En hexadécimal, bornes comprises. Les offsets d’un module changent d’un build du jeu à l’autre.',
        resource: 'Asset de la ressource',
        code: 'Code',
        codeHint: 'Un code d’erreur, ERR_GFX_D3D_INIT, ou le code d’exception d’un chargement, c0000005.',
        title: 'Titre',
        titleHint: 'Une ligne\u00a0: ce qu’est le crash, avec les mots que le staff chercherait.',
        cause: 'Cause probable',
        playerFix: 'Ce que le joueur peut faire',
        serverFix: 'Ce que le serveur peut faire',
        textHint: 'Texte brut, 4\u202f000 caractères au plus. Remplissez au moins l’un des trois.',
        blames: 'Ressource en cause',
        blamesHint: 'La ressource fautive, s’il y en a une.',
        links: 'Liens',
        linksHint:
            'Un par ligne, en http ou https\u00a0: un fichier source de FiveM, une page ou un fil du forum Cfx.re. 8 au plus.',
        confidence: 'Confiance',
        save: 'Enregistrer',
        submitNew: 'L’écrire',
        cancel: 'Annuler',
    },
    remove: {
        title: (title) => `Supprimer «\u00a0${title}\u00a0»\u202f?`,
        body: (findings) =>
            findings === 0
                ? 'L’explication est supprimée. Le journal d’audit garde trace qu’elle a existé.'
                : `L’explication est supprimée avec ${finding(findings)}. Le journal d’audit garde trace qu’elle a existé.`,
        confirm: 'Supprimer',
    },
    importing: {
        title: 'Importer un fichier d’explications des crashs',
        file: 'Fichier',
        fileHint:
            'Un fichier .json exporté par un autre Observer\u00a0: 1\u00a0Mo et 1\u202f000 entrées au plus.',
        unreadable: 'Ce fichier n’a pas pu être lu.',
        read: 'Lire le fichier',
        new: (entries) =>
            `${count(entries, { one: 'nouvelle explication', other: 'nouvelles explications' })} à ajouter.`,
        same: (entries) =>
            `${count(entries, { one: 'explication est', other: 'explications sont' })} déjà là.`,
        skipped: (entries) =>
            `${count(entries, { one: 'entrée écartée', other: 'entrées écartées' })}\u00a0: forme autre que celle qu’écrit Observer, ou doublon.`,
        conflicts: (entries) =>
            `${count(entries, { one: 'explication diffère', other: 'explications diffèrent' })} de celles d’ici. La vôtre reste, sauf si vous prenez celle du fichier.`,
        mine: 'Ici',
        theirs: 'Dans le fichier',
        take: 'Prendre celle du fichier',
        nothing: 'Rien à importer\u00a0: chaque entrée est déjà là.',
        submit: 'Importer',
        done: (added, replaced) =>
            `${count(added, { one: 'explication ajoutée', other: 'explications ajoutées' })}, ${count(replaced, { one: 'remplacée', other: 'remplacées' })}.`,
    },
});
