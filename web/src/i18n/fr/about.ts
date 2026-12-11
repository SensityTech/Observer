import { section } from '../translation';
import { count, number } from './words';

const UPDATE_BLOCKS = {
    developmentBuild:
        'Cet Observer a été compilé depuis les sources, pas téléchargé depuis une version publiée\u00a0: mettez-le à jour en le recompilant.',
    noReleaseKey:
        'Cet Observer a été compilé sans la clé qui signe les versions publiées\u00a0: il ne peut pas reconnaître une version authentique. Installez la suivante à la main.',
    readOnly:
        'Le compte qui lance Observer ne peut pas écrire à côté de son exécutable\u00a0: il ne peut pas le remplacer. Sous systemd, gardez Observer hors de /usr et de /etc.',
};

export const download = section('download', {
    received: (received, total) => `${received} sur ${total}`,
    rate: (rate) => `${rate}/s`,
    left: (left) => `${left} restants`,
});

export const updates = section('updates', {
    title: 'Mises à jour',
    rail: 'Nouvelle version',
    railBusy: 'Mise à jour',
    checked: (when) => `Vérifié ${when}`,
    neverChecked: 'Pas encore vérifié',
    checking: 'Interrogation de GitHub…',
    check: 'Vérifier maintenant',
    upToDate: (version) => `Observer ${version} est la version la plus récente.`,
    from: (current, next) => `${current} → ${next}`,
    published: (date) => `publiée le ${date}`,
    signed: 'signée',
    unsigned: 'non signée',
    notes: 'Notes de version',
    notesCut: 'Ces notes continuent\u00a0: la version sur GitHub les a toutes.',
    noNotes: 'Cette version n’a pas de notes.',
    onGithub: 'Ouvrir la version sur GitHub',
    when: 'Quand FXServer s’arrête',
    whenWords: {
        now: 'Maintenant',
        scheduledRestart: 'Au prochain redémarrage',
    },
    whenAbout: {
        now: 'FXServer s’arrête avec le préavis habituel à vos ressources, Observer redémarre sur la nouvelle version, puis FXServer redémarre.',
        scheduledRestart: (time) =>
            `Observer vérifie la version maintenant, puis redémarre dessus au prochain redémarrage, ${time}. Vos ressources entendent les avertissements du planning comme d’habitude, et le redémarrage prend quelques secondes de plus.`,
        stopped:
            'FXServer est arrêté\u00a0: Observer redémarre sur la nouvelle version, et FXServer reste arrêté.',
    },
    noRestart:
        'Aucun redémarrage n’est prévu tant que FXServer tourne\u00a0: prévoyez un redémarrage ponctuel sur la page Redémarrages pour prévenir les joueurs.',
    noAsset: 'Cette version n’a pas d’archive pour cette plateforme\u00a0: Observer ne peut pas l’installer.',
    unsignedRelease: 'Cette version ne porte aucune signature\u00a0: Observer ne l’installera pas.',
    install: (version) => `Installer ${version}`,
    confirm: (version) => `Installer Observer ${version}\u202f?`,
    confirmNow:
        'FXServer s’arrête avec le préavis habituel à vos ressources, Observer redémarre sur la nouvelle version, puis FXServer redémarre. Le panel se reconnecte de lui-même.',
    confirmAtRestart: (time) =>
        `Observer télécharge et vérifie la version maintenant, et redémarre dessus au prochain redémarrage, ${time}.`,
    confirmStopped: 'Observer redémarre sur la nouvelle version. FXServer reste arrêté.',
    rollbackNote:
        'Si la nouvelle version ne démarre pas, Observer remet la précédente, avec sa base de données, et la relance.',
    steps: {
        download: 'Téléchargement',
        verify: 'Vérification',
        wait: 'Attente du redémarrage',
        restart: 'Redémarrage',
    },
    stepsLabel: (version) => `Installation de ${version}`,
    progress: 'Progression du téléchargement',
    verifying: 'Vérification de la signature, des sommes de contrôle, et que le nouvel exécutable se lance.',
    waiting: (time) => `Vérifiée. Observer redémarre dessus au prochain redémarrage, ${time}.`,
    waitingUnknown: 'Vérifiée. Observer redémarre dessus au prochain redémarrage.',
    auto: {
        on: 'Les nouvelles versions stables s’installent d’elles-mêmes au prochain redémarrage planifié.',
        off: 'Les nouvelles versions attendent que vous les installiez.',
        change: 'Modifier dans les paramètres',
        began: 'Observer a commencé cette installation de lui-même, en trouvant la version.',
        waiting: (time) =>
            `Vérifiée. Elle s’installe d’elle-même au prochain redémarrage planifié, ${time}. Annulez pour garder cette version\u00a0: Observer vous laisse alors celle-ci.`,
        waitingNone:
            'Vérifiée. Elle s’installe d’elle-même au prochain redémarrage planifié, et aucun n’est prévu tant que FXServer tourne\u00a0: planifiez des redémarrages dans Paramètres › Redémarrages. D’ici là, rien ne change.',
        heldBack: {
            failed: (version) =>
                `Observer n’installe pas ${version} de lui-même\u00a0: son installation a échoué. Installez-la ici, ou attendez une version plus récente.`,
            cancelled: (version) =>
                `Observer n’installe pas ${version} de lui-même\u00a0: son installation a été annulée. Installez-la ici, ou attendez une version plus récente.`,
            rolledBack: (version) =>
                `Observer n’installe pas ${version} de lui-même\u00a0: elle n’a pas démarré. Installez-la ici, ou attendez une version plus récente.`,
            declined: (version) =>
                `Observer n’installe pas ${version} de lui-même\u00a0: vous l’avez refusée. Installez-la ici, ou attendez une version plus récente.`,
        },
    },
    prompt: {
        title: (version) => `Observer ${version} est sorti`,
        intro: (current, version) =>
            `Cet Observer tourne en ${current}. Voici ce que change ${version}, d’après ses notes de version.`,
        byItself: (version, time) =>
            `Observer a vérifié ${version} et l’installe de lui-même au prochain redémarrage planifié, ${time}, comme le veut Paramètres › Mises à jour. Voici ce qu’elle change.`,
        byItselfNone: (version) =>
            `Observer a vérifié ${version} et l’installe de lui-même au prochain redémarrage planifié, comme le veut Paramètres › Mises à jour\u202f; aucun n’est prévu tant que FXServer tourne. Voici ce qu’elle change.`,
        alsoAuto: 'Désormais, installer les nouvelles versions stables d’elles-mêmes',
        later: 'Plus tard',
        decline: 'Pas cette version',
        ok: 'OK',
    },
    restarting: (version) =>
        `Observer redémarre sur ${version}. Le panel se reconnecte et se recharge de lui-même.`,
    cancel: 'Annuler',
    cancelled: 'L’installation a été annulée. Rien n’a changé.',
    failed: (reason) => `L’installation s’est arrêtée\u00a0: ${reason} Rien n’a changé.`,
    retry: 'Réessayer',
    failures: {
        unreachable: 'GitHub est injoignable.',
        httpStatus: (status) => `GitHub a répondu HTTP ${status}.`,
        badLength: 'l’archive n’avait pas la taille que liste GitHub.',
        truncated: 'le téléchargement s’est arrêté avant la fin.',
        tooLarge: 'l’archive dépasse ce qu’Observer accepte.',
        unsigned: 'la version ne porte aucune signature\u00a0: son authenticité ne peut pas être vérifiée.',
        badSignature: 'la version n’est pas signée avec la clé de publication d’Observer.',
        notListed: 'les sommes de contrôle signées de la version ne listent pas son archive.',
        checksumMismatch: 'l’archive n’est pas celle que décrivent ses sommes de contrôle signées.',
        digestMismatch: 'l’archive n’est pas celle que stocke GitHub.',
        damaged: 'l’archive est endommagée, ou contient autre chose qu’Observer.',
        wontRun: 'le nouvel exécutable ne s’est pas lancé, ou a donné une autre version.',
        signature: 'le nouvel exécutable n’est pas signé comme celui-ci.',
        diskSpace: (needed, available) =>
            `Il faut ${needed} d’espace libre pour le téléchargement, et il reste ${available}.`,
        io: 'un fichier n’a pas pu être lu ou écrit\u202f; le journal d’Observer dit lequel.',
        interrupted: 'Observer s’est arrêté pendant l’opération.',
        restartMissed: 'le redémarrage attendu n’est pas venu.',
    },
    checkFailures: {
        unreachable: 'GitHub est injoignable. Observer réessaie dans 6 heures.',
        httpStatus: (status) => `GitHub a répondu HTTP ${status}. Observer réessaie dans 6 heures.`,
        noRelease: 'GitHub ne liste encore aucune version d’Observer.',
        rateLimited: (until) =>
            until === null
                ? 'GitHub autorise 60 vérifications par heure depuis cette adresse, et elles sont épuisées.'
                : `GitHub autorise 60 vérifications par heure depuis cette adresse, et elles sont épuisées jusqu’à ${until}.`,
        malformed: 'La réponse de GitHub n’est pas dans un format que lit Observer.',
    },
    blocked: UPDATE_BLOCKS,
    last: {
        installed: (from, to, at) => `Mis à jour de ${from} à ${to}, ${at}.`,
        rolledBack: (from, to, at) =>
            `${to} n’a pas démarré, ${at}\u00a0: Observer ${from} est revenu, avec sa base de données.`,
    },
    rollbackReasons: {
        failed: 'Elle s’est arrêtée sur une erreur au démarrage\u202f; le journal d’Observer dit pourquoi.',
        crashed: 'Elle s’est terminée au démarrage, avant d’être prête.',
        swap: 'Observer n’a pas pu mettre le nouvel exécutable en place.',
    },
    off: 'Les vérifications de mise à jour sont désactivées\u00a0: Observer ne contacte jamais GitHub.',
    turnOn: 'Les activer dans Paramètres',
    reloading: 'Observer a redémarré\u00a0: chargement du panel de la nouvelle version…',
});

