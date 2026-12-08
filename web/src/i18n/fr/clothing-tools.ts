import type { Messages } from '../en';
import { piece } from '../translation';
import { count, list, number } from './words';

type Clothing = Messages['clothing'];

const garment = (value: number) => count(value, { one: 'vêtement', other: 'vêtements' });
const texture = (value: number) => count(value, { one: 'texture', other: 'textures' });

export const clothingTools = piece<Clothing>()({
    compare: {
        title: 'Comparer deux versions',
        about: 'Ce qui a changé entre elles, vêtement par vêtement.',
        from: 'De',
        to: 'À',
        version: (revision, at, cause) => `v${String(revision)} · ${at} · ${cause}`,
        same: 'Aucun vêtement ne diffère entre ces deux versions.',
        summary: (added, changed, removed) =>
            `${number(added)} ajoutés, ${number(changed)} modifiés, ${number(removed)} retirés.`,
        kinds: { added: 'Ajouté', changed: 'Modifié', removed: 'Retiré' },
        fields: {
            label: 'Nom',
            slot: 'Emplacement',
            gender: 'Genre',
            place: 'Numéro',
            pack: 'Pack',
            model: 'Modèle',
            textures: 'Textures',
            skin: 'Teint',
            sound: 'Son',
            flags: 'Flags',
            shops: 'Magasins',
            tags: 'Tags',
            creator: 'Créateur',
            gen9: 'Modèle Gen9',
        },
        empty: 'aucun',
        more: (value) => `${number(value)} autres vêtements modifiés.`,
    },
    journal: {
        title: 'Historique',
        none: 'Aucune version gardée ne modifie ce vêtement.',
        by: (by, at) => (by === null ? `Observer · ${at}` : `${by} · ${at}`),
        more: (value) => `${number(value)} versions plus anciennes dans l’onglet Historique.`,
    },
    everySearch: {
        title: 'Chercher un vêtement dans toutes les ressources',
        placeholder: 'Chercher un vêtement dans toutes les ressources\u00a0: nom, numéro, fichier ou tag',
        results: 'Vêtements trouvés',
        none: (query) => `Aucun vêtement d’aucune ressource ne répond à «\u00a0${query}\u00a0».`,
        where: (resource, slot, position, gender) => `${resource} · ${slot} ${position} · ${gender}`,
        truncated: 'D’autres vêtements correspondent\u00a0: tapez plus pour affiner.',
    },
    batch: {
        tags: 'Tags',
        on: (holding, of) => `${number(holding)}/${number(of)}`,
        addTag: 'Ajouter un tag à chacun',
        removeTag: (tag) => `Retirer le tag ${tag} de chacun`,
        shops: 'Magasins',
        shopChoices: { offered: 'Proposé', hidden: 'Masqué' },
        setCreator: 'Définir pour chacun',
    },
    features: {
        title: 'Outils',
        about: 'Activés ou désactivés dans ce navigateur seulement.',
        names: {
            search: {
                title: 'Chercher un vêtement dans toutes les ressources',
                about: 'Une recherche au-dessus des ressources, dans chaque vêtement de chacune.',
            },
            journal: {
                title: 'L’historique de chaque vêtement',
                about: 'Dans le panneau d’un vêtement, les versions qui l’ont modifié\u00a0: qui, quand et comment.',
            },
            ped: {
                title: 'Dessiner les vêtements sur le ped',
                about: 'Chaque aperçu commence sur le ped freemode, une fois ses fichiers envoyés dans Paramètres › Vêtements.',
            },
            gen9: {
                title: 'Montrer la couverture Gen9 aussi pour les ressources Legacy',
                about: 'Combien de vêtements ont leurs fichiers FiveM Enhanced, avant qu’une ressource ne streame vers lui. Les ressources qui streament vers Enhanced la montrent toujours.',
            },
            batch: {
                title: 'Modifier plusieurs vêtements à la fois',
                about: 'Tags, magasins, son, flags et créateur pour une sélection dans l’éditeur.',
            },
        },
    },
    modelTools: {
        lods: 'Distances des LOD…',
        lodsTitle: 'Distances des niveaux de détail',
        lodsAbout:
            'Jusqu’à quelle distance, en mètres, chaque niveau de détail est dessiné avant que le suivant prenne le relais.',
        embedded: 'Textures embarquées',
        replace: (name) => `Remplacer ${name} par une image…`,
        rename: (name) => `Renommer ${name}…`,
        remove: (name) => `Retirer ${name}`,
        add: 'Ajouter une texture embarquée…',
        addTitle: 'Ajouter une texture embarquée',
        renameTitle: (name) => `Renommer ${name}`,
        name: 'Nom',
        nameHint: 'Lettres, chiffres et soulignés, comme les shaders la nomment.',
        pickImage: 'Image de la texture embarquée',
        apply: 'Appliquer',
        working: 'Reconstruction du modèle…',
        done: (before, after) =>
            `Modèle refait\u00a0: ${before} avant, ${after} maintenant. Annuler le retire.`,
        keyedAlike:
            'Les textures embarquées de ce modèle partagent un code, et son fichier ne dit pas laquelle chaque shader lie\u00a0: Observer laisse le modèle tel quel.',
    },
    levels: {
        open: 'Niveaux de détail…',
        title: (garments) => `Niveaux de détail de ${garment(garments)}`,
        about: 'Créés à partir du niveau haut, comme Vestium les crée, pour que le jeu dessine moins de triangles au loin. Rien ne change avant d’appliquer\u00a0: le tableau montre ce que donnerait chaque niveau.',
        mode: 'Ce qu’il faut créer',
        modes: { missing: 'Les niveaux manquants', again: 'Un niveau à refaire' },
        missingAbout:
            'Chaque niveau qui manque à un drawable, ou qui ne fait que copier son niveau haut, à 50, 25 et 10 % de ses triangles. Un niveau ne dessine jamais plus que celui au-dessus\u00a0: quand celui-ci est plus léger que ce que la coupe peut atteindre, le niveau le copie.',
        level: 'Niveau',
        keep: 'Triangles gardés',
        keepValue: (percent) => `${number(percent)} %`,
        reading: 'Calcul de chaque niveau…',
        garment: 'Vêtement',
        drawable: (index) => `Drawable ${number(index)}`,
        triangles: 'Triangles',
        from: (high, made) => `${number(high)} → ${number(made)}`,
        error: 'Déplace au plus',
        metres: (value) =>
            `${new Intl.NumberFormat('fr', { maximumFractionDigits: 1 }).format(value * 1000)} mm`,
        copied: (level) => `Copie le niveau ${level}, plus léger`,
        skipped: 'Non créé',
        nothing: 'Aucun niveau à créer\u00a0: chaque drawable a déjà ses niveaux.',
        more: (rows) => `Et ${count(rows, { one: 'niveau', other: 'niveaux' })} de plus`,
        apply: (levels) => `Créer ${count(levels, { one: 'niveau', other: 'niveaux' })}`,
        done: (levels, models) =>
            `${count(levels, { one: 'niveau créé', other: 'niveaux créés' })} dans ${count(models, { one: 'modèle', other: 'modèles' })}, en une seule version\u00a0: Annuler retire le tout.`,
        failed: (models) =>
            `${count(models, { one: 'modèle est resté', other: 'modèles sont restés' })} tels quels\u00a0:`,
        sizes: (before, after) => `Les modèles\u00a0: ${before} avant, ${after} maintenant.`,
    },
    optimise: {
        title: (garments) => `Optimiser les textures de ${garment(garments)}`,
        titleTextures: (textures) => `Optimiser ${texture(textures)}`,
        about: 'Chaque texture est refaite plus légère pour le jeu\u00a0: ses côtés plafonnés et arrondis à une puissance de deux, puis compressée avec ses mipmaps.',
        compression: 'Compression',
        compressions: {
            automatic: 'Automatique',
            keep: 'Garder',
            bc1: 'BC1',
            bc3: 'BC3',
        },
        maxSize: 'Plus grand côté',
        noCap: 'Tel quel',
        side: (size) => `${String(size)} px au plus`,
        switches: {
            powerOfTwo: {
                title: 'Arrondir à une puissance de deux',
                about: 'Les côtés que le jeu streame le mieux\u00a0: 256, 512, 1024…',
            },
            mipmaps: {
                title: 'Créer les mipmaps',
                about: 'Des copies plus petites que le jeu dessine au loin.',
            },
            halve: {
                title: 'Diviser les deux côtés par deux',
                about: 'Un quart de la mémoire, pour les textures plus grandes qu’elles n’en ont l’air.',
            },
        },
        run: 'Optimiser',
        done: (textures, before, after) =>
            `${count(textures, { one: 'texture optimisée', other: 'textures optimisées' })}\u00a0: ${before} avant, ${after} maintenant.`,
        failed: (textures) =>
            `${count(textures, { one: 'texture n’a', other: 'textures n’ont' })} pas pu être refaite${textures > 1 ? 's' : ''}\u00a0:`,
        undo: 'Annuler le retire, comme tout changement.',
        open: 'Optimiser…',
        openTexture: 'Optimiser cette texture…',
    },
    unchanged: {
        unreadable: 'OpenRage ne lit pas le fichier',
        unwritable: 'OpenRage ne réécrit pas le modèle',
        nothingToDo: 'Rien à changer',
        noTexture: 'Aucune texture embarquée de ce nom',
        noLevel: 'Aucun niveau de détail n’a pu être fait',
        keyedAlike:
            'Ses textures embarquées partagent un code, et l’on ne sait pas laquelle chaque shader lie',
        empty: 'Le dictionnaire ne contient aucune texture',
        enhanced: 'Le dictionnaire est disposé pour Enhanced',
        resize: 'L’image n’a pas pu être redimensionnée',
        store: 'Observer n’a pas pu lire ou garder le fichier',
    },
    rules: {
        title: 'Vérifications laissées de côté',
        about: 'Une vérification désactivée, ou laissée passer pour certains vêtements, n’apparaît plus parmi les constats. Les erreurs ne sont jamais laissées de côté\u00a0: le jeu casse dessus.',
        none: 'Chaque vérification tourne.',
        off: 'Désactivée pour toute la ressource',
        turnOn: 'Réactiver',
        waived: (garments) =>
            `Laissée passer pour ${list(garments.slice(0, 6))}${garments.length > 6 ? ` et ${number(garments.length - 6)} de plus` : ''}`,
        checkAgain: 'Revérifier',
    },
    packTools: {
        compact: 'Compacter les packs…',
        rebalance: 'Rééquilibrer les props…',
        about: 'Chaque opération est prévisualisée avant que rien ne bouge, et s’annule avec Ctrl Z.',
        frozen: 'Les numéros sont figés\u00a0: défigez-les ci-dessus pour compacter les packs ou déplacer des props.',
        compactTitle: 'Compacter les packs',
        compactWarning:
            'Des vêtements peuvent prendre d’autres numéros\u00a0: tout ce qui se fonde sur le numéro d’un vêtement, tenues enregistrées, magasins ou scripts, doit être refait ensuite.',
        options: {
            removeDummies: {
                title: 'Retirer les places réservées entre les vêtements',
                about: 'Les vêtements qui suivent chacune se resserrent.',
            },
            removeTrailingDummies: {
                title: 'Retirer les places réservées après le dernier vêtement',
                about: 'Elles ne font qu’allonger le YMT.',
            },
            placeSetAside: {
                title: 'Placer les vêtements mis de côté',
                about: 'Chacun va là où il reste de la place.',
            },
            consolidatePacks: {
                title: 'Redistribuer les vêtements dans les packs addon',
                about: 'Chaque pack est rempli avant le suivant.',
            },
            includeReplacePacks: {
                title: 'Passer aussi les packs de remplacement',
                about: 'Leurs places réservées reflètent la collection de Rockstar\u202f; leurs vêtements y restent.',
            },
        },
        preview: 'Ce que cela ferait',
        nothing: 'Rien à compacter\u00a0: chaque pack est aussi serré que ces choix le permettent.',
        removedDummies: (value) =>
            `${count(value, { one: 'place réservée retirée', other: 'places réservées retirées' })}`,
        movedGarments: (value) =>
            `${count(value, { one: 'vêtement change', other: 'vêtements changent' })} de pack`,
        placedSetAside: (value) =>
            `${count(value, { one: 'vêtement mis de côté placé', other: 'vêtements mis de côté placés' })}`,
        stillSetAside: (value) =>
            `${count(value, { one: 'vêtement reste', other: 'vêtements restent' })} de côté\u00a0: il ne reste plus de place`,
        shifted: (value) =>
            `${count(value, { one: 'vêtement prend', other: 'vêtements prennent' })} un autre numéro ou un autre pack`,
        reclaimed: (value) =>
            `${count(value, { one: 'entrée YMT', other: 'entrées YMT' })} que la construction n’écrit plus`,
        paddedBack: (value) =>
            `${count(value, { one: 'place', other: 'places' })} que Rockstar garde, que la construction réécrit de toute façon`,
        emptied: (packs) => `Laissés vides\u00a0: ${list(packs)}`,
        skippedLocked: (packs) =>
            `Gardés tels quels, pour les places que garde Rockstar\u00a0: ${list(packs)}`,
        consolidationSkipped:
            'Les packs sont trop pleins pour être redistribués sans dépasser une limite\u00a0: seules les places réservées et les vêtements mis de côté sont traités.',
        compactConfirm: 'Compacter',
        merge: 'Fusionner les packs addon…',
        mergeTitle: (pack) => `Fusionner les packs addon dans ${pack}`,
        mergeWarning:
            'Chaque vêtement déplacé prend un autre numéro\u00a0: les magasins, les tenues enregistrées et les scripts qui en nomment un doivent être refaits. Annuler le retire.',
        mergeLine: (from, into, garments, reserved) =>
            `${from}\u00a0: ${count(garments, { one: 'vêtement va', other: 'vêtements vont' })} après ceux de ${into}${reserved > 0 ? `, ${count(reserved, { one: 'place réservée abandonnée', other: 'places réservées abandonnées' })}` : ''}`,
        mergeConfirm: (garments) => `Déplacer ${garment(garments)}`,
        rebalanceTitle: 'Rééquilibrer les props',
        rebalanceAbout:
            'Le YMT d’un pack contient 255 props d’un genre au plus. Les props les plus hauts au-delà vont dans les packs qui ont de la place.',
        noProps: 'Aucun YMT ne contient plus de 255 props\u00a0: rien à déplacer.',
        moved: (value) =>
            `${count(value, { one: 'prop va', other: 'props vont' })} dans un pack qui a de la place`,
        left: (pack, gender, value) =>
            `${pack}, ${gender}\u00a0: ${count(value, { one: 'prop reste', other: 'props restent' })} au-delà de 255, aucun pack n’a de place`,
        rebalanceConfirm: (value) => `Déplacer ${count(value, { one: 'prop', other: 'props' })}`,
    },
    enhancedFiles: {
        title: 'Fichiers Gen9 (Enhanced)',
        none: 'Aucun pour l’instant. FiveM pour GTAV Enhanced a besoin du modèle Gen9 de ce vêtement\u00a0: ses textures peuvent être converties depuis celles de Legacy, son modèle non.',
        model: 'Modèle',
        noModel: 'Aucun\u00a0: le modèle Legacy le remplace',
        firstPerson: 'Première personne',
        alternates: 'Variantes',
        textures: 'Textures',
        own: (letter) => `Texture ${letter}\u00a0: son propre fichier Gen9`,
        converted: (letter) => `Texture ${letter}\u00a0: convertie depuis celle de Legacy`,
        attach: 'Ajouter les fichiers Gen9…',
        replace: 'Remplacer les fichiers Gen9…',
        remove: 'Les retirer',
    },
    duplicates: {
        about: 'Les vêtements qui portent le même modèle. Une copie pour l’autre genre, ou le même modèle sous d’autres textures, est souvent voulue\u00a0: gardez-les, et leur constat disparaît. Sinon, gardez le premier et supprimez les autres, ou réservez leurs places.',
        none: 'Aucun vêtement ne porte le même modèle qu’un autre.',
        noneLeft: 'Chaque modèle porté plus d’une fois est gardé exprès.',
        group: (value) => `Le même modèle, ${garment(value)}`,
        keepAll: 'Les garder tous',
        keepAllAbout:
            'Ils sont faits pour le partager\u00a0: le constat disparaît, jusqu’à ce que quelqu’un revérifie le groupe.',
        keepFirst: (others) =>
            others === 1
                ? 'Garder le premier, supprimer l’autre'
                : `Garder le premier, supprimer les ${number(others)} autres`,
        keptTitle: 'Gardés exprès',
        checkAgain: 'Revérifier',
        first: 'premier',
        noPack: 'Mis de côté',
        where: (pack, slot, position, gender, textures) =>
            [pack, position === null ? slot : `${slot} ${position}`, gender, texture(textures)].join(' · '),
        reserve: (label) => `Remplacer ${label} par une place réservée`,
        delete: (label) => `Supprimer ${label}, vers la corbeille`,
        showAll: (value) => `Afficher les ${number(value)}`,
        moreGroups: (value) =>
            value === 1 ? 'Afficher un groupe de plus' : `Afficher ${number(value)} groupes de plus`,
    },
    setAside: {
        title: 'Mis de côté',
        count: (value) => garment(value),
        about: 'Ces vêtements attendent hors de tout pack\u00a0: la construction les laisse de côté jusqu’à ce que vous les déplaciez dans un pack.',
        frozen: 'Ces vêtements attendent hors de tout pack. Les numéros sont figés\u00a0: défigez-les dans Réglages pour les déplacer dans un pack.',
        moveAll: 'Les déplacer tous',
        moveOne: (label) => `Déplacer ${label} dans un pack`,
        delete: (label) => `Supprimer ${label}, vers la corbeille`,
        detail: (slot, code, gender, textures) => `${slot} (${code}) · ${gender} · ${texture(textures)}`,
        reasons: {
            'slot-overflow':
                'Au-delà de la limite de leur emplacement, ou remis après que leur pack était plein ou supprimé',
            'gen9-locked':
                'Sur une place que Rockstar garde pour les consoles dans la collection que le pack remplace',
            'duplicate-position': 'Sur une place déjà occupée par un autre vêtement',
            'collection-conflict': 'D’une collection qui appartient déjà à un autre pack',
            packGone: 'Dans un pack qui n’existe plus',
        },
    },
    outfit: {
        title: 'Porté avec',
        add: 'Porter avec…',
        clear: 'Tout retirer',
        remove: (name) => `Retirer ${name}`,
        pickTitle: 'Porter un vêtement avec celui-ci',
        pickAbout:
            'L’aperçu le dessine avec chaque vêtement de ce genre que vous ouvrez, un par emplacement. Rien ne change dans la ressource.',
    },
    picker: {
        search: 'Nom, numéro ou fichier',
        list: 'Vêtements à choisir',
        none: 'Aucun vêtement ne correspond.',
        more: (value) => `${number(value)} de plus\u00a0: tapez pour affiner la liste.`,
        detail: (slot, position, gender, textures) =>
            `${slot} · ${position} · ${gender} · ${texture(textures)}`,
        copyTitle: (letter) => `Copier la texture ${letter} vers un vêtement`,
        copyAbout: 'La copie va après la dernière texture du vêtement choisi.',
        moveTitle: (letter) => `Déplacer la texture ${letter} vers un vêtement`,
        moveAbout:
            'Elle va après la dernière texture du vêtement choisi\u202f; sa lettre reste réservée ici, pour que les lettres suivantes gardent leur place.',
    },
});
