import { formatDuration } from '../format';
import { section } from '../translation';
import { number } from './words';

export const notFound = section('notFound', {
    title: 'Cette page n’existe pas.',
    back: 'Retour au panel',
});

export const forbidden = section('forbidden', {
    title: 'Accès refusé',
    gloss: 'Cette page n’est pas pour votre compte.',
    body: (permission) =>
        `Elle demande une permission que votre compte n’a pas\u00a0: ${permission}. Qui gère les utilisateurs peut l’accorder.`,
    anyOf: (names) =>
        `Elle demande l’une de ces permissions, que votre compte n’a pas\u00a0: ${new Intl.ListFormat('fr', { type: 'disjunction' }).format(names)}. Qui gère les utilisateurs peut en accorder une.`,
    ownerOnly:
        'Seul le propriétaire ouvre cette page\u00a0: la façon dont FXServer démarre décide de ce qui tourne sur l’hôte, ce qu’aucune permission n’accorde.',
    back: 'Ouvrir mon compte',
});

export const signIn = section('signIn', {
    home: 'Observer, accueil',
    preferences: 'Langue et thème',
    copyright: (year) => `© ${year} Observer`,
    stage: {
        title: 'Votre serveur, en direct',
        live: 'En direct',
        marker: 'Redémarrages planifiés',
        fact: 'Des redémarrages à l’heure.',
        factTone: 'Annoncés d’abord.',
        factBody: {
            before: 'Les redémarrages suivent le planning que vous fixez, dans votre fuseau horaire, heure d’été comprise. Avant chacun, vos ressources reçoivent ',
            code: 'observer:restartScheduled',
            after: ' à chaque palier d’avertissement, de 30 minutes à 1, pour prévenir les joueurs et enregistrer ce qu’elles doivent.',
        },
        tick: { name: 'svMain', value: '6,8 ms' },
        players: { name: 'joueurs', value: '187 / 256' },
        events: 'Derniers événements',
        sample: 'Données d’exemple',
        ticker: 'Derniers événements sur le serveur principal, données d’exemple',
        observer: 'Observer',
        ownerInitials: 'BA',
        samples: {
            user: {
                title: 'Nouveau sous-utilisateur',
                detail: 'kenji · Modérateur',
                figure: '+1',
                time: '16:09',
            },
            crash: {
                title: 'Crash rattrapé',
                detail: 'lua54 · dump enregistré',
                figure: '12 s',
                time: '14:04',
            },
            hitch: {
                title: 'À-coup analysé',
                detail: 'svMain · limité par les E/S',
                figure: '412 ms',
                time: '13:40',
            },
            build: {
                title: 'Build appliqué',
                detail: 'période d’essai validée',
                figure: '37872',
                time: '06:10',
            },
            restart: {
                title: 'Redémarrage effectué',
                detail: 'planifié, annoncé',
                figure: '41 s',
                time: '06:00',
            },
        },
    },
});

