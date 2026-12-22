import { section } from '../translation';
import { count, number } from './words';

export const app = section('app', {
    name: 'Observer',
    skipToContent: 'Aller au contenu',
    plainHttp: {
        title: 'Connexion non chiffrée.',
        body: 'Les mots de passe et les commandes de la console circulent en clair. Placez Observer derrière un proxy HTTPS ou joignez-le par un VPN.',
    },
});

export const common = section('common', {
    cancel: 'Annuler',
    close: 'Fermer',
    copy: 'Copier',
    copied: 'Copié',
    labelled: (label, value) => `${label}\u00a0: ${value}`,
    copyBlocked: 'La copie est bloquée ici\u00a0: le texte est sélectionné, copiez-le au clavier.',
    copyBlockedValue: (value) => `La copie est bloquée ici. La valeur complète est ${value}.`,
    showPassword: 'Afficher le mot de passe',
    loading: 'Chargement',
    retry: 'Réessayer',
    reload: 'Recharger',
    optional: 'facultatif',
    today: 'Aujourd’hui',
    yesterday: 'Hier',
    todayInline: 'aujourd’hui',
    yesterdayInline: 'hier',
    unsaved: {
        title: 'Quitter sans enregistrer\u202f?',
        body: 'Ce que vous avez changé sur cette page n’est pas enregistré\u00a0: la quitter le perd.',
        stay: 'Rester sur la page',
        leave: 'Quitter sans enregistrer',
    },
});

export const nav = section('nav', {
    label: 'Barre latérale',
    sections: 'Sections',
    open: 'Ouvrir le menu',
    close: 'Fermer le menu',
    overview: 'Vue d’ensemble',
    statistics: 'Statistiques',
    starts: 'Démarrages',
    findings: 'Constats de la console',
    console: 'Console',
    resources: 'Ressources',
    groupPlayers: 'Joueurs',
    groupServer: 'Serveur',
    groupInsights: 'Analyses',
    groupDebug: 'Débogage',
    debugEvents: 'Événements',
    debugBags: 'State bags',
    debugHttp: 'Requêtes HTTP',
    debugThreads: 'Threads',
    debugProfiler: 'Profileur',
    logs: 'Journaux',
    maintenance: 'Maintenance',
    docs: 'Documentation',
    settings: 'Paramètres',
    schedule: 'Redémarrages',
    artifacts: 'Builds FXServer',
    audit: 'Journal d’audit',
    diagnostics: 'Diagnostics',
    players: 'Joueurs',
    map: 'Carte en direct',
    bans: 'Bans',
    entities: 'Entités',
    allowlist: 'Liste blanche',
    recordings: 'Enregistrements',
    waitingCount: (value) => count(value, { one: 'demande en attente', other: 'demandes en attente' }),
    changes: 'Fichiers modifiés',
    tools: 'Outils',
    cfg: 'server.cfg',
    serverSetup: 'Configuration du serveur',
    backups: 'Sauvegardes',
    clothing: 'Vêtements',
    alertCount: (value) => count(value, { one: 'alerte', other: 'alertes' }),
    logAlertCount: (value) =>
        count(value, { one: 'nouvelle alerte des journaux', other: 'nouvelles alertes des journaux' }),
});

export const theme = section('theme', {
    label: 'Thème',
    dark: 'Sombre',
    light: 'Clair',
    switchToDark: 'Passer au thème sombre',
    switchToLight: 'Passer au thème clair',
});

export const language = section('language', {
    current: (name) => `Langue\u00a0: ${name}`,
    menu: 'Langues',
});

export const shell = section('shell', {
    server: 'Serveur de jeu',
    serverUnknown: 'port pas encore connu',
    serverSwitch: 'Serveur',
    serverIdle: (name) => `${name} (arrêté)`,
    port: (port) => `port ${port}`,
    nodeSwitch: 'Nœud',
    thisObserver: 'Cet Observer',
    nodeAway: (name, state) => `${name} (${state})`,
    node: {
        offline: (name) => `${name} est hors ligne.`,
        lastSeen: (when) => `Vu pour la dernière fois le ${when}.`,
        offlineAbout:
            'Ses serveurs s’affichent tels qu’ils étaient alors, et rien ne peut y être fait avant son retour.',
        outdated: (name) => `${name} doit être mis à jour.`,
        outdatedAbout: (version) =>
            version === null
                ? 'Il fait tourner une autre version d’Observer que ce hub\u00a0: rien ne passe avant que l’un des deux soit mis à jour.'
                : `Il fait tourner Observer ${version}, une autre version que ce hub\u00a0: rien ne passe avant que l’un des deux soit mis à jour.`,
        unpaired: (name) => `${name} n’est pas appairé.`,
        unpairedAbout:
            'Rien ne passe avant qu’il soit appairé de nouveau, avec la chaîne que montre Paramètres › Nœuds.',
        featureThere:
            'Sur le serveur d’un nœud, cette fonctionnalité s’active et se désactive dans le panel du nœud lui-même, sous Paramètres › Fonctionnalités.',
    },
});