export const about = section('about', {
    title: 'À propos',
    gloss: 'Ce build d’Observer, et les logiciels avec lesquels il est fait.',
    build: 'Ce build',
    version: 'Version',
    commit: 'Commit',
    development: 'Build de développement',
    commitDate: 'Date du commit',
    platform: 'Plateforme',
    profile: 'Profil',
    profiles: { release: 'Release', debug: 'Debug' },
    systems: { windows: 'Windows', linux: 'Linux' },
    thirdParty: 'Logiciels tiers',
    counts: (crates, npm) =>
        `${count(crates, { one: 'crate', other: 'crates' })} · ${count(npm, { one: 'paquet npm', other: 'paquets npm' })}`,
    search: 'Chercher par nom ou licence',
    ecosystems: { crate: 'Crates', npm: 'Paquets npm' },
    name: 'Nom',
    licence: 'Licence',
    noLicence: 'Aucune déclarée',
    licenceText: 'Texte de la licence',
    textOf: (name, version) => `Texte de la licence de ${name} ${version}`,
    repository: 'Dépôt',
    fromSpdx: 'Texte de la liste des licences SPDX\u00a0: le paquet n’en fournit aucun.',
    noMatch: 'Aucun paquet ne correspond à la recherche.',
    missing:
        'Ce build ne contient pas de liste des licences. cargo xtask web et cargo xtask dist l’écrivent.',
    loadFailed: 'La liste des licences n’a pas pu être chargée.',
});

