import type { Feature } from '../../api/generated/Feature';
import type { PlayersFileProblem } from '../../api/generated/PlayersFileProblem';
import { parsePermissions, permissionKeys } from '../../auth/permissions';
import { formatBytes, formatDuration } from '../format';
import { numberParam, stringParam } from '../params';
import { section } from '../translation';
import { backups } from './backups';
import { SPAWN_FAILURES } from './console';
import { count, list, number } from './words';

type Params = Record<string, unknown>;

const PERMISSIONS = {
    dashboardView: {
        name: 'Voir le tableau de bord',
        description: 'L’état du serveur, les statistiques et les graphiques.',
    },
    consoleView: {
        name: 'Voir la console',
        description: 'La sortie de FXServer en direct, qui peut montrer les adresses des joueurs.',
    },
    consoleWrite: {
        name: 'Envoyer des commandes dans la console',
        description:
            'Toute commande que FXServer accepte, qui atteint tout ce que le serveur peut atteindre.',
    },
    serverControl: {
        name: 'Démarrer et arrêter le serveur',
        description:
            'Démarrer, arrêter et redémarrer FXServer, maintenant ou une fois à une heure donnée, et kicker d’un coup tous les connectés.',
    },
    scheduleManage: {
        name: 'Gérer le planning',
        description: 'Ajouter, modifier et retirer des redémarrages planifiés.',
    },
    artifactsView: { name: 'Voir les builds', description: 'Les builds FXServer installés et disponibles.' },
    artifactsManage: {
        name: 'Gérer les builds',
        description:
            'Télécharger, installer et changer de build FXServer, ce qui change ce que fait tourner l’hôte.',
    },
    usersManage: {
        name: 'Gérer les utilisateurs',
        description: 'Créer des comptes et leur accorder les permissions que vous avez vous-même.',
    },
    auditView: {
        name: 'Voir le journal d’audit',
        description: 'Chaque action faite dans Observer, par qui et d’où.',
    },
    settingsView: { name: 'Voir les paramètres', description: 'La configuration d’Observer.' },
    settingsManage: { name: 'Changer les paramètres', description: 'Modifier la configuration d’Observer.' },
    logsDownload: {
        name: 'Télécharger les journaux',
        description: 'Les fichiers journaux d’Observer et de FXServer.',
    },
    diagnosticsView: {
        name: 'Voir les diagnostics',
        description:
            'Les processus que lance FXServer et leurs lignes de commande, ses connexions, les analyses de crashs et de blocages.',
    },
    filesManage: {
        name: 'Gérer l’accès aux fichiers',
        description:
            'Donner aux comptes des groupes Lecture et Assets sur les fichiers du serveur, retirer un accès et terminer des sessions.',
    },
    playersView: {
        name: 'Voir les joueurs',
        description:
            'Qui est connecté, et les noms, la licence, le temps de jeu et les déconnexions de chaque joueur.',
    },
    playerIdentifiersView: {
        name: 'Voir les identifiants des joueurs',
        description:
            'Chaque identifiant qu’un joueur a montré, jetons matériels compris, et les autres licences auxquelles il est lié.',
    },
    dropsView: {
        name: 'Voir les déconnexions',
        description:
            'Taux de déconnexion, catégories, signatures de crash et ressources qui kickent, sans aucun joueur.',
    },
    changesView: {
        name: 'Voir les changements',
        description:
            'Ce que chaque démarrage du serveur a utilisé\u00a0: ressources, versions, fichiers, tailles et qui les a modifiés.',
    },
    changesContent: {
        name: 'Lire les fichiers modifiés',
        description:
            'Les diffs ligne par ligne et les fichiers entiers des ressources du serveur, secrets masqués. Le code du serveur est son bien le plus précieux.',
    },
    backupsView: {
        name: 'Voir les sauvegardes',
        description:
            'Les sauvegardes de la base de données du jeu\u00a0: quand elles ont lieu, où vont leurs copies et ce qu’elles pèsent, sans aucun mot de passe ni clé.',
    },
    backupsRun: {
        name: 'Lancer des sauvegardes',
        description: 'Sauvegarder la base de données du jeu maintenant, ou annuler la sauvegarde en cours.',
    },
    backupsDownload: {
        name: 'Télécharger les sauvegardes',
        description:
            'Une sauvegarde est toute la base de données du jeu\u00a0: chaque joueur, et tous les secrets que les ressources y gardent.',
    },
    bansView: {
        name: 'Voir les bans',
        description:
            'Qui est banni, pourquoi, pour combien de temps et par qui, avec leurs noms et licences.',
    },
    playersBan: {
        name: 'Bannir des joueurs',
        description: 'Tenir un joueur hors du serveur, et le déconnecter s’il est connecté.',
    },
    bansLift: {
        name: 'Lever des bans',
        description: 'Laisser revenir un joueur banni, quel que soit l’auteur du ban.',
    },
    playersMap: {
        name: 'Voir la carte en direct',
        description:
            'Où se tient chaque joueur connecté, tel que le serveur le voit, quelques fois par minute.',
    },
    resourcesControl: {
        name: 'Démarrer et arrêter des ressources',
        description:
            'Démarrer, arrêter et redémarrer une ressource du serveur en marche, et faire relire à FXServer ses dossiers de ressources.',
    },
    entitiesView: {
        name: 'Voir les entités',
        description:
            'Les véhicules, peds et objets du serveur\u00a0: leur modèle, la ressource qui les a créés et où ils se trouvent. Voir à qui l’un appartient demande aussi Voir la carte en direct.',
    },
    entitiesDelete: {
        name: 'Supprimer des entités',
        description:
            'Supprimer des véhicules, peds et objets du jeu, jusqu’à cent à la fois. Les joueurs à proximité les voient disparaître.',
    },
    playersKick: {
        name: 'Kicker des joueurs',
        description: 'Déconnecter un joueur, qui lit le message de kick et peut se reconnecter.',
    },
    playersAnnounce: {
        name: 'Envoyer des annonces',
        description: 'Écrire à chaque joueur connecté, par ce qu’affichent les ressources du serveur.',
    },
    playersMessage: {
        name: 'Écrire aux joueurs',
        description: 'Écrire à un joueur connecté, par ce qu’affichent les ressources du serveur.',
    },
    bansEdit: {
        name: 'Modifier des bans',
        description:
            'Changer la raison ou la fin d’un ban actif, quel que soit son auteur. Un ban raccourci laisse son joueur revenir plus tôt.',
    },
    allowlistManage: {
        name: 'Gérer la liste blanche',
        description:
            'Approuver ou refuser les joueurs qui demandent à entrer, approuver une licence avant une première visite, et retirer une approbation.',
    },
    logsView: {
        name: 'Lire les canaux de journaux',
        description:
            'Ce que les ressources du serveur écrivent dans leurs canaux, et ceux d’Observer\u00a0: connexions, bans, kicks, messages, démarrages et crashs du serveur.',
    },
    logsPrivate: {
        name: 'Lire les canaux privés',
        description:
            'Les canaux que le propriétaire garde privés et les lignes qu’une ressource marque privées, dont les commandes de la console et les actions du staff.',
    },
    clothingView: {
        name: 'Voir les vêtements',
        description:
            'Les projets de vêtements, leurs vêtements, versions et constats, et où en est chaque déploiement.',
    },
    clothingManage: {
        name: 'Gérer les vêtements',
        description:
            'Créer et reprendre des projets de vêtements, importer et modifier des vêtements, annuler, restaurer une version ou la corbeille. Chaque changement se met en place au prochain démarrage.',
    },
    clothingDeploy: {
        name: 'Déployer les vêtements',
        description: 'Remettre la ressource d’avant le dernier déploiement, au prochain démarrage.',
    },
    backupsRestore: {
        name: 'Restaurer les sauvegardes',
        description:
            'Remettre une sauvegarde sur la base de données du jeu, FXServer arrêté\u00a0: chaque joueur revient à ce moment-là.',
    },
    logsExport: {
        name: 'Exporter les canaux de journaux',
        description:
            'Télécharger les lignes qu’affiche un filtre de la page Journaux, des canaux que le compte lit, en CSV ou en JSON Lines. Chaque export est dans le journal d’audit.',
    },
    playersWatch: {
        name: 'Regarder la vue d’un joueur',
        description:
            'Voir en direct ce qu’un joueur connecté voit dans son jeu, et qui d’autre regarde. Le joueur n’est pas averti.',
    },
    crashNotesWrite: {
        name: 'Écrire les explications des crashs',
        description:
            'Écrire et modifier ce que signifie un crash, noter ce qui a été trouvé sur le crash d’un joueur, et importer ou exporter le fichier d’explications partagé avec d’autres serveurs.',
    },
    recordingsView: {
        name: 'Regarder les enregistrements des morts',
        description:
            'Lire ce que les joueurs marqués ont vu dans les minutes avant une mort à laquelle ils ont pris part, et voir qui est marqué. Chaque enregistrement lu est dans le journal d’audit.',
    },
    recordingsManage: {
        name: 'Gérer les enregistrements des morts',
        description:
            'Marquer et démarquer les joueurs dont le jeu garde ses dernières minutes, mettre un enregistrement à l’abri de la rétention, et en supprimer un. Le joueur n’est pas averti.',
    },
};