export const login = section('login', {
    eyebrow: 'Connexion',
    title: 'Bon retour.',
    tone: 'Observer veille, connecté ou non.',
    lead: 'Connectez-vous pour retrouver la console, le planning et les mesures de votre serveur.',
    form: 'Se connecter à Observer',
    username: 'Nom d’utilisateur',
    password: 'Mot de passe',
    forgot: 'Mot de passe oublié\u202f?',
    forgotTitle: 'Demander un mot de passe temporaire',
    forgotBody: {
        before: 'Les comptes sont gérés par le propriétaire du serveur, ou par quelqu’un qu’il autorise à gérer les utilisateurs. Il peut réinitialiser votre mot de passe depuis la page Utilisateurs, ou lancer ',
        code: 'observer user reset-password <name>',
        after: ' sur l’hôte.',
    },
    forgotAfter:
        'Vous vous connectez ensuite avec le mot de passe temporaire, valable 72 heures, et choisissez le vôtre.',
    closeHelp: 'Fermer l’aide',
    remember: 'Rester connecté',
    submit: 'Se connecter',
    wait: (seconds) => `Réessayez dans ${formatDuration('fr', seconds)}`,
    throttled: (seconds) => `Trop de tentatives. Réessayez dans ${formatDuration('fr', seconds)}.`,
    noSignUp:
        'Pas d’inscription\u00a0: le propriétaire du serveur, ou quelqu’un qu’il autorise à gérer les utilisateurs, crée les comptes.',
    discord: 'Se connecter avec Discord',
    discordOr: 'ou avec un mot de passe',
    discordElsewhere: 'La connexion Discord fonctionne à l’adresse propre du panel.',
    discordOpen: (address) => `Ouvrir ${address}`,
    guard: 'Après 5 tentatives échouées en 15 minutes, ce nom d’utilisateur est suspendu depuis votre réseau, un peu plus longtemps à chaque fois, jusqu’à 15 minutes. Les tentatives échouées sont écrites dans le journal d’audit.',
    second: {
        eyebrow: 'Double authentification',
        title: 'Encore une étape.',
        tone: 'Votre mot de passe était le bon.',
        lead: 'Votre compte demande un code de votre application d’authentification. Ouvrez-la et saisissez le code qu’elle affiche pour Observer.',
        form: 'Saisissez votre code',
        code: 'Code',
        codeHint:
            'Les 6 chiffres de votre application. Téléphone perdu ? Saisissez l’un de vos codes de secours.',
        submit: 'Vérifier',
        back: 'Utiliser un autre compte',
    },
});

export const twoFactorRequired = section('twoFactorRequired', {
    eyebrow: 'Double authentification',
    title: 'Protégez votre compte.',
    tone: 'Le propriétaire du serveur demande une seconde étape.',
    lead: 'Ici, chaque compte à mot de passe a besoin de la double authentification. Configurez-la avec une application d’authentification sur votre téléphone pour ouvrir le panel.',
    signOut: 'Me déconnecter',
    discordLead:
        'Ici, chaque compte a besoin de la double authentification, et Discord n’a pas dit que la vôtre est activée. Activez-la dans les réglages de Discord, puis déconnectez-vous et reconnectez-vous avec Discord\u00a0: Observer la vérifie à chaque fois.',
    discordSignOut: 'Me déconnecter',
});

export const twoFactorSetup = section('twoFactorSetup', {
    title: 'Configurer la double authentification',
    passwordBody:
        'Il vous faut une application d’authentification sur votre téléphone, comme 2FAS, Aegis, Google Authenticator ou un gestionnaire de mots de passe. Saisissez votre mot de passe pour commencer.',
    password: 'Mot de passe',
    continue: 'Continuer',
    scan: 'Scannez ce QR code avec votre application d’authentification.',
    qr: 'QR code à scanner avec votre application d’authentification',
    manual: 'Impossible de le scanner ? Saisissez plutôt cette clé dans l’application.',
    key: 'Clé',
    code: 'Code de l’application',
    codeHint: 'Les 6 chiffres que l’application affiche maintenant pour Observer.',
    verify: 'Activer',
    codesTitle: 'Gardez vos codes de secours',
    codesBody:
        'Si vous perdez votre téléphone, chaque code vous connecte une fois à la place de l’application. Rangez-les en lieu sûr, loin de votre téléphone : ils ne sont plus affichés.',
    codesLabel: 'Vos codes de secours',
    copy: 'Copier les codes',
    copied: 'Copiés',
    saved: 'Je les ai gardés',
});

export const setup = section('setup', {
    eyebrow: 'Premier lancement',
    title: 'Configurer Observer.',
    tone: 'Commencez par le compte propriétaire.',
    lead: 'Le propriétaire a toutes les permissions, maintenant et plus tard, et crée les autres comptes. Choisissez un nom d’utilisateur et un mot de passe d’au moins 12 caractères.',
    form: 'Créer le compte propriétaire',
    username: 'Nom d’utilisateur',
    usernameHint: 'De 3 à 32 lettres, chiffres, points, tirets ou soulignés.',
    password: 'Mot de passe',
    passwordHint: 'Au moins 12 caractères.',
    confirm: 'Confirmer le mot de passe',
    remember: 'Rester connecté',
    submit: 'Créer le compte propriétaire',
    noToken: 'Cette page demande le lien de configuration affiché par Observer à son premier lancement.',
    linkNote: {
        before: 'Le lien fonctionne une fois, pendant 30 minutes. Pour en avoir un nouveau, lancez ',
        code: 'observer setup-link',
        after: ' sur l’hôte.',
    },
    signInInstead: 'Aller à la page de connexion',
});