export const docs = section('docs', {
    title: 'Documentation',
    gloss: 'pour les ressources de votre serveur',
    find: 'Chercher un événement ou un export',
    toc: 'Sur cette page',
    contract: 'Le contrat',
    copyLink: (part) => `Copier le lien vers ${part}`,
    linkCopied: 'Lien copié',
    event: 'Événement',
    exports: 'Exports',
    lua: 'Lua',
    copyNamed: (what) => `Copier ${what}`,
    handlerOf: (event) => `le handler de ${event}`,
    codeOf: (part) => `le code de ${part}`,
    lines: (value) => count(value, { one: 'ligne', other: 'lignes' }),
    loading: 'Lecture de la documentation',
    failed: 'La documentation n’a pas pu être lue.',
    server: {
        title: 'Ce serveur',
        startedAt: (when) => `FXServer démarré ${when}`,
        running: 'FXServer tourne',
        stopped: 'FXServer est arrêté',
        contract: 'Contrat',
        version: (version) => `Version ${number(version)}`,
        versionAbout: 'Ce que parle le bridge de cet Observer.',
        bridge: 'Bridge',
        bridgeRunning: 'En marche',
        bridgeStarting: 'Démarrage',
        bridgeName: (name) => [
            'Sous le nom ',
            name,
            ', tiré pour ce démarrage. Le prochain démarrage en tire un autre.',
        ],
        bridgeStopped: 'Arrêté',
        bridgeStoppedAbout: 'Il démarre avec FXServer, sous un nom tiré pour ce démarrage.',
        txadmin: 'Événements de txAdmin',
        on: 'Activés',
        off: 'Désactivés',
        txadminOn: 'Levés juste après les événements d’Observer.',
        txadminOff: 'Seuls les événements d’Observer sont levés.',
        txadminNext: (on) =>
            on
                ? 'Activés dès le prochain démarrage de FXServer.'
                : 'Désactivés dès le prochain démarrage de FXServer.',
        txadminFromNext: 'Dès le prochain démarrage de FXServer.',
        notSet: 'Non défini',
        notSetAbout: 'Les réglages de lancement ne sont pas encore enregistrés.',
        launchSettings: 'Réglages de lancement',
    },
    notes: {
        panel: 'Dans le panel.',
        server: 'Ce serveur.',
        labels: (players) => [
            'En ligne affiche un libellé à la place du nom FiveM, avec une étiquette. La page ',
            players,
            ' trouve les joueurs avec, et chaque profil le garde avec la ressource qui l’a donné.',
        ],
        startChanges: (changes) => [
            changes,
            ' liste chaque ressource que nomme cet événement, et celles qu’il a laissées de côté.',
        ],
        bans: (bans, message) => [
            'Le staff bannit depuis un profil ou la page ',
            bans,
            '. Le ',
            message,
            ' que lisent les joueurs bannis est dans les paramètres.',
        ],
        txadminOn:
            'Les événements de txAdmin sont activés\u00a0: le bridge les lève juste après ceux d’Observer.',
        txadminOff: 'Les événements de txAdmin sont désactivés\u00a0: le bridge ne lève que ceux d’Observer.',
        txadminStopped: (on) =>
            on
                ? 'Les événements de txAdmin sont activés dans les réglages de lancement\u00a0: le bridge les lève dès le prochain démarrage.'
                : 'Les événements de txAdmin sont désactivés dans les réglages de lancement\u00a0: le prochain démarrage ne lève que ceux d’Observer.',
        refusalMessage: 'message de refus',
    },
});