const isPermissionKey = (key: string): key is keyof typeof PERMISSIONS => Object.hasOwn(PERMISSIONS, key);

const permissionNames = (hex: string) =>
    list(
        permissionKeys(parsePermissions(hex)).map((key) =>
            Object.hasOwn(PERMISSIONS, key) ? PERMISSIONS[key as keyof typeof PERMISSIONS].name : key,
        ),
    );

const FEATURES: Partial<Record<Feature, string>> = {
    sftp: 'L’accès aux fichiers en SFTP',
    changes: 'Les fichiers modifiés',
    tools: 'Les outils serveur',
    diagnostics: 'Les diagnostics',
    metrics: 'Les statistiques',
    players: 'Les joueurs',
    drops: 'Les déconnexions',
    updates: 'Les mises à jour',
    debug: 'Le débogage',
    entities: 'Les entités',
    logs: 'Les canaux de journaux',
    clothing: 'Les vêtements',
    views: 'Les vues des joueurs',
    restore: 'Les restaurations de la base',
    crashKnowledge: 'Les explications des crashs',
    servers: 'Plusieurs serveurs',
    recordings: 'Les enregistrements des morts',
};

const featureName = (key: string) =>
    (Object.hasOwn(FEATURES, key) ? FEATURES[key as Feature] : undefined) ?? 'Cette partie d’Observer';

const UPDATE_BLOCKS: Record<string, string> = {
    developmentBuild:
        'Cet Observer a été compilé depuis les sources, pas téléchargé depuis une version publiée\u00a0: mettez-le à jour en le recompilant.',
    noReleaseKey:
        'Cet Observer a été compilé sans la clé qui signe les versions publiées\u00a0: il ne peut pas reconnaître une version authentique. Installez la suivante à la main.',
    readOnly:
        'Le compte qui lance Observer ne peut pas écrire à côté de son exécutable\u00a0: il ne peut pas le remplacer. Sous systemd, gardez Observer hors de /usr et de /etc.',
};

const COMMAND_REFUSALS: Record<string, string> = {
    empty: 'Tapez d’abord une commande.',
    tooLong: 'Cette commande est trop longue\u00a0: 1 024 octets au plus.',
    controlCharacter: 'Retirez les caractères de contrôle de la commande.',
    reserved: 'observer_cmd est réservée à Observer\u00a0: aucun compte ne peut l’envoyer.',
};

const PLAYERS_FILE_PROBLEMS: Partial<Record<PlayersFileProblem, string>> = {
    missing: 'Rien ne se trouve à ce chemin sur l’hôte.',
    notAFile: 'Ce n’est pas un fichier ordinaire\u00a0: un dossier, un lien ou un périphérique.',
    tooLarge: 'Ce fichier dépasse 512 Mo, plus que ce que contient une base des joueurs.',
    unreadable: 'Observer ne peut pas lire ce fichier\u00a0: vérifiez ses permissions.',
    notPlayersDatabase: 'Ce fichier n’est pas la base des joueurs de txAdmin.',
    unsupportedVersion:
        'txAdmin a écrit ce fichier dans un format qu’Observer ne lit pas. Ouvrez-le une fois avec un txAdmin à jour, puis importez-le de nouveau.',
    notLocal:
        'Donnez le chemin complet d’un fichier sur cet hôte, pas un partage réseau ni un chemin relatif.',
};

const licenceOrNote = (params: Params) =>
    stringParam(params, 'field') === 'note'
        ? typeof params.maxNote === 'number'
            ? `Écrivez une note de ${number(params.maxNote)} caractères au plus.`
            : 'Cette note est trop longue.'
        : 'Ce n’est pas une licence\u00a0: donnez license: et ses 40 chiffres hexadécimaux, ou les 40 chiffres seuls.';

const wait = (params: Params) => formatDuration('fr', numberParam(params, 'retryAfter'));

export const permissions = section('permissions', PERMISSIONS);

export const permissionAreas = section('permissionAreas', {
    dashboard: 'Tableau de bord',
    console: 'Console',
    server: 'Serveur',
    schedule: 'Redémarrages',
    artifacts: 'Builds FXServer',
    users: 'Utilisateurs',
    audit: 'Journal d’audit',
    settings: 'Paramètres',
    logs: 'Journaux',
    diagnostics: 'Diagnostics',
    files: 'Fichiers',
    players: 'Joueurs',
    drops: 'Déconnexions',
    changes: 'Fichiers modifiés',
    backups: 'Sauvegardes',
    entities: 'Entités',
    clothing: 'Vêtements',
});

export const danger = section('danger', {
    sensitive: 'Sensible',
    critical: 'Critique',
});

export const validation = section('validation', {
    required: 'Remplissez ce champ.',
    passwords_differ: 'Les deux mots de passe diffèrent.',
});