export const passwordChange = section('passwordChange', {
    eyebrow: 'Nouveau mot de passe',
    title: 'Choisissez votre mot de passe.',
    tone: 'Le temporaire s’arrête ici.',
    lead: 'Votre compte a reçu un mot de passe temporaire. Choisissez-en un que vous seul connaissez, d’au moins 12 caractères, pour ouvrir le panel.',
    form: 'Choisir un nouveau mot de passe',
    current: 'Mot de passe temporaire',
    next: 'Nouveau mot de passe',
    nextHint: 'Au moins 12 caractères.',
    confirm: 'Confirmer le nouveau mot de passe',
    submit: 'Enregistrer et continuer',
    note: 'Vos autres sessions se terminent quand le mot de passe change.',
    signOut: 'Se déconnecter plutôt',
});

export const reauth = section('reauth', {
    title: 'Confirmez votre mot de passe',
    body: 'Cette action demande de nouveau votre mot de passe. Une fois confirmé, il n’est plus demandé pendant 10 minutes, ou plus si le propriétaire l’a choisi.',
    twoFactorTitle: 'Confirmez que c’est vous',
    twoFactorBody:
        'Cette action demande de nouveau votre mot de passe et un code de votre application d’authentification. Une fois confirmés, ils ne sont plus demandés pendant 10 minutes, ou plus si le propriétaire l’a choisi.',
    password: 'Mot de passe',
    code: 'Code',
    codeHint: 'De votre application d’authentification, ou l’un de vos codes de secours.',
    submit: 'Confirmer',
    discordTitle: 'Confirmez que c’est vous',
    discordBody:
        'Cette action demande de confirmer qui vous êtes. Vous vous êtes connecté avec Discord\u00a0: confirmez avec Discord, puis réessayez. Vous revenez sur cette page, et ce n’est plus demandé pendant 10 minutes, ou plus si le propriétaire l’a choisi.',
    discordUnsaved:
        'Vous allez quitter la page, et ce que vous y avez changé n’est pas encore enregistré. Copiez d’abord ce que vous voulez garder.',
    discordSubmit: 'Continuer avec Discord',
    discordFailed: 'Discord n’a pas confirmé qui vous êtes',
});