export const status = section('status', {
    label: 'État du serveur',
    state: 'État',
    edition: 'Édition',
    enhanced: 'Enhanced',
    build: 'Build',
    playerCount: (online, max) => (max === null ? online : `${online} / ${max}`),
    unknown: 'n/d',
    upFor: (uptime) => `démarré il y a ${uptime}`,
    forTime: (lasted) => `depuis ${lasted}`,
    waitingFor: (resources) => `attend ${count(resources, { one: 'ressource', other: 'ressources' })}`,
    resources: (started, of) =>
        of === null
            ? count(started, { one: 'ressource', other: 'ressources' })
            : `${number(started)} sur ${count(of, { one: 'ressource', other: 'ressources' })}`,
    nextRestart: 'Prochain redémarrage',
    none: 'Aucun',
    inTime: (left) => `dans ${left}`,
    probation: 'en période d’essai',
    nextBuild: (build) => `ensuite ${build}`,
    linkLabel: 'Lien en direct',
    link: {
        connecting: 'Connexion',
        live: 'En direct',
        offline: 'Hors ligne',
        refused: 'Rechargement nécessaire',
    },
});

export const online = section('online', {
    label: 'Joueurs en ligne',
    title: 'En ligne',
    slots: (max) => `/ ${max} places`,
    of: (max) => `/ ${max}`,
    count: (players, max) => (max === null ? `${players} connectés` : `${players} places prises sur ${max}`),
    trend: 'Joueurs sur la dernière heure',
    search: 'Chercher un joueur',
    searchHint: 'Nom, ID ou licence',
    sort: 'Trier les joueurs par',
    sorts: { name: 'Nom', id: 'ID', time: 'Durée', ping: 'Ping' },
    hide: 'Masquer la colonne des joueurs',
    show: (players) => `Afficher les joueurs en ligne, ${players}`,
    close: 'Fermer la liste des joueurs',
    empty: 'Personne n’est connecté.',
    noMatch: 'Aucun joueur ne correspond.',
    loading: 'Lecture des joueurs connectés',
    failed: 'Les joueurs connectés n’ont pas pu être lus. Nouvelle lecture dans 10 s.',
    highPing: 'Ping élevé',
    pingUnknown: 'n/d',
    row: (name, id, time, ping) => `${name}, ID ${id}, connecté depuis ${time}, ping ${ping}`,
    joined: (name, ago) => `${name} s’est connecté · il y a ${ago}`,
    someone: (id) => `Joueur ${id}`,
    left: {
        title: 'Viennent de partir',
        count: (players) => `${players} en 30 min`,
        how: {
            quit: (ago) => `parti il y a ${ago}`,
            kick: (ago) => `kické il y a ${ago}`,
            timeout: (ago) => `timeout il y a ${ago}`,
            crash: (ago) => `crash il y a ${ago}`,
            security: (ago) => `déconnecté par sécurité il y a ${ago}`,
            unknown: (ago) => `déconnecté il y a ${ago}, cause inconnue`,
        },
        reason: (how, reason) => `${how} · ${reason}`,
    },
});

export const account = section('account', {
    menu: (username) => `Menu du compte de ${username}`,
    owner: 'Propriétaire',
    permissions: (value) => count(value, { one: 'permission', other: 'permissions' }),
    myAccount: 'Mon compte',
    signOut: 'Se déconnecter',
    about: 'À propos d’Observer',
});

export const palette = section('palette', {
    label: 'Aller à une page, un paramètre ou un joueur',
    placeholder: 'Une page, un paramètre, un événement, un joueur en ligne',
    results: 'Résultats',
    page: 'Page',
    tool: 'Outil',
    doc: (kind) => `Documentation · ${kind}`,
    docKinds: {
        section: 'Section',
        event: 'Événement',
        export: 'Export',
        txadmin: 'Événement de txAdmin',
    },
    setting: (category) => `Paramètre · ${category}`,
    player: (netId) => `Joueur en ligne · #${netId}`,
    none: 'Aucun résultat.',
});