export const errors = section('errors', {
    unauthenticated: 'Votre session est terminée. Reconnectez-vous.',
    invalid_credentials: 'Nom d’utilisateur ou mot de passe incorrect.',
    temporary_password_expired:
        'Ce mot de passe temporaire a expiré. Demandez-en un nouveau à qui gère les utilisateurs.',
    too_many_attempts: (params) => `Trop de tentatives. Réessayez dans ${wait(params)}.`,
    busy: (params) =>
        `Observer est occupé à vérifier d’autres mots de passe. Réessayez dans ${wait(params)}.`,
    too_many_sockets:
        'Trop d’onglets du panel sont ouverts dans ce navigateur. Fermez-en quelques-uns, puis rechargez celui-ci.',
    password_change_required: 'Choisissez un nouveau mot de passe avant de continuer.',
    reauth_required: 'Cette action demande de nouveau votre mot de passe.',
    wrong_password: 'Mot de passe incorrect.',
    forbidden: (params) => {
        const key = stringParam(params, 'permission');
        return isPermissionKey(key)
            ? `Votre compte n’a pas la permission que cela demande\u00a0: ${PERMISSIONS[key].name}.`
            : 'Votre compte n’a pas la permission que cela demande.';
    },
    owner_only: 'Seul le propriétaire peut faire cela.',
    self_edit: 'Votre propre compte se modifie depuis Mon compte, pas d’ici.',
    owner_protected: 'Personne d’autre ne peut modifier le compte propriétaire.',
    escalation: (params) =>
        `Vous ne pouvez accorder que les permissions que vous avez vous-même, pas ${permissionNames(stringParam(params, 'permissions'))}.`,
    limited_observer_permissions: (params) =>
        `Des permissions limitées à certains serveurs ne peuvent pas inclure ${permissionNames(stringParam(params, 'permissions'))} : elles sont à Observer lui-même, pas à un serveur.`,
    hierarchy: 'Vous ne pouvez faire cela qu’aux comptes dont vous avez toutes les permissions.',
    conflict: 'Ce compte a changé depuis que vous l’avez ouvert. Revérifiez-le, puis réessayez.',
    not_found: 'Ceci n’existe plus. Quelqu’un l’a peut-être supprimé.',
    name_taken: 'Ce nom d’utilisateur est déjà pris.',
    invalid_username: 'Utilisez de 3 à 32 lettres, chiffres, points, tirets ou soulignés.',
    password_too_short: (params) => `Utilisez au moins ${number(numberParam(params, 'min'))} caractères.`,
    password_too_long: (params) =>
        `Ce mot de passe est trop long\u00a0: ${number(numberParam(params, 'max'))} octets au plus.`,
    password_unchanged: 'Choisissez un mot de passe différent de l’actuel.',
    unknown_permissions: 'Cet Observer ne connaît pas certaines de ces permissions. Rechargez la page.',
    invalid_role_name: 'Utilisez de 1 à 32 caractères, sans espace au début ni à la fin.',
    unknown_roles: 'Certains de ces rôles n’existent plus. Rechargez la page.',
    discord_not_configured: 'La connexion avec Discord n’est pas configurée.',
    invalid_discord_settings: (params) => {
        switch (stringParam(params, 'field')) {
            case 'clientId':
                return 'L’ID de l’application est un nombre de 20 chiffres au plus.';
            case 'guildId':
                return 'L’ID du serveur est un nombre de 20 chiffres au plus.';
            case 'panelAddress':
                return 'Donnez l’adresse du panel en https:// avec un nom listé dans observer.toml, ou en http:// sur cet hôte.';
            case 'clientSecret':
                return 'Collez le client secret, tel que Discord l’affiche.';
            case 'botToken':
                return 'Collez le jeton du bot, tel que Discord l’affiche.';
            default:
                return 'Vérifiez les réglages Discord.';
        }
    },
    discord_unavailable: (params) => {
        switch (stringParam(params, 'reason')) {
            case 'clientSecret':
                return 'Discord a refusé l’ID ou le client secret de l’application.';
            case 'botToken':
                return 'Discord a refusé le jeton du bot.';
            case 'guild':
                return 'Le bot ne voit pas le serveur Discord\u00a0: ajoutez-le au serveur, ou vérifiez l’ID du serveur.';
            case 'rateLimited':
                return 'Discord a demandé à Observer de ralentir. Réessayez dans un instant.';
            case 'unreachable':
                return 'Discord est injoignable. Réessayez dans un instant.';
            default:
                return 'Discord n’a pas répondu comme prévu. Réessayez dans un instant.';
        }
    },
    livekit_not_configured:
        'Les vues des joueurs ont besoin d’un serveur LiveKit. Le propriétaire le configure dans Réglages › LiveKit.',
    invalid_livekit_settings: (params) => {
        switch (stringParam(params, 'field')) {
            case 'url':
                return 'Donnez l’adresse du serveur en wss:// avec son nom, ou en ws:// sur cet hôte ou votre réseau.';
            case 'apiKey':
                return 'Collez la clé de l’API, telle que LiveKit l’affiche.';
            case 'apiSecret':
                return 'Collez le secret de l’API, tel que LiveKit l’affiche.';
            default:
                return 'Vérifiez les réglages LiveKit.';
        }
    },
    livekit_unavailable: (params) => {
        switch (stringParam(params, 'reason')) {
            case 'refused':
                return 'Le serveur LiveKit a refusé la clé ou le secret de l’API.';
            case 'unreachable':
                return 'Le serveur LiveKit est injoignable depuis l’hôte d’Observer. Vérifiez son adresse.';
            default:
                return 'Le serveur LiveKit n’a pas répondu comme prévu. Vérifiez son adresse.';
        }
    },
    discord_flow_expired:
        'Cette connexion Discord a expiré ou a été commencée dans un autre navigateur. Recommencez.',
    discord_cancelled: 'La connexion a été annulée sur Discord.',
    discord_no_role: 'Vos rôles Discord ne donnent pas accès à ce panel.',
    discord_wrong_address: (params) =>
        `La connexion Discord fonctionne à l’adresse propre du panel\u00a0: ${stringParam(params, 'address')}.`,
    discord_account: 'Ce compte se connecte avec Discord et n’a pas de mot de passe ici.',
    two_factor_required: 'Saisissez le code de votre application d’authentification.',
    invalid_two_factor_code:
        'Ce code n’est pas le bon, ou a déjà servi. Saisissez le code que votre application affiche maintenant, ou un code de secours inutilisé.',
    two_factor_setup_required: 'Configurez la double authentification avant de continuer.',
    two_factor_already_enabled: 'La double authentification est déjà activée pour votre compte.',
    two_factor_not_enabled: 'La double authentification n’est pas activée pour votre compte.',
    two_factor_enforced:
        'Le propriétaire du serveur exige la double authentification de chaque compte à mot de passe : elle reste activée.',
    discord_other_account: 'Ce compte Discord n’est pas celui auquel ce compte appartient.',
    discord_two_factor_required:
        'Le propriétaire du serveur exige la double authentification. Activez-la pour votre compte Discord, dans les réglages de Discord, puis reconnectez-vous avec Discord.',
    invalid_discord_links: 'Certains de ces éléments ne sont pas des ID de rôle Discord.',
    invalid_launch_settings: 'Certains réglages sont à corriger. Chacun dit pourquoi sous son champ.',
    launch_not_configured:
        'FXServer n’a pas encore de réglages de lancement. Le propriétaire les enregistre dans la configuration du serveur.',
    launch_failed: (params) => {
        const reason = stringParam(params, 'reason');
        return Object.hasOwn(SPAWN_FAILURES, reason)
            ? `FXServer n’a pas pu démarrer\u00a0: ${(SPAWN_FAILURES as Partial<Record<string, string>>)[reason] ?? reason}`
            : 'FXServer n’a pas pu démarrer. La console dit pourquoi.';
    },
    server_running: 'FXServer tourne déjà.',
    server_not_running: 'FXServer ne tourne pas.',
    server_stopping: 'FXServer s’arrête. Redémarrez-le une fois qu’il est arrêté.',
    server_not_starting: 'FXServer n’est plus en cours de démarrage.',
    stop_not_held: 'Plus aucune ressource ne retient l’arrêt.',
    cfg_not_editable: 'Le cfg ne se modifie pas depuis le panel.',
    cfg_changed: 'Le cfg a changé sur le disque depuis sa lecture.',
    invalid_licence_key:
        'Ce n’est pas une clé que donne Cfx.re. Copiez-la en entier depuis le portail\u00a0: elle commence par cfxk_.',
    invalid_cfg_text: (params) => {
        const reason = stringParam(params, 'reason');
        if (reason === 'unknownMark') {
            return 'Le texte contient un repère qui ne correspond à aucun secret du fichier. Seuls les repères venus avec le fichier, écrits <<secret-1>>, sont remis.';
        }
        return reason === 'tooLarge'
            ? 'Le texte dépasse 512 Kio.'
            : 'Le texte contient un caractère qu’aucun cfg ne peut contenir.';
    },
    cfg_version_not_found: 'Cette version n’est plus gardée.',
    shutting_down: 'Observer s’arrête, et FXServer avec lui.',
    command_refused: (params) =>
        COMMAND_REFUSALS[stringParam(params, 'reason')] ?? 'Cette commande n’a pas été envoyée à FXServer.',
    too_many_commands: (params) => `Trop de commandes. Envoyez la suivante dans ${wait(params)}.`,
    already_set_up: 'Observer est déjà configuré. Connectez-vous plutôt.',
    invalid_setup_token:
        'Ce lien de configuration a expiré ou a déjà servi. Lancez observer setup-link sur l’hôte pour en avoir un nouveau.',
    origin_mismatch: 'Observer a refusé une requête venant d’une autre adresse. Rechargez la page.',
    unknown_host:
        'Observer ne répond pas à ce nom. Ouvrez-le par son adresse, ou ajoutez le nom à http.hosts dans observer.toml.',
    json_required: 'Observer a refusé une requête mal formée. Rechargez la page.',
    invalid_request: 'Observer a refusé une requête mal formée. Rechargez la page.',
    internal: 'Observer a rencontré une erreur interne. Son journal donne les détails.',
    invalid_schedule: 'Certains réglages sont à corriger. Chacun dit pourquoi à côté de son champ.',
    nothing_to_skip: 'Le planning n’a aucun redémarrage à venir à sauter.',
    already_skipped:
        'Un redémarrage du planning est déjà sauté\u00a0: rétablissez-le d’abord, un seul peut être sauté à la fois.',
    nothing_to_restore: 'Aucun redémarrage sauté n’est encore à venir.',
    nothing_to_delay:
        'Seul un redémarrage du planning peut être décalé, et le prochain est un redémarrage ponctuel.',
    delay_too_long: (params) => {
        const minutes = numberParam(params, 'maxMinutes');
        return minutes > 0
            ? `Il peut être décalé de ${formatDuration('fr', minutes * 60)} au plus\u00a0: pas plus de 12 heures après son heure, et avant le suivant.`
            : 'Il ne peut pas être décalé davantage\u00a0: pas plus de 12 heures après son heure, et avant le suivant.';
    },
    no_one_off: 'Aucun redémarrage ponctuel n’est prévu.',
    one_off_too_late: (params) => {
        const minutes = numberParam(params, 'maxMinutes');
        return minutes > 0
            ? `Un redémarrage à la place du prochain doit arriver avant celui d’après\u00a0: dans ${formatDuration('fr', minutes * 60)} au plus.`
            : 'Un redémarrage à la place du prochain doit arriver avant celui d’après, qui est trop proche.';
    },
    job_running: 'Une installation ou un import est déjà en cours. Attendez la fin, ou annulez-le.',
    no_job: 'Aucune installation ni aucun import n’est en cours.',
    job_committing: 'Le build est en cours d’installation\u00a0: il ne peut plus être annulé.',
    catalog_unavailable:
        'Cfx.re est injoignable ou a répondu par une erreur, et Observer n’a pas de liste des builds de moins d’un jour. Réessayez plus tard.',
    catalog_unreadable:
        'Cfx.re a changé les pages d’où Observer lit ses builds, et cette version d’Observer ne sait pas les lire. Importez un dossier à vous en attendant.',
    build_not_listed: 'Cfx.re ne liste pas ce build, même après actualisation.',
    not_downloadable: (params) =>
        stringParam(params, 'reason') === 'noArchive'
            ? 'Cfx.re n’a pas d’archive de ce build pour ce système.'
            : stringParam(params, 'reason') === 'packed'
              ? 'Cfx.re ne propose ce build qu’en 7z, qu’Observer n’installe que depuis son archive des builds. Gardez-le d’abord dans l’archive.'
              : 'Ce build ne peut pas être téléchargé\u00a0: seule la politique de support le nomme.',
    already_installed: 'Ce build est déjà installé.',
    end_of_life:
        'Ce build est en fin de vie\u00a0: les joueurs ne peuvent pas rejoindre un serveur qui tourne dessus. Autorisez-le pour continuer quand même.',
    build_not_installed: 'Ce build n’est pas installé. Rechargez la page.',
    build_broken: (params) =>
        params.reason === 'archiveChanged'
            ? 'Ce build provient d’une autre archive que celle installée la première fois pour lui\u00a0: il n’est pas considéré comme sûr.'
            : 'Ce build est cassé\u00a0: supprimez-le, puis réinstallez-le.',
    kvp_rollback: (params) =>
        `Le build ${String(numberParam(params, 'highestRun'))} a tourné ici\u00a0: descendre sous le build 6449 peut supprimer les données KVP du serveur. Tapez 6449 pour confirmer.`,
    no_scheduled_restart:
        'Aucun redémarrage planifié à venir\u00a0: appliquez plutôt le build au prochain démarrage.',
    already_selected: 'Ce build démarre déjà ensuite.',
    no_pending: 'Aucun build n’attend le prochain redémarrage planifié.',
    build_protected: 'Ce build est utilisé\u00a0: il ne peut pas être supprimé.',
    build_in_use: 'Un processus tourne encore depuis ce build. Arrêtez-le, puis supprimez le build.',
    invalid_artifact_settings: 'Certains réglages sont à corriger. Chacun dit pourquoi à côté de son champ.',
    archived_build_not_found: 'L’archive des builds ne garde plus ce build. Rechargez la page.',
    already_kept: 'L’archive des builds garde déjà ce build.',
    archive_busy: 'L’archive des builds est en train de garder ce build. Attendez qu’elle ait fini.',
    archived_build_protected: (params) => {
        const reasons = Array.isArray(params.reasons) ? params.reasons : [];
        if (reasons.includes('pinned')) return 'Ce build est épinglé. Désépinglez-le d’abord.';
        if (reasons.includes('installing'))
            return 'Un serveur installe ce build depuis l’archive en ce moment.';
        return 'Cfx.re ne propose plus ce build : cette copie est la dernière. Confirmez pour la retirer pour de bon.';
    },
    invalid_archive_settings: 'Certains réglages sont à corriger. Chacun dit pourquoi à côté de son champ.',
    invalid_import_folder:
        'Ce dossier ne peut pas contenir un build que FXServer fait tourner\u00a0: le champ dit pourquoi.',
    no_build_selected:
        'Aucun build n’est encore sélectionné. Installez-en ou importez-en un sur la page Builds FXServer.',
    crash_not_found: 'Ce crash n’est plus enregistré.',
    crash_file_not_found: 'Ce fichier n’est plus sur l’hôte.',
    crash_file_too_large: (params) =>
        `Ce fichier dépasse ${formatBytes('fr', numberParam(params, 'maxBytes'))}\u00a0: il reste sur l’hôte, dans le dossier de données d’Observer.`,
    setup_blocked: (params) => {
        if (typeof params.folder === 'string') {
            return 'Le dossier serveur ne passe plus sa vérification\u00a0: rien n’a été enregistré. La vérification ci-dessous dit pourquoi.';
        }
        if (typeof params.cfg === 'string') {
            return 'Le cfg ne peut plus être lu\u00a0: rien n’a été enregistré. La vérification ci-dessous dit pourquoi.';
        }
        return Array.isArray(params.findings)
            ? 'Le cfg empêche désormais FXServer de démarrer sous Observer\u00a0: rien n’a été enregistré. La vérification ci-dessous dit ce qui bloque.'
            : 'Le dossier serveur ou son cfg empêche FXServer de démarrer sous Observer. Revérifiez-les, corrigez ce qui bloque, puis enregistrez.';
    },
    invalid_rule: (params) =>
        typeof params.index === 'number'
            ? `La règle ${params.index + 1} est à corriger\u00a0: vérifiez son champ ${String(params.field ?? '')}.`
            : 'Une règle est à corriger.',
    invalid_public_key: (params) => {
        if (params.reason === 'certificate') {
            return 'Les certificats ne sont pas acceptés\u00a0: collez la clé publique elle-même.';
        }
        if (params.reason === 'algorithm') {
            return 'Seules les clés Ed25519 et ECDSA (P-256, P-384) sont acceptées. Créez-en une avec ssh-keygen -t ed25519.';
        }
        return 'Ce n’est pas une ligne de clé publique OpenSSH. Collez la ligne entière du fichier .pub.';
    },
    key_in_use: 'Cette clé est déjà enregistrée.',
    invalid_access: (params) =>
        params.field === 'name'
            ? 'Un nom de pipeline fait de 1 à 32 lettres minuscules, chiffres et tirets.'
            : params.field === 'networks'
              ? 'Chaque réseau est une adresse ou un bloc comme 192.0.2.0/24.'
              : params.field === 'rate'
                ? 'Un débit vaut au moins 1 octet par seconde, ou aucun.'
                : params.field === 'budget'
                  ? 'Un budget quotidien vaut au moins 1 octet, ou aucun.'
                  : 'Une clé de pipeline dure de 1 à 365 jours.',
    invalid_file_settings: (params) =>
        params.field === 'maxRate'
            ? 'Le débit partagé des envois vaut au moins 1 octet par seconde et 10 Go/s au plus, ou aucun.'
            : params.field === 'maxPending'
              ? `Connexions pas encore identifiées : de 1 à ${String(params.max)}.`
              : `Par réseau : de 1 à ${String(params.max)}, pas plus qu’en tout.`,
    too_many_keys: (params) =>
        typeof params.max === 'number' ? `Un accès a ${params.max} clés au plus.` : 'Trop de clés.',
    player_not_found: 'Ce joueur n’est plus enregistré\u00a0: il a été oublié, ou son profil a expiré.',
    address_search:
        'Une recherche ne prend jamais une adresse. Cherchez par nom, par licence ou par un autre identifiant.',
    invalid_search:
        'Ce qui suit ce préfixe n’est pas un identifiant valide de ce type. Vérifiez-le, ou cherchez par nom.',
    ban_not_found: 'Aucun ban n’a cet ID.',
    ban_not_active: 'Ce ban est déjà terminé ou levé.',
    invalid_ban: (params) => {
        const field = stringParam(params, 'field');
        return field === 'reason'
            ? 'Donnez une raison de 200 caractères au plus\u00a0: le joueur la lit.'
            : field === 'minutes'
              ? 'Un ban dure d’une minute à dix ans, ou pour toujours.'
              : 'Donnez au moins un identifiant valide, 64 au plus. Les adresses ne sont jamais bannies.';
    },
    invalid_map_image: (params) => {
        const problem = stringParam(params, 'problem');
        return problem === 'missing'
            ? 'Rien ne se trouve à ce chemin sur l’hôte.'
            : problem === 'tooLarge'
              ? 'Cette image dépasse 64 Mo, ou 16 384 px de côté.'
              : problem === 'notLocal'
                ? 'Donnez le chemin complet d’un fichier sur cet hôte, pas un partage réseau ni un chemin relatif.'
                : problem === 'unreadable'
                  ? 'Observer ne peut pas lire ce fichier\u00a0: vérifiez ses permissions.'
                  : 'Ce fichier n’est pas une image PNG, JPEG ou WebP.';
    },
    no_map_image: 'Aucune image de carte n’est définie.',
    invalid_map_settings:
        'Certains réglages sont hors limites\u00a0: les seuils doivent être dans l’ordre, la cadence de 1, 2 ou 5 secondes, et les bords doivent délimiter une zone.',
    entities_not_listed:
        'Le serveur n’a pas encore listé ses entités\u00a0: attendez la liste, puis réessayez. Rien n’a été supprimé.',
    entities_changed:
        'Le serveur a redémarré depuis la lecture de cette liste\u00a0: ses net ID désignent maintenant d’autres entités. Rien n’a été supprimé.',
    entities_out_of_date:
        'Cette liste est périmée\u00a0: le serveur a cessé de répondre. Rien n’a été supprimé.',
    entities_deleting: 'Une autre suppression est encore en cours\u00a0: réessayez dans quelques secondes.',
    too_many_entities: (params) =>
        typeof params.max === 'number'
            ? `Une suppression prend ${number(params.max)} entités au plus.`
            : 'Une suppression ne peut pas prendre autant d’entités.',
    invalid_entities_settings: 'Le serveur liste ses entités toutes les 5, 10, 15, 30 ou 60 secondes.',
    invalid_log_query:
        'Un canal est en lettres minuscules, chiffres, - et _, un joueur est une licence, et une recherche fait 200 caractères au plus.',
    invalid_logs_settings:
        'Les lignes sont gardées de 3 jours à 2 ans, seuls les canaux des ressources peuvent être rendus privés, un canal nomme des rôles qui existent, et une règle d’alerte a un nom et se limite à un canal, des mots ou un niveau.',
    invalid_bans_settings: (params) =>
        typeof params.maxMessage === 'number' &&
        typeof params.maxTokens === 'number' &&
        typeof params.maxTemplates === 'number'
            ? `Écrivez un message de refus de ${number(params.maxMessage)} caractères au plus, demandez de 0 à ${number(params.maxTokens)} jetons, et tenez-vous à ${number(params.maxTemplates)} modèles, chacun avec une raison et une durée qu’un ban peut prendre.`
            : 'Ces réglages sont hors limites.',
    player_not_connected: 'Ce joueur n’est plus connecté.',
    invalid_kick: (params) =>
        typeof params.max === 'number'
            ? `Donnez une raison de ${number(params.max)} caractères au plus\u00a0: le joueur la lit.`
            : 'Donnez une raison\u00a0: le joueur la lit.',
    invalid_kick_settings: (params) =>
        typeof params.maxMessage === 'number'
            ? `Écrivez un message de kick de ${number(params.maxMessage)} caractères au plus.`
            : 'Écrivez un message de kick.',
    invalid_message: (params) =>
        typeof params.max === 'number'
            ? `Écrivez un texte de ${number(params.max)} caractères au plus.`
            : 'Écrivez un texte.',
    allowlist_request_not_found: 'Aucune demande n’attend sous cet ID\u00a0: quelqu’un y a déjà répondu.',
    approval_not_found: 'Cette approbation n’existe plus\u00a0: quelqu’un l’a déjà retirée.',
    already_approved: 'Cette licence est déjà approuvée.',
    invalid_approval: licenceOrNote,
    invalid_allowlist_settings: (params) =>
        typeof params.maxMessage === 'number'
            ? `Écrivez un message de refus de ${number(params.maxMessage)} caractères au plus.`
            : 'Écrivez un message de refus.',
    pass_not_found: 'Ce joueur n’est déjà plus sur la liste de maintenance.',
    pass_exists: 'Cette licence est déjà sur la liste de maintenance.',
    invalid_pass: licenceOrNote,
    too_many_passes: (params) =>
        typeof params.max === 'number'
            ? `La liste de maintenance contient ${number(params.max)} joueurs au plus\u00a0: retirez-en un d’abord.`
            : 'La liste de maintenance est pleine\u00a0: retirez d’abord un joueur.',
    invalid_maintenance_settings: (params) =>
        typeof params.maxMessage === 'number' && typeof params.maxName === 'number'
            ? `Écrivez un message de maintenance de ${number(params.maxMessage)} caractères au plus, et un nom pour la liste des serveurs de ${number(params.maxName)} au plus.`
            : 'Écrivez un message de maintenance, et un nom plus court pour la liste des serveurs.',
    invalid_players_settings:
        'Certaines durées de conservation sont hors limites. Chacune donne ses limites sous son champ.',
    invalid_players_file: (params) =>
        PLAYERS_FILE_PROBLEMS[stringParam(params, 'problem') as PlayersFileProblem] ??
        'Ce fichier ne peut pas être importé comme base des joueurs de txAdmin.',
    invalid_drops_settings: (params) =>
        typeof params.min === 'number' && typeof params.max === 'number'
            ? `Gardez les sessions entre ${params.min} et ${params.max} jours.`
            : 'Cette durée de conservation est hors limites.',
    changes_unavailable:
        'L’historique des changements ne peut pas être lu pour l’instant. Réessayez dans un instant.',
    start_not_found: 'Ce démarrage n’est plus dans l’historique.',
    content_hidden: 'Le contenu de ce fichier n’est jamais montré.',
    content_not_kept: 'Le contenu de cette version n’est plus gardé.',
    diff_too_large: (params) =>
        typeof params.lines === 'number'
            ? `Ce fichier a changé sur ${count(params.lines, { one: 'ligne', other: 'lignes' })}, plus qu’un diff n’en montre.`
            : 'Ce fichier a changé sur plus de lignes qu’un diff n’en montre.',
    check_running: 'Une vérification des fichiers est déjà en cours. Attendez la fin.',
    check_too_soon: (params) => `Les fichiers ont été vérifiés à l’instant. Réessayez dans ${wait(params)}.`,
    invalid_glob: (params) =>
        typeof params.index === 'number'
            ? `Le motif ${params.index + 1} est inutilisable\u00a0: utilisez * et\u202f? comme jokers, / entre les dossiers, et ni .. ni lettre de lecteur.`
            : 'Un motif est inutilisable.',
    plan_changed:
        'Les doublons ont changé depuis ce rapport\u00a0: rien n’a été appliqué. Regardez le nouveau rapport, puis corrigez de nouveau.',
    server_not_stopped:
        'Arrêtez d’abord FXServer\u00a0: les outils ne modifient des fichiers que lorsqu’il est arrêté.',
    tool_not_available:
        'Cet outil ne fonctionne que sur les serveurs GTA V\u00a0: ce serveur fait tourner RedM.',
    textures_not_measured:
        'Observer ne réécrit pas encore les textures de FiveM pour GTAV Enhanced\u00a0: leur organisation n’est pas mesurée.',
    feature_disabled: (params) => {
        const key = stringParam(params, 'feature');
        const name = featureName(key);
        switch (stringParam(params, 'held')) {
            case 'host':
                return `${name}\u00a0: désactivé dans observer.toml sur l’hôte.`;
            case 'notConfigured':
                return `${name}\u00a0: en attente de son adresse, que le propriétaire donne dans Paramètres, sous Accès aux fichiers.`;
            case 'portRefused':
                return `${name}\u00a0: n’écoute pas, son port ne s’est pas ouvert. Le propriétaire change son adresse dans Paramètres, sous Accès aux fichiers.`;
            case 'requires':
                return `${name}\u00a0: a besoin d’une autre partie d’Observer qui ne tourne pas.`;
            default:
                return `${name}\u00a0: ne tourne pas sur cet Observer.`;
        }
    },
    feature_locked: (params) => {
        const key = stringParam(params, 'feature');
        const name = featureName(key);
        return `${name}\u00a0: désactivé dans observer.toml sur l’hôte. Seule une modification de ce fichier le réactive.`;
    },
    sftp_listen_pinned:
        'observer.toml nomme où SFTP écoute\u00a0: cela se change dans ce fichier, sur l’hôte.',
    invalid_sftp_listen: (params) =>
        stringParam(params, 'reason') === 'port'
            ? 'Le port est un nombre de 1 à 65535.'
            : 'Ce n’est pas une adresse IP avec un port, comme 0.0.0.0:40126. On ne peut pas écouter sur un nom.',
    backup_running: 'Une sauvegarde est déjà en cours. Attendez la fin, ou annulez-la.',
    invalid_backup_settings: 'Certains réglages sont à corriger. Chacun dit pourquoi à côté de son champ.',
    invalid_backup_destination: 'Cette destination est à corriger. Chaque champ dit pourquoi.',
    backup_not_configured: 'Ajoutez d’abord une destination\u00a0: une sauvegarde doit aller quelque part.',
    backup_copy_unavailable: 'Cette copie n’y est plus stockée.',
    update_not_available:
        'Cette version n’est plus celle qu’Observer a trouvée. Vérifiez de nouveau les mises à jour.',
    update_running: 'Une mise à jour est déjà en cours. Attendez la fin, ou annulez-la.',
    no_update: 'Aucune mise à jour n’est en cours.',
    update_restarting:
        'Observer redémarre déjà sur la nouvelle version\u00a0: elle ne peut plus être annulée.',
    update_blocked: (params) =>
        UPDATE_BLOCKS[stringParam(params, 'reason')] ?? 'Cet Observer ne peut pas installer de version.',
    resources_not_listed:
        'FXServer n’a pas encore listé ses ressources. Il le fait une fois son cfg exécuté.',
    resource_not_found: 'FXServer ne connaît aucune ressource de ce nom dans ce passage.',
    resource_name_refused:
        'Observer ne met une ressource dans une commande console qu’avec des lettres, des chiffres, _, . et -. Démarrez et arrêtez celle-ci depuis la console.',
    resource_busy: 'FXServer n’a pas encore répondu au dernier ordre sur cette ressource.',
    resource_changed:
        'La ressource a été démarrée ou arrêtée depuis\u00a0: elle n’est plus dans l’état qu’attend cet ordre.',
    edition_in_setup_only:
        'L’édition ne change que dans la configuration du serveur, qui lit pour cela le dossier serveur et son cfg.',
    clothing_edit_refused: (params) => {
        const refusal = params.refusal as Record<string, unknown> | undefined;
        const why: Record<string, string> = {
            notFound: 'un vêtement, une texture ou un pack qu’il nomme n’est plus là',
            frozen: 'les numéros sont figés, et il déplacerait des vêtements',
            noChange: 'il ne change rien',
            tooManyTextures: 'un vêtement dépasserait 26 textures',
            slotFull: 'un emplacement d’un pack contiendrait plus que ce que lit le jeu',
            packNotEmpty: 'le pack contient encore des vêtements',
            invalidName: 'le nom contient des lettres qu’une ressource ne peut pas avoir',
            packTaken: 'un autre pack a déjà ce nom ou remplace cette collection',
            formatInvalid: 'le format ne s’affiche pas, ou son résultat n’est pas valide',
        };
        const reason = typeof refusal?.reason === 'string' ? why[refusal.reason] : undefined;
        return reason === undefined
            ? 'Ce changement a été refusé\u00a0: le projet reste tel qu’il était.'
            : `Ce changement a été refusé, car ${reason}. Le projet reste tel qu’il était.`;
    },
    clothing_revision_moved:
        'Quelqu’un a modifié ce projet entre-temps. Il a été relu\u00a0: vérifiez-le et réessayez.',
    clothing_resource_unreadable:
        'Cette ressource n’a pas pu être reprise\u00a0: elle ne streame aucun vêtement des peds freemode qu’Observer sache lire.',
    clothing_upload_refused: (params) =>
        ({
            notEnhanced:
                'Ces fichiers sont organisés pour Legacy\u00a0: les fichiers Gen9 d’un vêtement viennent de FiveM pour GTAV Enhanced, convertis avec un outil comme Alchemist.',
            notTextures:
                'Ces fichiers ne contiennent aucune image ni aucun dictionnaire de textures qu’Observer lise.',
            notAPackage:
                'Ces fichiers ne sont pas des fichiers Vestium .vestfile ni DurtyClothTool .dctpackage qu’Observer lise.',
            notAPed:
                'Ces fichiers ne sont pas le ped freemode\u00a0: son .yft, dont le squelette doit se lire, vient avec ses parties du corps.',
            notClips: 'Ces fichiers ne contiennent aucun dictionnaire de clips .ycd qu’Observer lise.',
            notLinked:
                'Envoyez un seul fichier\u00a0: un .ydd au format Legacy pour le modèle première personne, ou un .yld pour la physique.',
        })[stringParam(params, 'reason')] ??
        'Ces fichiers ont été refusés\u00a0: un fichier fait 64 Mo au plus, et un zip ne doit contenir aucun chemin hors de lui.',
    clothing_nothing_to_roll_back: 'Aucune ressource n’est gardée d’avant le dernier déploiement.',
    clothing_ped_unavailable:
        'Les vêtements ne sont pas dessinés sur le ped\u00a0: activez-le dans les réglages des vêtements, et envoyez les fichiers du ped depuis votre jeu.',
    clothing_not_exportable:
        'Rien à télécharger\u00a0: la ressource n’est pas encore construite, ou les téléchargements sont désactivés.',
    invalid_clothing_settings: (params) =>
        stringParam(params, 'field') === 'dropFolder'
            ? 'Le dossier de dépôt doit être un dossier nouveau ou vide du serveur, hors de resources et de cache.'
            : 'Gardez entre 5 et 10 000 versions, et la corbeille entre 1 et 3 650 jours.',
    server_not_found: 'Ce serveur n’existe plus. Quelqu’un l’a peut-être retiré.',
    node_not_found: 'Ce nœud n’existe plus. Quelqu’un l’a peut-être retiré.',
    invalid_node_id: (params) =>
        `L’identifiant d’un nœud fait ${numberParam(params, 'max')} caractères au plus : lettres minuscules, chiffres et tirets, jamais en premier ni en dernier.`,
    invalid_node_name: (params) =>
        `Le nom d’un nœud fait ${numberParam(params, 'max')} caractères au plus, sans espace autour.`,
    node_id_taken: 'Un autre nœud a déjà cet identifiant.',
    node_name_taken: 'Un autre nœud a déjà ce nom.',
    node_offline: 'Ce nœud n’est pas connecté au hub. Ses dernières valeurs connues sont affichées.',
    node_outdated: (params) =>
        `Ce nœud fait tourner Observer ${stringParam(params, 'version')} et le hub ${stringParam(params, 'expected')} : mettez l’un des deux à jour.`,
    node_timeout: 'Le nœud n’a pas répondu à temps.',
    node_capped: 'Le propriétaire du nœud refuse au hub ce qui fait tourner du code sur l’hôte du nœud.',
    node_relay_too_large: 'C’est plus que ce que le hub transmet à un nœud.',
    invalid_pairing: 'Ce n’est pas une chaîne d’appairage. Recopiez-la en entier depuis le hub.',
    pairing_refused:
        'Le hub a refusé cette chaîne d’appairage : elle a expiré, a déjà servi, ou le nœud a été retiré. Demandez-en une autre au hub.',
    hub_unreachable: 'Le hub est injoignable. Vérifiez son adresse et que son port est ouvert.',
    hub_identity_mismatch:
        'Le hub n’a pas prouvé qu’il est celui que nomme la chaîne d’appairage. Rien n’a été appairé.',
    node_already_paired: 'Cet Observer est déjà appairé à un hub. Oubliez-le d’abord.',
    node_not_paired: 'Cet Observer n’est appairé à aucun hub.',
    node_up_to_date: (params) =>
        `Ce nœud fait tourner Observer ${stringParam(params, 'version')}, la version du hub ou une plus récente : il n’y a rien à lui demander.`,
    ban_from_hub: 'Ce ban vient du hub : levez-le ou modifiez-le là-bas.',
    recording_not_found:
        'Cet enregistrement n’existe plus. La rétention ou quelqu’un l’a peut-être supprimé.',
    invalid_recordings_settings:
        'Un jeu garde de 1 à 5 minutes, et le serveur garde de 10 à 1\u202f000 enregistrements.',
    invalid_server_id: (params) =>
        `L’ID d’un serveur fait ${number(numberParam(params, 'max'))} caractères au plus\u00a0: lettres minuscules, chiffres et tirets, ni au début ni à la fin.`,
    invalid_server_name: (params) =>
        `Le nom d’un serveur fait ${number(numberParam(params, 'max'))} caractères au plus, sans espace autour.`,
    server_id_taken: 'Un autre serveur a déjà cet ID.',
    server_name_taken: 'Un autre serveur a déjà ce nom.',
    endpoint_taken: (params) =>
        `Le cfg ajoute le point d’accès ${stringParam(params, 'protocol') === 'udp' ? 'UDP' : 'TCP'} ${stringParam(params, 'address')}, que le serveur ${stringParam(params, 'server')} ajoute aussi. Donnez à ce serveur un autre port dans son cfg, puis enregistrez.`,
    default_server_kept:
        'Le premier serveur garde tout ce qu’Observer avait avant qu’il y en ait d’autres\u00a0: il ne peut pas être retiré.',
    new_server_refused: (params) => {
        if (typeof params.folder === 'string') {
            return 'Observer n’écrit pas de nouveau serveur dans ce dossier\u00a0: le champ dit pourquoi.';
        }
        if (typeof params.port === 'string') {
            return 'Les joueurs ne peuvent pas se connecter sur ce port\u00a0: le champ dit pourquoi.';
        }
        return 'Un serveur accueille de 1 à 2\u202f048 joueurs.';
    },
    invalid_log_search:
        'Une recherche enregistrée a un nom de 64 caractères au plus, et les filtres de la page Journaux.',
    log_searches_full: (params) =>
        typeof params.max === 'number'
            ? `Un compte garde ${number(params.max)} recherches au plus\u00a0: supprimez-en une d’abord.`
            : 'Ce compte garde déjà autant de recherches qu’il peut\u00a0: supprimez-en une d’abord.',
    too_many_views: (params) =>
        typeof params.max === 'number'
            ? `Le staff regarde déjà ${count(params.max, { one: 'joueur', other: 'joueurs' })}, autant qu’Observer en permet à la fois. Fermez d’abord l’une de ces vues.`
            : 'Le staff regarde déjà autant de joueurs qu’Observer en permet à la fois.',
    too_many_viewers: (params) =>
        typeof params.max === 'number'
            ? `${count(params.max, { one: 'membre du staff regarde', other: 'membres du staff regardent' })} déjà ce joueur, autant qu’Observer en permet.`
            : 'Autant de membres du staff qu’Observer en permet regardent déjà ce joueur.',
    views_not_started:
        'FXServer a démarré avant que les vues des joueurs soient activées\u00a0: elles fonctionnent à partir de son prochain démarrage. Les serveurs RedM n’en ont pas.',
    restore_running: 'Une restauration de la base est en cours. Attendez la fin, ou annulez-la.',
    restore_needs_stop:
        'Arrêtez d’abord FXServer\u00a0: une restauration écrit sur la base de données qu’il utilise.',
    restore_not_confirmed:
        'Le nom tapé n’est pas celui de la base de données sur laquelle la restauration écrit.',
    restore_unavailable: (params) => {
        const key = stringParam(params, 'error');
        const problems: Record<string, string> = backups.problems;
        return `La base de données ne peut pas être restaurée maintenant. ${problems[key] ?? ''}`.trim();
    },
    invalid_crash_note: (params) =>
        ({
            title: 'Donnez-lui un titre d’une ligne, 120 caractères au plus.',
            text: 'Écrivez une cause ou un correctif, 4\u202f000 caractères au plus chacun.',
            link: 'Les liens sont de simples adresses http ou https, 8 au plus.',
            signature: 'Ce n’est pas une signature qu’écrit Observer.',
            signatureAlone: 'Une signature entière correspond seule\u00a0: laissez les autres parties vides.',
            noPart: 'Dites quels crashs elle explique\u00a0: une signature, ou au moins une partie.',
            part: 'Un nom de code, un module, une ressource ou un code ne contient que des lettres, des chiffres, _, . et -.',
            offset: 'Les offsets sont en hexadécimal, et la plage ne doit pas finir avant de commencer.',
            author: 'Le nom de l’auteur manque ou est trop long.',
            key: 'La clé de cette entrée n’est pas une clé qu’écrit Observer.',
            shape: 'Cette entrée n’a pas la forme d’une explication.',
        })[stringParam(params, 'problem')] ?? 'Cette explication a été refusée.',
    crash_note_not_found: 'Cette explication n’existe plus.',
    crash_note_changed:
        'Quelqu’un a modifié cette explication entre-temps. Elle a été relue\u00a0: vérifiez-la et enregistrez de nouveau.',
    too_many_crash_notes: 'La base contient autant d’explications qu’elle peut\u00a0: 5\u202f000.',
    invalid_knowledge_file: (params) =>
        ({
            tooLarge: 'Ce fichier dépasse 1\u00a0Mo.',
            unreadable: 'Ce fichier n’est pas un fichier d’explications des crashs qu’Observer lit.',
            format: 'Ce fichier est d’un autre format, ou d’une version plus récente que celle que lit cet Observer.',
            tooManyEntries: 'Ce fichier contient plus de 1\u202f000 entrées.',
        })[stringParam(params, 'problem')] ?? 'Ce fichier a été refusé.',
});

export const failure = section('failure', {
    unknown: 'Une erreur est survenue. Réessayez.',
    network: 'Observer est injoignable. Vérifiez qu’il tourne, puis réessayez.',
    code: 'Cette page n’a pas pu être chargée, et le restera jusqu’au prochain chargement du panel. Rechargez-la une fois qu’Observer répond.',
});