export const server = section('server', {
    loadFailed: 'Les réglages de lancement n’ont pas pu être chargés.',
    unsaved: 'Rien n’est encore enregistré\u00a0: Observer a besoin de ces réglages pour démarrer FXServer.',
    changedElsewhere:
        'Ces réglages ont été modifiés dans une autre session depuis leur ouverture. Abandonnez vos changements pour voir les siens, puis refaites les vôtres.',
    buildSelected: (build) => `FXServer démarre le build ${build}, choisi sur la page Builds FXServer.`,
    buildNone: 'Aucun build n’est encore sélectionné.',
    buildUnknown: 'Le build sélectionné n’est pas connu tant que le lien en direct est coupé.',
    legacyBuild:
        'Jusqu’à cette version, FXServer tournait depuis un dossier à vous. Observer lance désormais les builds depuis son dossier de données\u00a0: importez-le sur la page Builds FXServer pour continuer à l’utiliser.',
    onesync: 'OneSync',
    onesyncModes: { off: 'Désactivé', on: 'Activé', legacy: 'Legacy' },
    editions: {
        fivemLegacy: 'FiveM Legacy',
        fivemEnhanced: 'FiveM Enhanced',
        redm: 'RedM',
    },
    onesyncHint:
        'Défini sur la ligne de commande, avant l’exécution de votre cfg\u00a0: un cfg qui définit onesync l’emporte.',
    autoStart: 'Démarrer FXServer avec Observer',
    autoStartHint: 'Quand Observer démarre, FXServer démarre aussi.',
    txadminEvents: 'Envoyer aussi les événements de txAdmin',
    txadminEventsHint:
        'Les ressources écrites pour txAdmin reçoivent aussi les événements de txAdmin, comme txAdmin:events:scheduledRestart, à côté de ceux d’Observer.',
    argument: (position) => `Convar ${number(position)}`,
    argumentName: 'Nom',
    argumentValue: 'Valeur',
    removeArgument: (position) => `Retirer la convar ${number(position)}`,
    addArgument: 'Ajouter une convar',
    noArguments:
        'Aucune convar pour l’instant. Ajoutez-en une\u00a0: son nom propose les convars que déclare FXServer.',
    discarded: 'Changements abandonnés\u00a0: le formulaire montre les réglages enregistrés.',
    saved: 'Enregistré. FXServer utilise ces réglages dès son prochain démarrage, redémarrage après un crash compris.',
    savedHang: 'Enregistré. La détection de blocage s’applique tout de suite, même à un serveur en marche.',
    savedBoth:
        'Enregistré. La détection de blocage s’applique tout de suite, même à un serveur en marche\u202f; les autres réglages dès le prochain démarrage de FXServer, redémarrage après un crash compris.',
    savedParts: (parts) => {
        const applies = {
            hang: 'la détection de blocage s’applique tout de suite, même à un serveur en marche',
            stopHold: 'l’attente des ressources s’applique dès le prochain arrêt',
            rest: 'les autres réglages s’appliquent dès le prochain démarrage de FXServer, redémarrage après un crash compris',
        };
        const said = parts.map((part) => applies[part]).join('\u202f; ');
        return `Enregistré. ${said.charAt(0).toUpperCase()}${said.slice(1)}.`;
    },
    problems: {
        required: 'Remplissez ce champ.',
        tooLong: 'Trop long\u00a0: 1 024 caractères au plus.',
        notAbsolute:
            'Utilisez un chemin complet, depuis une lettre de lecteur comme C:\\ sous Windows ou depuis / sous Linux.',
        networkPath: 'Utilisez un dossier de cet hôte\u00a0: les chemins réseau ne sont pas pris en charge.',
        devicePath: 'Ceci nomme un périphérique, pas un dossier ni un fichier.',
        controlCharacter: 'Retirez les sauts de ligne, tabulations et autres caractères de contrôle.',
        fxdk: '-fxdk est refusé\u00a0: il démarrerait FXServer pour le kit de développement, hors d’Observer.',
        invalidCfgFile:
            'Utilisez un chemin dans le dossier de données du serveur, avec des lettres, chiffres, points, tirets, soulignés et des / entre les dossiers.',
        optionLike:
            'Commencez par autre chose que - ou +\u00a0: FXServer le lirait comme une option ou une commande à lui.',
        invalidName: 'Utilisez de 1 à 64 lettres, chiffres ou soulignés.',
        forbiddenCharacter:
            'Retirez les guillemets, points-virgules et barres obliques inverses\u00a0: FXServer les lit comme des commandes.',
        quoteOrSemicolon:
            'Retirez les guillemets et points-virgules\u00a0: FXServer les lit comme des commandes.',
        reserved: 'Observer définit celle-ci lui-même, sinon la supervision ne marcherait plus.',
        secret: 'Ceci contient un secret\u00a0: définissez-le dans le cfg, jamais sur la ligne de commande, que n’importe qui sur l’hôte peut lire.',
        duplicate: 'Un argument plus haut définit déjà ce nom.',
        tooMany: '64 arguments supplémentaires au plus.',
        outOfRange: 'Un nombre entier de minutes, de 1 à 60.',
        notInEdition: 'FiveM Enhanced fait tourner OneSync activé, son seul mode.',
    },
});
