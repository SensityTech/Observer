import { section } from '../translation';
import { count, list, number } from './words';

const day = (value: number) => count(value, { one: 'jour', other: 'jours' });
const atMost = (max: number) => `${number(max)} caractères au plus.`;
const READ_ONLY =
    'Votre compte peut lire ces réglages\u202f; les modifier demande la permission de changer les paramètres.';

export const settings = section('settings', {
    title: 'Paramètres',
    categoriesLabel: 'Catégories de paramètres',
    ownerOnly:
        'Seul le propriétaire ouvre ces paramètres\u00a0: ils décident de ce qui tourne sur l’hôte, ce qu’aucune permission n’accorde.',
    category: (name) => `Catégorie\u00a0: ${name}`,
    search: {
        label: 'Chercher dans les paramètres',
        placeholder: 'Chercher un paramètre',
        shortcut: 'Appuyez sur / pour chercher',
        clear: 'Effacer la recherche',
        found: (found, query) =>
            `${count(found, { one: 'paramètre correspond', other: 'paramètres correspondent' })} à «\u00a0\u00a0${query}\u00a0\u00a0»`,
        none: (query) =>
            `Aucun paramètre ne correspond à «\u00a0\u00a0${query}\u00a0\u00a0». Essayez un autre mot, ou moins de mots.`,
    },
    groups: {
        server: 'Serveur',
        observer: 'Observer',
        people: 'Personnes',
    },
    categories: {
        launch: {
            name: 'Lancement',
            about: 'Comment Observer démarre FXServer\u00a0: le dossier, le cfg, OneSync et ce qui va sur la ligne de commande. La plupart s’appliquent au prochain démarrage de FXServer.',
        },
        bans: {
            name: 'Bans et kicks',
            about: 'Ce que lit un joueur banni ou kické, quelle part d’un ban un joueur doit montrer pour être refusé, et les raisons que propose la fenêtre de ban. Bannir et lever un ban se fait sur la page Bans.',
        },
        allowlist: {
            name: 'Liste blanche',
            about: 'Ouvrir le serveur aux seuls joueurs approuvés, et écrire ce que lisent les autres. Répondre à leurs demandes se fait sur la page Liste blanche.',
        },
        maintenance: {
            name: 'Mode maintenance',
            about: 'Fermer le serveur aux joueurs pendant que vous travaillez dessus. Il s’active et se désactive depuis la carte d’état, au-dessus de chaque page.',
        },
        map: {
            name: 'Carte en direct',
            about: 'Ce que la carte en direct dessine sous les joueurs, votre propre image et sa place dans le jeu, et les couleurs des joueurs.',
        },
        clothing: {
            name: 'Vêtements',
            about: 'Ce que gardent les ressources de vêtements, ce qu’elles proposent, les budgets dont elles avertissent, et la part du processeur que prend leur travail.',
        },
        entities: {
            name: 'Entités',
            about: 'À quelle fréquence le serveur liste ses véhicules, peds et objets pendant que quelqu’un les regarde. Les trouver et les supprimer se fait sur la page Entités et la carte en direct.',
        },
        logs: {
            name: 'Canaux de journaux',
            about: 'Combien de temps les lignes de la page Journaux sont gardées, qui lit chaque canal, et les règles qui lèvent des alertes au fil des lignes.',
        },
        restarts: {
            name: 'Redémarrages',
            about: 'Quand FXServer redémarre de lui-même, et combien de temps avant vos ressources en sont prévenues. Sauter ou décaler un redémarrage se fait sur la page Redémarrages.',
        },
        builds: {
            name: 'Builds FXServer',
            about: 'Quels builds Observer liste, garde et utilise en repli. Installer et choisir un build se fait sur la page Builds FXServer.',
        },
        backups: {
            name: 'Sauvegardes',
            about: 'Des copies de la base de données du jeu\u00a0: quand elles ont lieu, où elles vont, et comment s’est passée la dernière. Elles se règlent et se lancent sur la page Sauvegardes.',
        },
        features: {
            name: 'Fonctionnalités',
            about: 'Désactivez ce que vous n’utilisez pas. Une fonctionnalité désactivée n’exécute rien\u00a0: aucune tâche en arrière-plan, aucun port ouvert, aucune page, et ses routes répondent qu’elle est désactivée. Ce qu’elle a gardé reste jusqu’à ce que vous le supprimiez.',
        },
        updates: {
            name: 'Mises à jour',
            about: 'Comment s’installent les versions d’Observer lui-même. Chercher une version et l’installer à la main se fait sur la page À propos.',
        },
        servers: {
            name: 'Serveurs',
            about: 'Les serveurs de jeu que fait tourner cet Observer, chacun avec son dossier, son FXServer, son planning et ses enregistrements. Le premier garde tout ce qu’Observer avait avant qu’il y en ait d’autres.',
        },
        nodes: {
            name: 'Nœuds',
            about: 'Les autres Observer dont ce hub montre les serveurs. Chacun s’appaire une fois, avec une chaîne montrée ici, puis ouvre lui-même sa liaison vers le hub.',
        },
        node: {
            name: 'Nœud',
            about: 'Cet Observer comme nœud d’un hub : le hub auquel il s’appaire, la liaison entre eux, et ce que le hub peut faire ici.',
        },
        data: {
            name: 'Données gardées',
            about: 'Ce qu’Observer enregistre, et combien de temps\u00a0: fichiers modifiés, joueurs et leurs sessions, statistiques.',
        },
        tools: {
            name: 'Outils serveur',
            about: 'Ce que fait l’outil des archetypes en double avant chaque démarrage. Analyser et corriger à la main se fait sur la page Outils.',
        },
        panel: {
            name: 'Panel web',
            about: 'Où ce panel écoute et à qui il fait confiance. Observer les lit dans observer.toml à son démarrage\u00a0: modifiez-les dans ce fichier, puis redémarrez Observer.',
        },
        users: {
            name: 'Utilisateurs et permissions',
            about: 'Qui se connecte à ce panel, et ce que chaque compte peut faire.',
        },
        livekit: {
            name: 'LiveKit',
            about: 'Le serveur LiveKit par lequel passent les vues des joueurs\u00a0: le jeu du joueur regardé y envoie sa vue, et le panel l’y regarde.',
        },
        discord: {
            name: 'Connexion Discord',
            about: 'Laisser le staff se connecter avec Discord. Ses rôles sur le serveur de votre communauté décident de ce qu’il a ici.',
        },
        files: {
            name: 'Accès aux fichiers (SFTP)',
            about: 'Qui atteint le dossier serveur en SFTP, et quels dossiers chaque groupe ouvre.',
        },
        account: {
            name: 'Mon compte',
            about: 'Votre langue, votre mot de passe, la double authentification, où vous êtes connecté, et vos clés SSH.',
        },
    },
    items: {
        dataPath: {
            label: 'Dossier de données du serveur',
            about: 'Le dossier qui contient vos ressources et votre cfg. FXServer tourne depuis lui.',
        },
        cfgFile: {
            label: 'Fichier de config',
            about: 'Le cfg que FXServer exécute en premier, sous forme de chemin dans le dossier de données du serveur\u00a0: server.cfg, ou configs/live.cfg pour un cfg dans un sous-dossier.',
        },
        build: {
            label: 'Build FXServer',
            about: 'Le build de FXServer qui démarre. Il s’installe, se choisit et se restaure sur la page Builds FXServer.',
        },
        edition: {
            label: 'Édition',
            about: 'Le jeu et le programme serveur que fait tourner Observer. Seule la configuration le change, serveur arrêté.',
        },
        onesync: {
            label: 'OneSync',
            about: 'Combien de joueurs le serveur accueille, et si c’est le serveur ou les jeux des joueurs qui gardent le monde synchronisé. Observer le définit sur la ligne de commande, que FXServer applique avant votre cfg\u00a0: un cfg qui définit onesync l’emporte.',
        },
        autoStart: {
            label: 'Démarrer FXServer avec Observer',
            about: 'Quand Observer démarre, avec la machine ou après une mise à jour, il démarre aussi FXServer. Désactivé, FXServer attend que quelqu’un appuie sur Démarrer.',
        },
        txadminEvents: {
            label: 'Envoyer aussi les événements de txAdmin',
            about: 'Pour les ressources écrites pour txAdmin\u00a0: elles reçoivent aussi les txAdmin:events:*, comme txAdmin:events:scheduledRestart, à côté des événements d’Observer.',
        },
        hangDetection: {
            label: 'Redémarrer un serveur qui ne répond plus',
            about: 'Détection de blocage\u00a0: Observer redémarre FXServer dès que sa boucle principale ou ses points d’accès HTTP restent silencieux pendant le délai ci-dessous. Désactivée, un serveur bloqué le reste jusqu’à ce que quelqu’un le redémarre. Un crash redémarre FXServer dans tous les cas.',
        },
        hangTimeout: {
            label: 'Attente avant redémarrage',
            about: 'Minutes de silence, de 1 à 60, 6 par défaut. Pendant le démarrage de FXServer, chaque ressource qu’il lance compte comme signe de vie\u00a0: augmentez le délai si une seule ressource prend plus longtemps, comme un pack de vêtements au premier démarrage.',
        },
        stopHold: {
            label: 'Attendre les ressources à l’arrêt',
            about: 'Secondes, de 5 à 600, 60 par défaut. Une ressource qui retient l’arrêt par le bridge est attendue jusqu’à ce qu’elle ait enregistré, au plus ce temps\u00a0: au-delà, FXServer quitte quand même, et la console et le journal d’audit nomment la ressource. À 5, le préavis de tout arrêt, aucune ressource n’est attendue plus longtemps.',
        },
        extraArguments: {
            label: 'Convars',
            about: 'Chacune va sur la ligne de commande de FXServer sous la forme +set <nom> <valeur>. FXServer les applique avant votre cfg\u00a0: une convar que votre cfg définit aussi garde la valeur du cfg. Gardez les secrets dans le cfg\u00a0: n’importe qui sur l’hôte peut lire une ligne de commande.',
        },
        scheduleEnabled: {
            label: 'Redémarrer selon un planning',
            about: 'FXServer redémarre aux heures ci-dessous, ou selon l’intervalle, tant qu’il tourne. Désactivé, il ne redémarre qu’à la demande ou après un crash.',
        },
        scheduleMode: {
            label: 'Planifier les redémarrages par',
            about: 'Des heures fixes, comme 04:00 et 16:00 chaque jour, ou un intervalle compté depuis chaque démarrage, comme toutes les 6 heures.',
        },
        scheduleTimes: {
            label: 'Heures de redémarrage',
            about: 'Chaque jour à ces heures, lues dans le fuseau ci-dessous, espacées d’au moins 30 minutes.',
        },
        scheduleInterval: {
            label: 'Intervalle',
            about: 'Temps entre chaque démarrage de FXServer et son prochain redémarrage, démarrage après un crash compris\u00a0: de 30 minutes à 7 jours.',
        },
        timeZone: {
            label: 'Fuseau horaire',
            about: 'Le fuseau dans lequel les heures de redémarrage sont lues\u00a0: 04:00 y est 04:00, changements d’heure compris, où que soient l’hôte ou votre navigateur. Le panel y affiche aussi les heures de redémarrage et les jours des chiffres des joueurs. Le fuseau de l’hôte suit la machine où tourne Observer.',
        },
        warnings: {
            label: 'Avertissements avant un redémarrage',
            about: 'Minutes avant chaque redémarrage où Observer lève observer:restartScheduled. Vos ressources décident de ce que voient les joueurs\u00a0: une ligne de chat, une bannière, ou rien.',
        },
        skipAfterStart: {
            label: 'Sauter un redémarrage juste après un démarrage',
            about: 'Après un démarrage que le planning n’a pas fait, à la main ou après un crash, une heure fixe à ce nombre de minutes ou moins est sautée, pour que le serveur ne redémarre pas deux fois de suite. 0 désactive cela.',
        },
        skipWhenEmpty: {
            label: 'Sauter un redémarrage quand personne n’est en ligne',
            about: 'Un redémarrage du planning dont l’heure arrive alors que FXServer ne compte aucun joueur n’a pas lieu. Les ressources qui ont entendu ses avertissements apprennent qu’il est annulé. Un redémarrage prévu une fois a toujours lieu.',
        },
        memoryLimit: {
            label: 'Redémarrer au-delà d’une limite de mémoire',
            about: 'Quand la mémoire privée de FXServer, le chiffre que montre la vue d’ensemble, reste au-delà de cette limite pendant une minute, Observer prévoit un redémarrage dix minutes plus tard, avec les avertissements habituels. Une fois par passage, et pas dans la première heure d’un passage\u00a0: un serveur qui demande autant dès son démarrage ne ferait que redémarrer encore. Annulez-le sur la page Redémarrages et il ne revient qu’après le démarrage suivant.',
        },
        keepBuilds: {
            label: 'Builds à garder',
            about: 'Utilisé seulement quand vous appuyez sur Faire le ménage sur la page Builds FXServer\u00a0: il supprime les builds les plus anciens au-delà de ce nombre, en plus de ceux utilisés. Observer ne supprime jamais un build de lui-même.',
        },
        autoRollback: {
            label: 'Revenir au dernier build sain',
            about: 'Un nouveau build qui plante ou ne répond plus avant d’être resté en ligne 10 minutes est remplacé par le dernier build sain, et FXServer redémarre dessus.',
        },
        followLatest: {
            label: 'Suivre le dernier build',
            about: 'Toutes les heures, Observer cherche le build le plus récent listé par Cfx.re, le télécharge et le fait tourner dès le prochain redémarrage planifié, en période d’essai comme tout nouveau build. Un build qui a déjà tourné ici, y compris un build qui a échoué à sa période d’essai, n’est jamais repris. Demande des redémarrages planifiés.',
        },
        archiveMode: {
            label: 'Ce qu’elle garde',
            about: 'L’archive des builds télécharge chaque build que Cfx.re propose, dès qu’il le propose, et le garde quand Cfx.re ne le propose plus. Actuels et installés\u00a0: les builds recommandé et dernier, et chaque build installé ici. Tous les builds\u00a0: tous ceux que Cfx.re propose pour ce système. Commune à tous les serveurs.',
        },
        archiveBudget: {
            label: 'Budget disque',
            about: 'Ce que les builds gardés peuvent occuper au plus. Au-delà, les plus anciens partent d’abord, jamais un build qu’un serveur utilise ou sur lequel il reviendrait, un build épinglé, ni un build que Cfx.re ne propose plus. 0 pour aucune limite.',
        },
        archiveRate: {
            label: 'Débit de téléchargement',
            about: 'Ce qu’un téléchargement de l’archive prend au plus de la ligne, pour que les joueurs ne le sentent pas. Un build à la fois.',
        },
        archiveFolder: {
            label: 'Dossier',
            about: 'Où les builds sont gardés\u00a0: vide pour build-archive dans le dossier de données d’Observer, ou un chemin complet à vous, sur un autre disque par exemple. Jamais un dossier d’Observer ni le dossier d’un serveur.',
        },
        branches: {
            label: 'Branches de test',
            about: 'Les builds de ces branches de runtime.fivem.net sont listés à côté de ceux de master sur la page Builds FXServer, pour en essayer un avant sa sortie. 10 au plus.',
        },
        backupsBeforeRestarts: {
            label: 'Avant les redémarrages',
            about: 'Si un redémarrage attend une copie de la base de données du jeu, prise une fois FXServer arrêté et les ressources ayant enregistré ce qu’elles tenaient.',
        },
        backupsTimes: {
            label: 'À heures fixes',
            about: 'Les heures de la journée où une sauvegarde a lieu, quels que soient les redémarrages.',
        },
        backupsDestinations: {
            label: 'Destinations',
            about: 'Où va chaque copie, un dossier, un serveur SFTP ou un stockage S3, chacun gardant autant de copies que sa conservation le dit.',
        },
        backupsLast: {
            label: 'Dernière sauvegarde',
            about: 'Comment s’est passée la dernière sauvegarde, et quand a lieu la prochaine.',
        },
        switchSftp: {
            label: 'Accès aux fichiers en SFTP',
            about: 'Permet aux personnes et aux pipelines de lire ou d’envoyer des fichiers du serveur en SFTP, dans les dossiers que leurs groupes ouvrent.',
        },
        switchChanges: {
            label: 'Fichiers modifiés',
            about: 'Lit les fichiers du serveur à chaque démarrage de FXServer et montre ce qui a changé depuis le démarrage précédent.',
        },
        switchTools: {
            label: 'Outils serveur',
            about: 'Trouve et corrige les archetypes en double, à la demande ou avant chaque démarrage de FXServer.',
        },
        switchDiagnostics: {
            label: 'Diagnostics',
            about: 'Surveille les processus et les connexions de FXServer, garde ses crash dumps, et prend un instantané avant de redémarrer un serveur bloqué.',
        },
        switchMetrics: {
            label: 'Statistiques',
            about: 'Relève le processeur, la mémoire, le tick et les joueurs toutes les 5 secondes, pour les graphiques.',
        },
        switchPlayers: {
            label: 'Joueurs',
            about: 'Garde un profil de chaque personne qui se connecte\u00a0: noms, identifiants et temps de jeu.',
        },
        switchDrops: {
            label: 'Déconnexions',
            about: 'Pourquoi les joueurs partent\u00a0: crashs, timeouts et kicks, et les signatures derrière, lus dans les sessions des joueurs.',
        },
        switchDebug: {
            label: 'Débogage',
            about: 'Compte les événements, écritures de state bags et requêtes HTTP de chaque ressource Lua, pour les pages de débogage. Il ajoute deux lignes à l’ordonnanceur Lua du build à chaque démarrage tant qu’il est activé, et les retire une fois désactivé.',
        },
        switchEntities: {
            label: 'Entités',
            about: 'Les véhicules, peds et objets du serveur, listés pendant que quelqu’un les regarde, trouvés sur la carte en direct et supprimés sur demande. Rien n’en est gardé. Désactivé, le serveur n’est jamais interrogé.',
        },
        switchLogs: {
            label: 'Canaux de journaux',
            about: 'Ce que les ressources du serveur écrivent dans leurs canaux, et les connexions, bans, kicks, messages, commandes console, démarrages et crashs vus par Observer, gardés dans logs.sqlite3 et cherchés sur la page Journaux. Désactivé, les lignes que les ressources écrivent sont ignorées.',
        },
        switchRestore: {
            label: 'Restaurations de la base',
            about: 'Remet une sauvegarde sur la base de données du jeu depuis la page Sauvegardes, FXServer arrêté, après une sauvegarde de la base telle qu’elle est. Désactivé, personne ne peut restaurer, quelles que soient ses permissions.',
        },
        switchHub: {
            label: 'Hub',
            about: 'Montre dans ce panel les serveurs d’autres Observer, ses nœuds. Les nœuds se connectent à un port propre au hub, que `[hub]` nomme dans observer.toml, en TLS avec un certificat que le hub tire et que chaque nœud épingle. Un nœud exécute ce que demandent les utilisateurs du hub, dans ce que son propre propriétaire autorise. S’applique au prochain démarrage d’Observer ; désactivé, le port des nœuds se ferme aussitôt.',
        },
        switchNode: {
            label: 'Nœud',
            about: 'Laisse le hub auquel cet Observer est appairé utiliser l’API de ses serveurs, par une liaison que cet Observer ouvre lui-même : aucun port à ouvrir ici. Les utilisateurs du hub agissent dans les permissions que le hub leur donne et ce que ce nœud autorise. S’applique au prochain démarrage d’Observer ; désactivé, la liaison se ferme aussitôt.',
        },
        nodeHostCode: {
            label: 'Code de l’hôte depuis le hub',
            about: 'Laisse le propriétaire du hub faire ici ce que seul le propriétaire de cet Observer peut faire : les réglages de lancement, les dossiers de l’hôte, les outils serveur, les dumps de crash. Désactivé, le hub y est refusé, et chaque refus va dans le journal d’audit.',
        },
        nodeLoopbackPanel: {
            label: 'Ce panel sur cet hôte seulement',
            about: 'Ce panel ne répond qu’aux navigateurs de cet hôte : de partout ailleurs, on passe par le hub. Un navigateur sur l’hôte reste l’accès tant que le hub n’est plus là.',
        },
        switchServers: {
            label: 'Plusieurs serveurs',
            about: 'Plus d’un serveur de jeu dans cet Observer, chacun avec son dossier, son FXServer, son planning et ses enregistrements, choisi en haut de la barre latérale. Le premier serveur garde tout ce qu’il avait. Désactivé, les autres serveurs tournent jusqu’au prochain démarrage d’Observer, puis seul le premier tourne.',
        },
        switchClothing: {
            label: 'Vêtements',
            about: 'Des projets de vêtements pour les peds freemode, gardés avec leurs versions dans le dossier de données d’Observer et construits en une ressource du dossier serveur, mise en place avant le prochain démarrage. Désactivé, rien n’est construit ni déployé, et les ressources restent telles quelles.',
        },
        switchRecordings: {
            label: 'Enregistrements des morts',
            about: 'Les joueurs que le staff marque gardent les dernières minutes de leur vue dans leur jeu, par la ressource des vues des joueurs\u00a0; une mort dont l’un d’eux est la victime ou le tueur envoie ces minutes à Observer. Le joueur n’est pas averti. Il faut les vues des joueurs. Désactivé, aucun jeu ne garde rien, et les enregistrements restent.',
        },
        switchViews: {
            label: 'Vues des joueurs',
            about: 'Ce que voit un joueur connecté, regardé en direct depuis le panel. À chaque démarrage, une ressource d’Observer fait envoyer sa vue par le jeu du joueur regardé à votre serveur LiveKit, réglé dans Réglages › LiveKit, où le panel la regarde. Le joueur n’est pas averti. Désactivé, aucune ressource de ce genre n’est écrite et aucun joueur n’est jamais sollicité.',
        },
        switchCrashKnowledge: {
            label: 'Explications des crashs',
            about: 'Ce que le staff a découvert sur les signatures de crash, affiché à côté de chaque crash dans Statistiques › Stabilité, et partagé avec d’autres serveurs sous forme de fichier. Ses entrées sont gardées dans observer.sqlite3. Désactivé tant que vous ne l’activez pas, car il affiche des textes écrits par le staff et par d’autres communautés\u202f; désactivé, la page et les explications disparaissent, et les entrées restent.',
        },
        switchUpdates: {
            label: 'Mises à jour',
            about: 'Toutes les 6 heures, Observer demande à GitHub s’il existe une version plus récente, que le propriétaire installe depuis la page À propos. Désactivé, Observer ne contacte jamais GitHub.',
        },
        autoInstall: {
            label: 'Installer les nouvelles versions d’elles-mêmes',
            about: 'Une version stable plus récente est téléchargée et vérifiée dès qu’Observer la trouve, puis installée au prochain redémarrage planifié, dont vos ressources entendent les avertissements. Jamais une préversion. Une version dont l’installation a échoué, a été annulée ou n’a pas démarré vous est laissée\u202f; une plus récente s’installe.',
        },
        changesEnabled: {
            label: 'Prendre un instantané à chaque démarrage',
            about: 'Observer liste le dossier serveur pendant le démarrage de FXServer, puis lit ce qui a changé une fois qu’il est en ligne\u00a0: la page Fichiers modifiés compare deux démarrages avec.',
        },
        startEvent: {
            label: 'Lever observer:startChanges',
            about: 'Une fois par passage, quand l’instantané est terminé, pour les ressources qui publient un changelog ou disent au staff ce qui a changé.',
        },
        extensions: {
            label: 'Fichiers comparés ligne par ligne',
            about: 'Des extensions, séparées par des espaces ou des virgules, sans le point. Les autres fichiers sont comparés par taille et empreinte. Un changement ici fait relire chaque fichier au prochain démarrage.',
        },
        excluded: {
            label: 'Jamais regardés',
            about: 'Les fichiers et dossiers qu’Observer ignore. Un motif par ligne\u202f; * et\u202f? sont des jokers. Un motif avec / est un chemin depuis le dossier de données du serveur, un motif sans / nomme un fichier ou un dossier n’importe où.',
        },
        hidden: {
            label: 'Contenu jamais gardé',
            about: 'Des fichiers comparés par empreinte seulement, pour les configs qui contiennent des secrets\u00a0: leurs lignes ne sont jamais stockées ni montrées. Mêmes motifs que ci-dessus.',
        },
        maxText: {
            label: 'Plus gros texte gardé',
            about: 'En Mo, jusqu’à 8. Un fichier texte plus gros est comparé par empreinte seulement.',
        },
        budget: {
            label: 'Place pour les textes gardés',
            about: 'En Go. Au-delà, les textes les plus anciens partent d’abord\u202f; les deux derniers démarrages restent entiers.',
        },
        retentionDays: {
            label: 'Durée de conservation d’un démarrage',
            about: 'Jours pendant lesquels chaque démarrage reste dans l’historique, avec ce qui a changé\u00a0: de 1 à 3 650. Le dernier démarrage, et celui d’un serveur encore en marche, restent quel que soit leur âge.',
        },
        hashRate: {
            label: 'Vitesse de lecture',
            about: 'La vitesse à laquelle Observer lit les fichiers du serveur pendant que FXServer tourne, en Mo/s, pour les hacher\u00a0: une empreinte est un court résumé d’un fichier, le même pour les mêmes octets. Baissez-la si un instantané ralentit le disque.',
        },
        verifyDays: {
            label: 'Jours entre deux vérifications complètes',
            about: 'Tous les tant de jours, un démarrage hache de nouveau chaque fichier au lieu de se fier à sa taille et sa date, ce qui repère une copie qui a gardé les deux. 0 pour jamais.',
        },
        sessionDays: {
            label: 'Sessions des joueurs',
            about: 'Jours pendant lesquels les sessions de chaque joueur, avec leurs textes de crash et de kick, sont gardées\u00a0: de 14 à 365. Les chiffres horaires derrière les graphiques et taux de déconnexion restent.',
        },
        linkDays: {
            label: 'Identifiants et noms',
            about: 'Jours pendant lesquels chaque identifiant d’un joueur (Steam, Discord, licence…) et chaque nom utilisé restent après leur dernière apparition\u00a0: de 30 jusqu’à la conservation des profils.',
        },
        addressDays: {
            label: 'Empreintes d’adresse',
            about: 'Observer ne garde jamais l’adresse IP d’un joueur, seulement une empreinte à clé\u00a0: la même adresse donne toujours la même empreinte, ce qui relie les comptes qui jouent depuis un même endroit, mais l’adresse ne peut pas en être retrouvée. Jours pendant lesquels chacune reste après sa dernière apparition\u00a0: de 7 jusqu’à la conservation des identifiants.',
        },
        dayDays: {
            label: 'Temps de jeu par jour',
            about: 'Jours pendant lesquels chaque journée du temps de jeu d’un joueur est gardée, pour son profil et les chiffres de la communauté\u00a0: de 30 jusqu’à la conservation des profils.',
        },
        profileDays: {
            label: 'Profils',
            about: 'Jours pendant lesquels un profil reste après la dernière visite du joueur, 365 ou plus, avec tout ce qui y est rattaché. Ou garder les profils jusqu’à ce qu’un joueur soit oublié sur demande.',
        },
        playersImport: {
            label: 'Importer depuis txAdmin',
            about: 'Reprend le temps de jeu, les premières et dernières visites, les noms et les identifiants de la base des joueurs de txAdmin, puis ses bans si vous le demandez. Observer ne fait que lire le fichier\u202f; notes, avertissements et whitelist restent dehors. Le réimporter ne change rien, et les joueurs oubliés le restent.',
        },
        statisticsKept: {
            label: 'Statistiques',
            about: 'Combien de temps les chiffres du processeur, de la mémoire, du tick et des joueurs sont gardés, du plus fin au plus large. Fixé dans Observer\u00a0: rien ici ne le change.',
        },
        toolAtStart: {
            label: 'Avant chaque démarrage',
            about: 'Désactivé ne lance l’outil qu’à la demande. Rapport analyse avant chaque démarrage de FXServer et écrit dans la console quand le résultat a changé. Correction applique les correctifs avant chaque démarrage. Quoi qu’il en soit, chaque démarrage remet d’abord les copies dont la copie gardée a disparu.',
        },
        toolDifferences: {
            label: 'Copies différentes',
            about: 'Garder la copie la plus récente corrige aussi les copies différentes, en gardant la dernière enregistrée. Quelle copie le jeu utilise quand elles diffèrent n’est pas connu avec certitude\u00a0: cela peut changer le modèle, les textures ou la distance d’affichage que voient les joueurs.',
        },
        toolEscrowed: {
            label: 'Ressources sous escrow',
            about: 'Ignorer se contente de signaler les ressources protégées par l’asset escrow. Autoriser corrige aussi leurs fichiers en clair.',
        },
        toolExcluded: {
            label: 'Ressources exclues',
            about: 'Un nom de ressource par ligne, tel que FXServer le connaît, casse comprise. L’outil ne les modifie jamais\u00a0: mettez-y celles qu’un pipeline ou un groupe de fichiers entretient.',
        },
        listen: {
            label: 'Adresse',
            about: 'Où le panel écoute. 0.0.0.0 répond sur chaque réseau de l’hôte\u202f; 127.0.0.1 sur l’hôte seul, pour un reverse proxy sur la même machine.',
        },
        hosts: {
            label: 'Noms d’hôte',
            about: 'Les noms auxquels le panel répond, en plus des adresses et de localhost. L’API refuse tout autre nom, qu’une page d’un inconnu aurait pu faire pointer vers cet hôte.',
        },
        trustedProxies: {
            label: 'Proxys de confiance',
            about: 'Les reverse proxies dont Observer croit les en-têtes X-Forwarded-For et X-Forwarded-Proto\u00a0: le journal d’audit montre alors l’adresse de chaque client, et le panel sait qu’il a été joint en HTTPS. Venant de toute autre machine, ces en-têtes sont ignorés.',
        },
        accounts: {
            label: 'Comptes et permissions',
            about: 'Ajouter un compte, changer ce qu’il peut faire, réinitialiser son mot de passe ou le déconnecter partout.',
        },
        roles: {
            label: 'Rôles',
            about: 'Des ensembles nommés de permissions, donnés aux comptes à la main ou par leurs rôles sur Discord.',
        },
        twoFactorRequired: {
            label: 'Exiger la double authentification',
            about: 'Chaque compte à mot de passe a besoin d’un code d’une application d’authentification, et chaque compte qui se connecte avec Discord a besoin de la double authentification activée sur Discord.',
        },
        reauthentication: {
            label: 'Redemander le mot de passe',
            about: 'Combien de temps le mot de passe ressaisi garde les actions sensibles ouvertes\u00a0: 10 minutes, une heure, huit heures, ou seulement à la connexion. Les comptes, les rôles et les accès le redemandent toujours après 10 minutes.',
        },
        livekitUrl: {
            label: 'Adresse',
            about: 'Par exemple wss://live.example.com\u00a0: là où les jeux des joueurs et les navigateurs du staff atteignent le serveur. ws:// ne marche que sur cet hôte ou votre réseau.',
        },
        livekitKey: {
            label: 'Clé de l’API',
            about: 'La clé avec laquelle Observer signe les jetons des vues.',
        },
        livekitSecret: {
            label: 'Secret de l’API',
            about: 'Il ne quitte jamais Observer\u00a0: les jeux et les panels ne reçoivent que des jetons pour une vue, valables quelques minutes.',
        },
        livekitOff: {
            label: 'Oublier le serveur',
            about: 'Observer oublie l’adresse, la clé et le secret.',
        },
        discordApplication: {
            label: 'ID de l’application',
            about: 'Sur le portail développeur de Discord, sous General Information.',
        },
        discordSecret: {
            label: 'Client secret',
            about: 'Sous OAuth2. Observer le garde pour lui et ne le montre plus jamais.',
        },
        discordBot: {
            label: 'Jeton du bot',
            about: 'Sous Bot. Le bot lit les rôles de votre serveur et ceux de chaque membre du staff. Il n’a besoin d’aucune permission sur le serveur.',
        },
        discordGuild: {
            label: 'ID du serveur',
            about: 'Le serveur Discord de votre communauté. Activez le mode développeur dans Discord, puis faites un clic droit sur le serveur.',
        },
        discordAddress: {
            label: 'Adresse du panel',
            about: 'L’adresse à laquelle le staff ouvre le panel. En HTTPS, sous un nom listé dans observer.toml.',
        },
        discordRedirect: {
            label: 'Redirection à ajouter sur Discord',
            about: 'Sous OAuth2 › Redirects, exactement comme écrite.',
        },
        discordStaff: {
            label: 'Staff sur Discord',
            about: 'Les comptes créés par une connexion Discord, et les rôles que Discord donne à chacun.',
        },
        discordOff: {
            label: 'Désactiver la connexion Discord',
            about: 'Les comptes Discord perdent leurs rôles Discord et sont déconnectés maintenant. Votre propre mot de passe continue de marcher quoi qu’il arrive à Discord.',
        },
        sftpAddress: {
            label: 'Adresse SFTP',
            about: 'Où SFTP écoute\u00a0: l’adresse et le port auxquels se connectent les personnes et les pipelines.',
        },
        fileGroups: {
            label: 'Groupes',
            about: 'Quels dossiers du serveur un accès SFTP atteint, règle par règle.',
        },
        filePeople: {
            label: 'Personnes',
            about: 'Qui se connecte en SFTP avec ses propres clés SSH, et avec quels groupes.',
        },
        filePipelines: {
            label: 'Pipelines',
            about: 'Des envois depuis la CI/CD, chacun avec sa propre clé.',
        },
        fileSessions: {
            label: 'Sessions en direct',
            about: 'Qui est connecté en SFTP maintenant, ce que chacun a transféré, et en fermer une.',
        },
        fileLimits: {
            label: 'Limites de transfert',
            about: 'Le débit d’envoi que partagent les sessions, l’espace libre à garder, et les connexions avant identification.',
        },
        language: {
            label: 'Langue',
            about: 'La langue dans laquelle le panel vous parle, partout où vous vous connectez.',
        },
        password: {
            label: 'Mot de passe',
            about: 'Changez votre mot de passe. Vos autres sessions sont déconnectées.',
        },
        twoFactor: {
            label: 'Double authentification',
            about: 'Un code d’une application d’authentification après votre mot de passe, et des codes de secours pour un téléphone perdu.',
        },
        sessions: {
            label: 'Sessions',
            about: 'Où votre compte est connecté. Déconnectez celle que vous ne reconnaissez pas.',
        },
        sshKeys: {
            label: 'Mes clés SSH',
            about: 'Les clés avec lesquelles vous vous connectez en SFTP.',
        },
        notifications: {
            label: 'Notifications du navigateur',
            about: 'Dans ce navigateur, tant que le panel est ouvert dans un onglet que vous ne regardez pas\u00a0: FXServer a planté, ne répond plus, n’a pas redémarré ou ne répond pas aux vérifications, un nouveau build a échoué à sa période d’essai, une sauvegarde de la base de données a échoué, le disque est presque plein, ou une règle d’alerte des canaux de journaux a reconnu une ligne que vous lisez. Seulement ce que votre compte peut voir.',
        },
        refusalLanguage: {
            label: 'Langue du refus',
            about: 'La langue dans laquelle {ends}, la fin du ban, est écrit. Le message d’origine la suit aussi, tant que vous n’avez pas écrit le vôtre.',
        },
        refusalMessage: {
            label: 'Message de refus',
            about: 'Ce que lit un joueur banni quand le serveur le refuse, ou le déconnecte. {reason}, {ends}, {id}, {name} et {by} sont remplis.',
        },
        kickMessage: {
            label: 'Message de kick',
            about: 'Ce que lit un joueur quand le staff le kicke, ou kicke tout le monde. {reason} et {by} sont remplis.',
        },
        mapImagery: {
            label: 'Carte',
            about: 'Ce que la carte en direct dessine sous les joueurs. Atlas, Satellite et Routes sont les cartes de GTA V de Rockstar\u00a0: chaque navigateur qui ouvre la carte en direct les charge depuis les serveurs de Rockstar, qui voient alors son adresse. Observer ne les fournit ni ne les garde. Mon image et Grille ne chargent rien d’ailleurs.',
        },
        mapImage: {
            label: 'Mon image',
            about: 'Pour une autre carte que celle de Rockstar, une île personnalisée ou celle de RedM par exemple\u00a0: le chemin d’une image sur cet hôte que vous avez le droit d’utiliser, en PNG, JPEG ou WebP, jusqu’à 16 384 px de côté et 64 Mo. Observer en garde une copie dans son dossier de données\u202f; seuls les comptes qui voient la carte en direct la chargent. Elle s’affiche une fois Carte réglée sur Mon image et l’image placée.',
        },
        mapBounds: {
            label: 'Place de l’image dans le jeu',
            about: 'Les coordonnées de jeu des bords de l’image. Placez-vous à un endroit que vous reconnaissez sur l’image, choisissez-vous, puis cliquez où vous êtes\u202f; recommencez loin du premier endroit. Ou tapez les quatre bords.',
        },
        mapTiers: {
            label: 'Couleurs selon le temps de jeu',
            about: 'Le temps de jeu vu par Observer, plus ce qui vient de txAdmin. Un joueur est nouveau sous le premier seuil et vétéran à partir du second.',
        },
        mapCadence: {
            label: 'Positions envoyées toutes les',
            about: 'Le serveur ne lit les positions que tant que quelqu’un a la carte ouverte, et s’arrête dans les 30 secondes après le départ du dernier. Elles demandent OneSync.',
        },
        logsRetention: {
            label: 'Garder les lignes pendant',
            about: 'Les lignes plus anciennes sont supprimées toutes les heures, y compris celles d’Observer, sauf dans les canaux qui gardent les leurs une autre durée. Oublier un joueur supprime les siennes tout de suite.',
        },
        logsPrivate: {
            label: 'Canaux privés',
            about: 'Seul le staff autorisé à lire les canaux privés les voit, comme les commandes console et les actions du staff vues par Observer, et les lignes qu’une ressource marque privées.',
        },
        logsAlerts: {
            label: 'Règles d’alerte',
            about: 'Chaque ligne est confrontée à ces règles dès qu’elle arrive, celles d’Observer comprises. Une règle qui reconnaît une ligne prévient le staff qui la lit, une fois pour les lignes arrivées ensemble, et peut noter un constat.',
        },
        logsChannels: {
            label: 'Réglages par canal',
            about: 'Qui lit un canal, et combien de temps ses lignes restent. Un canal auquel vous donnez des rôles ne s’affiche qu’aux comptes qui ont l’un d’eux, à la main ou par Discord, et au propriétaire, en plus des permissions qu’il demande déjà. Sa propre conservation s’applique au prochain passage horaire.',
        },
        clothingExports: {
            label: 'Télécharger une ressource construite',
            about: 'La page d’une ressource propose sa dernière construction en zip, à partager ou à garder. Désactivé, personne n’en télécharge.',
        },
        clothingLogBuilds: {
            label: 'Écrire chaque construction dans les journaux',
            about: 'Chaque construction va au journal d’audit et au canal Vêtements des journaux. Une suit chaque changement.',
        },
        clothingKeepVersions: {
            label: 'Versions gardées par ressource',
            about: 'Les plus récentes en plus de celle en place et de celles que Rétablir atteint, de 5 à 10 000. Vide les garde toutes.',
        },
        clothingKeepTrash: {
            label: 'Jours de conservation de la corbeille',
            about: 'Vêtements et ressources supprimés, de 1 à 3 650 jours. Vide les garde pour toujours.',
        },
        clothingTextureBudget: {
            label: 'Dictionnaires de textures au plus',
            about: 'Un constat avertit quand les ressources ensemble en streament plus, de 100 à 155 500\u00a0: le pool TxdStore du jeu, 105 500 sous FiveM Legacy et jusqu’à 50 000 de plus par le cfg, est partagé avec les véhicules et les cartes. Vide n’avertit de rien.',
        },
        clothingStreamBudget: {
            label: 'Mégaoctets streamés au plus',
            about: 'Un constat avertit quand les ressources ensemble en streament plus, de 10 à 100 000. Vide n’avertit de rien.',
        },
        clothingWorkThreads: {
            label: 'Threads du travail des vêtements',
            about: 'Les constructions, conversions de textures, déploiements et imports prennent au plus ce nombre de threads à la fois, de 1 à 64, jamais plus que la machine n’en a. Vide en prend le quart, huit au plus. Ces threads passent toujours après FXServer, et se limitent à un tant qu’il signale des ticks en retard.',
        },
        clothingDropFolder: {
            label: 'Dossier de dépôt',
            about: 'Un dossier sous le dossier de données du serveur, que SFTP atteint\u00a0: les fichiers qui y sont déposés vont dans une ressource une fois qu’ils ne changent plus, puis passent dans imported/ ou refused/.',
        },
        clothingPedPreview: {
            label: 'Dessiner les vêtements sur le ped',
            about: 'Les aperçus 3D proposent le ped freemode sous chaque vêtement, une fois ses fichiers envoyés ci-dessous.',
        },
        clothingPed: {
            label: 'Fichiers du ped freemode',
            about: 'Le ped sur lequel chaque vêtement est dessiné, pour chaque genre.',
        },
        clothingPedAnimations: {
            label: 'Jouer des clips sur le ped',
            about: 'Les aperçus sur le ped proposent les clips envoyés ci-dessous, joués par le ped et le vêtement ensemble. Il faut le ped dessiné ci-dessus.',
        },
        clothingPedClips: {
            label: 'Clips du ped',
            about: 'Les animations .ycd que le ped joue dans les aperçus.',
        },
        clothingStore: {
            label: 'Vérifier le stockage',
            about: 'Relit chaque fichier du stockage des vêtements contre son empreinte et cherche chaque fichier qu’un vêtement nomme. Réparer remet ce qu’il peut depuis une construction gardée ou la ressource du serveur.',
        },
        clothingPrune: {
            label: 'Nettoyer le stockage',
            about: 'Retire maintenant les versions, la corbeille et les fichiers que ces réglages ne gardent plus. Observer nettoie aussi de lui-même.',
        },
        recordingsMinutes: {
            label: 'Minutes gardées avant une mort',
            about: 'Ce qui est gardé de ce qu’a vu un joueur marqué quand il meurt ou tue. Son jeu le garde en mémoire, en 640 × 360 à 15 images par seconde, environ 3 Mo par minute.',
        },
        recordingsKeep: {
            label: 'Enregistrements gardés',
            about: 'Au-delà, les plus anciens enregistrements non gardés partent en premier, avec leurs fichiers.',
        },
        recordingsKiller: {
            label: 'Garder aussi la vue du tueur',
            about: 'Quand le tueur est marqué, sa vue de la mort est gardée à côté de celle de la victime. Désactivé, les meurtres d’un joueur marqué ne sont pas enregistrés.',
        },
        entitiesCadence: {
            label: 'Entités listées toutes les',
            about: 'Seulement tant que quelqu’un a la page Entités ou le calque de la carte ouvert. Plus court est plus frais et coûte plus au serveur\u202f; il espace lui-même ses relevés quand l’un lui coûte trop. Elles demandent OneSync.',
        },
        tokenMatches: {
            label: 'Jetons matériels à faire correspondre',
            about: 'Combien de jetons matériels d’un ban un joueur doit montrer pour être refusé par eux seuls. Tout identifiant du ban refuse tout de suite\u202f; 0 ne refuse jamais sur les seuls jetons.',
        },
        banTemplates: {
            label: 'Modèles de ban',
            about: 'Les raisons pour lesquelles vous bannissez le plus, chacune avec sa durée habituelle. La fenêtre de ban les propose dans cet ordre\u00a0: en choisir un remplit la raison et la durée, que le staff peut encore changer.',
        },
        allowlistEnabled: {
            label: 'Joueurs approuvés uniquement',
            about: 'Un joueur non approuvé est refusé avec le message ci-dessous, et sa demande apparaît sur la page Liste blanche. Les bans passent avant. Les joueurs déjà connectés restent.',
        },
        allowlistMessage: {
            label: 'Message de refus',
            about: 'Ce que lit un joueur non approuvé quand le serveur le refuse. {id} est l’ID de sa demande et {name} son nom FiveM. Gardez {id}\u00a0: le staff retrouve la demande avec.',
        },
        maintenanceMessage: {
            label: 'Message de maintenance',
            about: 'Ce que lit un joueur quand le serveur le refuse pendant la maintenance. {name} est son nom FiveM.',
        },
        maintenancePasses: {
            label: 'Qui entre quand même',
            about: 'Ces joueurs entrent pendant la maintenance, approuvés sur la liste blanche ou non. Les bans s’appliquent toujours. Un compte du panel n’a pas de licence\u00a0: ajoutez le joueur avec lequel chaque personne joue.',
        },
        maintenanceServerName: {
            label: 'Nom dans la liste des serveurs',
            about: 'Le nom que prend le serveur dans la liste des serveurs de FiveM pendant la maintenance\u202f; il reprend le sien ensuite. Laissez vide pour garder son nom. FXServer prévient la liste dans les trois minutes\u202f; quand la liste l’affiche dépend de Cfx.re.',
        },
    },
    applies: {
        now: 'S’applique tout de suite',
        nextDownload: 'Dès le prochain téléchargement',
        nextStart: 'Au prochain démarrage de FXServer',
        observerStart: 'Au prochain démarrage d’Observer',
        withinHour: 'Dans l’heure',
        nextRun: 'À la prochaine analyse, correction ou au prochain démarrage',
        cleanup: 'Au prochain ménage',
        file: 'Dans observer.toml, puis un redémarrage d’Observer',
    },
    appliesWhen: {
        now: 'tout de suite',
        nextDownload: 'dès le prochain téléchargement',
        nextStart: 'au prochain démarrage',
        observerStart: 'au prochain démarrage d’Observer',
        withinHour: 'dans l’heure',
        nextRun: 'à la prochaine analyse, correction ou au prochain démarrage',
        cleanup: 'au prochain ménage',
        file: 'une fois Observer redémarré',
    },
    changed: 'Modifié',
    bar: {
        changes: (value) =>
            count(value, { one: 'changement non enregistré', other: 'changements non enregistrés' }),
        applies: (when) => `s’applique ${list(when)}`,
        notSaved: 'Pas encore enregistré',
        discard: 'Abandonner',
        save: 'Enregistrer',
    },
    moved: (category) => `Paramètres · ${category}`,
    movedAbout: {
        schedule:
            'Heures ou intervalle de redémarrage, fuseau horaire, avertissements, et quand un redémarrage est sauté ou ajouté\u00a0: après un démarrage, sans personne en ligne, au-delà d’une limite de mémoire.',
        artifacts: 'Builds à garder, retour au dernier build sain, branches de test.',
        changes: 'Ce que regarde un instantané, ce qu’il garde, et combien de temps les démarrages restent.',
        drops: 'Combien de temps restent les sessions des joueurs et leurs textes de crash et de kick.',
        players: 'Combien de temps restent les données des joueurs, et la reprise des joueurs de txAdmin.',
        tools: 'Ce que fait l’outil avant chaque démarrage, et les ressources qu’il laisse tranquilles.',
    },
    launch: {
        runSetup: 'Lancer la configuration',
        openArtifacts: 'Ouvrir la page Builds FXServer',
        groups: { files: 'Fichiers', game: 'Jeu', hang: 'Détection de blocage', stop: 'Arrêt' },
        stopHoldRange: 'Un nombre entier de secondes, de 5 à 600.',
        heldBy: (resources) =>
            `${resources.length === 1 ? 'Retient' : 'Retiennent'} chaque arrêt en ce moment\u00a0: ${list(resources)}.`,
        heldByNone: 'Aucune ressource du serveur en marche ne retient ses arrêts.',
        onesync: {
            on: {
                name: 'Activé',
                about: 'Jusqu’à 2 048 places, autant que votre clé le permet. Le serveur tient le monde et envoie à chaque joueur ce qui l’entoure. Ce que font tourner la plupart des serveurs, et le réglage par défaut.',
            },
            legacy: {
                name: 'Legacy',
                about: 'L’ancien OneSync, jusqu’à 64 places, et chaque joueur reçoit chaque entité. Seulement pour les ressources qui en ont encore besoin.',
            },
            off: {
                name: 'Désactivé',
                about: 'Pas de OneSync\u00a0: 32 places au plus, et les jeux des joueurs synchronisent les entités entre eux.',
            },
        },
        onlyOn: 'Jusqu’à 2 048 places, autant que votre clé le permet. Le serveur tient le monde et envoie à chaque joueur ce qui l’entoure. FiveM Enhanced n’a pas d’autre mode.',
        advanced: 'Convars',
        argumentsSet: (value) =>
            value === 0 ? 'Aucune définie' : count(value, { one: 'convar', other: 'convars' }),
        convars: {
            catalog: (build) =>
                `Noms et valeurs sont proposés d’après les sources de FXServer ${build}. Une convar qu’elles ne déclarent pas va quand même sur la ligne de commande telle que tapée.`,
            kinds: {
                bool: 'true ou false',
                int: 'nombre entier',
                float: 'nombre',
                string: 'texte',
                enum: 'une de ses valeurs',
            },
            defaultValue: (value) => (value === '' ? 'vide par défaut' : `par défaut ${value}`),
            defaultInCode: 'valeur par défaut fixée par FXServer',
            values: (values) => `valeurs ${values}`,
            orAnyNumber: 'ou tout numéro de build',
            flags: {
                archive: 'archivée',
                serverInfo: 'publique',
                replicated: 'envoyée aux joueurs',
                readOnly: 'définie au démarrage seulement',
                userPref: 'préférence utilisateur',
                internal: 'interne',
                scriptRestricted: 'cachée aux scripts',
            },
            windows: 'Windows uniquement',
            linux: 'Linux uniquement',
            comment: (text) => `Commentaire dans les sources\u00a0: «\u00a0\u00a0${text}\u00a0\u00a0»`,
            undeclared: 'FXServer la lit, mais ses sources ne déclarent ni type ni valeur par défaut.',
            unknown: (build) =>
                `Non déclarée dans les sources de FXServer ${build}\u00a0: passée telle que tapée.`,
            cfgSets: (file, line, value) =>
                `${file} ligne ${line} définit ${value}. FXServer exécute le cfg après la ligne de commande\u00a0: ${value} s’applique.`,
            cfgSetsSame: (file, line) => `${file} ligne ${line} définit la même valeur.`,
            cfgSetsSecret: (file, line) =>
                `${file} ligne ${line} la définit aussi, et sa valeur s’applique\u00a0: FXServer exécute le cfg après la ligne de commande.`,
            inCfg: (value) =>
                `Définies par votre cfg\u00a0: ${count(value, { one: 'autre convar', other: 'autres convars' })}`,
            secret: 'secret, non affiché',
            place: (file, line) => `${file}:${line}`,
            incomplete:
                'Votre cfg exécute des fichiers qu’Observer n’a pas lus, hors du dossier de données du serveur ou au-delà de ce qu’il lit\u00a0: une convar définie là n’est pas affichée.',
            unreadable: (file) =>
                `Observer n’a pas pu lire ${file}\u00a0: ce qu’il définit n’est pas affiché.`,
        },
    },
    restarts: {
        openSchedule: 'Ouvrir la page Redémarrages',
        groups: { when: 'Quand', around: 'Autour de chaque redémarrage' },
        memoryGigabytes: 'Limite en Go',
        memoryNeedsStatistics:
            'Les statistiques sont désactivées\u00a0: Observer ne lit pas la mémoire de FXServer et cette limite ne fait rien.',
    },
    notifications: {
        group: 'Ce navigateur',
        blocked: {
            insecure:
                'Les navigateurs n’affichent de notifications qu’à un panel joint en HTTPS, ou ouvert sur la machine où tourne Observer.',
            unsupported: 'Ce navigateur n’affiche pas de notifications.',
            denied: 'Ce navigateur bloque les notifications du panel\u00a0: autorisez-les dans les paramètres du site, puis activez ceci.',
        },
    },
    builds: {
        openArtifacts: 'Ouvrir la page Builds FXServer',
    },
    map: {
        openMap: 'Ouvrir la carte en direct',
        imagery: {
            atlas: 'Atlas',
            satellite: 'Satellite',
            roads: 'Routes',
            image: 'Mon image',
            grid: 'Grille',
        },
        path: 'Chemin sur cet hôte',
        use: 'Utiliser cette image',
        remove: 'Retirer l’image',
        none: 'Pas encore d’image.',
        image: (width, height, size, by, at) =>
            `${number(width)} × ${number(height)} px · ${size} · ajoutée par ${by}, ${at}`,
        added: 'Image ajoutée.',
        removed: 'Image retirée.',
        ways: { players: 'Deux joueurs', edges: 'Bords' },
        spot: (index) => (index === 1 ? 'Premier endroit' : 'Second endroit'),
        pick: 'Qui se tient là',
        pickNobody: 'Choisir un joueur connecté',
        clickWhere: 'Puis cliquez où il se tient sur l’image.',
        standsAt: (name, x, y) => `${name} en ${x}, ${y}`,
        onImage: (x, y) => `Sur l’image\u00a0: ${x}, ${y} px`,
        notClicked: 'Pas encore placé sur l’image',
        tiles: {
            cutting:
                'Découpage en tuiles, une seule fois, pour que la carte ne charge que ce qu’elle montre…',
            ready: (zooms) =>
                `Découpée en tuiles sur ${count(zooms, { one: 'niveau de zoom', other: 'niveaux de zoom' })}\u00a0: la carte ne charge que ce qu’elle montre, jusqu’aux pixels de l’image.`,
            tooLarge:
                'Trop grande pour être découpée en JPEG, en WebP ou en PNG entrelacé\u00a0: la carte la charge entière. Enregistrée en PNG non entrelacé, elle est découpée quelle que soit sa taille.',
            failed: 'Elle n’a pas pu être découpée en tuiles\u00a0: la carte la charge entière.',
        },
        apply: 'Placer l’image',
        tooClose:
            'Les deux endroits sont trop proches\u00a0: choisissez des endroits éloignés, d’un bout à l’autre de la carte.',
        noOneOnline:
            'Aucun joueur connecté n’a de position\u00a0: démarrez le serveur et rejoignez-le pour placer l’image par les joueurs, ou tapez les bords.',
        edges: { west: 'x ouest', east: 'x est', south: 'y sud', north: 'y nord' },
        calibrated: 'Placée',
        notCalibrated: 'Non placée',
        edgesInvalid: 'L’est doit être plus grand que l’ouest et le nord plus grand que le sud.',
        newUnder: 'Nouveau sous',
        veteranFrom: 'Vétéran à partir de',
        hours: 'h',
        tiersInvalid: 'Le seuil vétéran doit être au-dessus du seuil nouveau.',
        seconds: (value) => `${number(value)} s`,
        saved: 'Enregistré.',
        discarded: 'Changements abandonnés.',
        readOnly:
            'Votre compte peut les lire\u202f; les modifier demande la permission de changer les paramètres, et l’image le propriétaire.',
        loadFailed: 'Ces réglages n’ont pas pu être lus.',
    },
    livekit: {
        on: 'Configuré',
        off: 'Non configuré',
        loadFailed: 'Les réglages LiveKit n’ont pas pu être chargés.',
        server: 'Serveur LiveKit',
        savedAt: (when) => `Enregistré ${when}`,
        saved: 'Les réglages LiveKit ont été enregistrés. Le serveur a accepté la clé.',
        turnedOn:
            'Le serveur LiveKit est configuré\u00a0: les vues des joueurs peuvent commencer une fois activées.',
        reload: 'Rechargez cette page avant d’y regarder un joueur\u00a0: une page ne peut se connecter qu’au serveur LiveKit configuré à son chargement.',
        discarded: 'Vos changements ont été abandonnés.',
        secretName: 'secret de l’API',
        steps: {
            title: 'Le mettre en place en trois étapes',
            server: 'Faites tourner un serveur LiveKit que les jeux des joueurs et les navigateurs du staff atteignent, derrière un nom avec un certificat, comme le montre le guide d’hébergement de LiveKit.',
            key: 'Créez une clé d’API et son secret sur ce serveur.',
            form: 'Remplissez le formulaire ci-dessous et enregistrez\u00a0: Observer vérifie la clé auprès du serveur.',
        },
        forget: {
            title: 'Oublier le serveur LiveKit',
            button: 'Oublier…',
            confirmTitle: 'Oublier le serveur LiveKit\u00a0?',
            confirmBody:
                'Aucune vue de joueur ne peut commencer tant qu’un autre serveur n’est pas configuré. Les vues en cours continuent jusqu’à leur fin.',
            submit: 'Oublier',
        },
    },
    secret: {
        saved: 'Enregistré',
        replace: 'Remplacer',
        replaceThe: (name) => `Remplacer le ${name}`,
    },
    discord: {
        on: 'Activée',
        off: 'Désactivée',
        loadFailed: 'Les réglages Discord n’ont pas pu être chargés.',
        application: 'Application Discord',
        savedAt: (when) => `Enregistré ${when}`,
        saved: 'Les réglages Discord ont été enregistrés. Discord a vu le bot sur le serveur.',
        turnedOn: 'La connexion Discord est activée. Liez des rôles dans Utilisateurs et permissions.',
        discarded: 'Vos changements ont été abandonnés.',
        secretNames: { clientSecret: 'client secret', botToken: 'jeton du bot' },
        failingSince: (when) => `Dernière lecture à ${when}.`,
        keptMeanwhile:
            'Les comptes Discord gardent les derniers rôles lus jusqu’à ce que Discord réponde de nouveau.',
        ownerKeeps: 'Votre propre mot de passe continue de marcher quoi qu’il arrive à Discord.',
        steps: {
            title: 'La mettre en place en quatre étapes',
            application:
                'Créez une application sur le portail développeur de Discord, et copiez son ID d’application et son client secret.',
            redirect: 'Ajoutez cette redirection sous OAuth2 › Redirects\u00a0:',
            bot: 'Ajoutez son bot au serveur de votre communauté, sans aucune permission\u00a0: il ne fait que lire les rôles.',
            form: 'Remplissez le formulaire ci-dessous et enregistrez, puis liez des rôles dans Utilisateurs et permissions.',
        },
        staff: 'Staff sur Discord',
        readEvery: 'Rôles relus toutes les 2 minutes',
        readAt: (when) => `Rôles relus toutes les 2 minutes · dernière fois à ${when}`,
        noStaff: 'Personne ne s’est encore connecté avec Discord.',
        noRole: 'Plus aucun rôle lié',
        noAccess: 'Aucun accès',
        turnOff: {
            title: 'Désactiver la connexion Discord',
            button: 'Désactiver…',
            confirmTitle: 'Désactiver la connexion Discord\u202f?',
            confirmBody:
                'Les comptes Discord perdent leurs rôles Discord et sont déconnectés maintenant. Les liens entre rôles restent, pour le jour où vous la réactiverez.',
            submit: 'Désactiver',
        },
    },
    logs: {
        openLogs: 'Ouvrir la page Journaux',
        days: (value) => day(value),
        add: 'Ajouter',
        addLabel: 'Un canal à rendre privé',
        addPlaceholder: 'Ajouter un canal…',
        invalid: 'Le canal d’une ressource\u00a0: lettres minuscules, chiffres, - et _, 32 au plus.',
        remove: (name) => `Rendre ${name} de nouveau public`,
        none: 'Aucun canal n’est privé, à part la console et les actions du staff.',
        noChannelSettings:
            'Chaque canal est lu par le staff qui lit les canaux de journaux, et garde ses lignes aussi longtemps que les autres.',
        addChannelPlaceholder: 'Ajouter un canal…',
        addChannel: 'Ajouter le canal',
        invalidChannel:
            'Le nom d’un canal\u00a0: lettres minuscules, chiffres, - et _, 32 au plus, ou l’un de ceux d’Observer.',
        forgetChannel: (name) => `Rendre à ${name} les réglages par défaut`,
        keepFor: (name) => `Garder les lignes de ${name} pendant`,
        defaultDays: (days) => `Comme les autres (${day(days)})`,
        keptDays: (days) => day(days),
        everyReader: 'Tous ceux qui lisent les canaux de journaux',
        readers: (name) => `Rôles qui lisent ${name}`,
        addRole: (name) => `Donner ${name} à un rôle`,
        addRolePlaceholder: 'Ajouter un rôle…',
        removeRole: (role, name) => `Retirer ${name} à ${role}`,
        deletedRole: 'Rôle supprimé',
        noRoles: 'Aucun rôle n’existe encore\u00a0: les rôles se créent dans Utilisateurs et permissions.',
        alerts: {
            none: 'Aucune règle pour l’instant\u00a0: les lignes passent sans prévenir personne.',
            everyChannel: 'Tous les canaux',
            atLeast: {
                info: 'tout niveau',
                success: 'tout niveau',
                warning: 'avertissements et erreurs',
                error: 'erreurs seulement',
            },
            notifies: 'Prévient le staff',
            notes: 'Constats',
            enabled: (name) => `La règle ${name} lit les lignes`,
            edit: (name) => `Modifier ${name}`,
            remove: (name) => `Supprimer ${name}`,
            add: 'Ajouter une règle',
            addTitle: 'Nouvelle règle d’alerte',
            editTitle: 'Modifier la règle',
            submitAdd: 'Ajouter la règle',
            submitEdit: 'Garder les changements',
            name: 'Nom',
            nameMissing: 'Donnez un nom à la règle, 64 caractères au plus.',
            channels: 'Canaux',
            channelsHint: 'Leurs noms, séparés par des espaces. Vide pour tous les canaux.',
            channelWrong: (name) => `${name} n’est le nom d’aucun canal.`,
            search: 'Mots',
            searchHint:
                'Chacun doit commencer un mot de la ligne, comme cherche la page Journaux. Vide pour toute ligne.',
            narrowsNothing:
                'Donnez-lui un canal, des mots ou un niveau\u00a0: une règle qui reconnaîtrait chaque ligne inonderait le panel.',
            notify: 'Prévenir le staff',
            notifyAbout:
                'Chaque correspondance apparaît dans le panel du staff qui lit la ligne, et en notification dans les navigateurs qui en ont demandé.',
            finding: 'La noter dans les constats',
            findingAbout:
                'Compte les correspondances par règle et par ressource, avec leur canal, jusqu’au prochain démarrage. La ligne elle-même reste dans son canal.',
            doesNothing: 'Une règle prévient le staff, note un constat, ou les deux.',
        },
        saved: 'Enregistré.',
        discarded: 'Changements abandonnés.',
        readOnly: READ_ONLY,
        loadFailed: 'Ces réglages n’ont pas pu être lus.',
    },
    clothing: {
        open: 'Ouvrir Vêtements',
        loadFailed: 'Ces réglages n’ont pas pu être lus.',
        saved: 'Enregistré.',
        discarded: 'Retour aux réglages enregistrés.',
        readOnly:
            'Votre compte peut les lire\u202f; les modifier demande la permission de gérer les vêtements.',
        offered: 'Proposé',
        kept: 'Gardé et signalé',
        none: 'Sans limite',
        processor: 'Processeur',
        automatic: 'Automatique',
        prune: 'Nettoyer maintenant',
        pedAbout:
            'Ce sont des fichiers de votre propre installation du jeu\u00a0: le .yft du ped freemode, avec son squelette, et ses parties du corps, comme uppr_000_r.ydd, avec leurs textures. Observer n’en fournit aucun et ne les garde que pour les aperçus. Envoyez le dossier qui les contient.',
        pedNone: 'Aucun ped envoyé pour l’instant.',
        pedHeld: (parts, textured) =>
            `Squelette lu, ${count(parts, { one: 'partie du corps', other: 'parties du corps' })}, dont ${number(textured)} avec une texture.`,
        pedSend: 'Envoyer les fichiers…',
        pedReplace: 'Les envoyer de nouveau…',
        pedSendFor: (gender) => `Envoyer les fichiers du ped ${gender}`,
        clipsAbout:
            'Ce sont des fichiers de votre propre installation du jeu\u00a0: des dictionnaires d’animations .ycd faits pour le ped freemode. Observer n’en fournit aucun et ne les garde que pour les aperçus. En envoyer de nouveaux remplace ceux envoyés avant.',
        clipsSend: 'Envoyer des fichiers .ycd…',
        clipsHeld: (clips) =>
            clips === 0
                ? 'Aucun clip pour l’instant, ou les clips sont désactivés.'
                : `${count(clips, { one: 'clip', other: 'clips' })} que le ped joue.`,
        clipsSent: (files) => `${count(files, { one: 'fichier envoyé', other: 'fichiers envoyés' })}.`,
        clipBound: (percent) => `${number(percent)} % des os qu’il bouge sont ceux du ped`,
        check: 'Vérifier',
        repair: 'Réparer',
        checked: (files, bytes) =>
            `${count(files, { one: 'fichier relu', other: 'fichiers relus' })}, ${bytes}.`,
        healthy:
            'Chaque fichier correspond à son empreinte, et aucun de ceux qu’un vêtement nomme ne manque.',
        damaged: (files) =>
            `${count(files, { one: 'fichier ne correspond', other: 'fichiers ne correspondent' })} plus à son empreinte.`,
        missing: (files) =>
            `${count(files, { one: 'fichier nommé par un vêtement est absent', other: 'fichiers nommés par des vêtements sont absents' })}.`,
        repaired: (files) => `${count(files, { one: 'fichier remis', other: 'fichiers remis' })}.`,
        dropOn: 'Surveiller un dossier de dépôt',
        dropPath: 'Dossier sous le dossier de données du serveur',
        dropProject: 'Dans la ressource',
        dropPack: 'Pack rempli en premier',
        dropFirstAddon: 'Son premier pack addon',
        dropNoProject:
            'Commencez d’abord une ressource de vêtements\u00a0: le dossier de dépôt en remplit une.',
        swept: (versions, trash, files, bytes) =>
            `${count(versions, { one: 'version', other: 'versions' })}, ${count(trash, { one: 'élément de corbeille', other: 'éléments de corbeille' })} et ${count(files, { one: 'fichier', other: 'fichiers' })} retirés\u00a0: ${bytes} libérés.`,
    },
    entities: {
        openEntities: 'Ouvrir la page Entités',
        seconds: (value) => `${number(value)} s`,
        saved: 'Enregistré. Le serveur suit dès son prochain relevé.',
        discarded: 'Changements abandonnés.',
        readOnly: READ_ONLY,
        loadFailed: 'Ces réglages n’ont pas pu être lus.',
    },
    allowlist: {
        openAllowlist: 'Ouvrir la liste blanche',
        on: 'Activée',
        off: 'Désactivée',
        approved: (value) =>
            `${count(value, { one: 'joueur est approuvé', other: 'joueurs sont approuvés' })}.`,
        insert: 'Insérer',
        preview: 'Ce que lit le joueur',
        example: { id: '7KQ-2XP', name: 'kaito' },
        messageMissing: 'Écrivez un message\u00a0: un joueur refusé en lit toujours un.',
        messageTooLong: (max) => atMost(max),
        idMissing:
            'Ce message ne donne pas {id}\u00a0: un joueur refusé ne peut pas dire au staff quelle demande est la sienne.',
        saved: 'Enregistré. La prochaine connexion le suit.',
        discarded: 'Changements abandonnés.',
        readOnly: READ_ONLY,
        loadFailed: 'Ces réglages n’ont pas pu être lus.',
    },
    maintenance: {
        on: 'Activée',
        off: 'Désactivée',
        insert: 'Insérer',
        preview: 'Ce que lit le joueur',
        example: { name: 'kaito' },
        messageMissing: 'Écrivez un message\u00a0: un joueur refusé en lit toujours un.',
        messageTooLong: (max) => atMost(max),
        nameTooLong: (max) =>
            `${number(max)} caractères au plus\u00a0: la liste des serveurs ne garde pas plus d’un nom.`,
        saved: 'Enregistré. Le prochain refus le lit.',
        discarded: 'Changements abandonnés.',
        readOnly: READ_ONLY,
        loadFailed: 'Ces réglages n’ont pas pu être lus.',
        passes: {
            loading: 'Chargement de la liste',
            loadFailed: 'La liste n’a pas pu être lue.',
            empty: 'Personne n’est sur la liste\u00a0: pendant la maintenance, le serveur refuse chaque joueur.',
            noName: 'Pas encore de nom',
            added: (by, when) => `${by} · ${when}`,
            remove: 'Retirer',
            removeOf: (who) => `Retirer ${who}`,
            removedNotice: (who) => `${who} n’est plus sur la liste.`,
            field: 'Le nom d’un joueur, ou une licence',
            fieldLicence: 'Une licence',
            hint: 'Taper un nom liste les joueurs connus d’Observer, ceux en ligne d’abord.',
            hintLicence:
                'license: et 40 chiffres hexadécimaux, comme le montre le profil d’un joueur. Les 40 chiffres seuls marchent aussi.',
            suggestions: 'Joueurs connus d’Observer',
            online: 'en ligne',
            noMatch:
                'Aucun joueur connu d’Observer ne porte ce nom. Collez la licence de quelqu’un qu’il n’a pas vu.',
            picked: (name, licence) => `${name} · ${licence}`,
            note: 'Nom ou note',
            noteHint:
                'Qui c’est, pour qui lit la liste. Son nom FiveM s’affiche une fois qu’il s’est connecté.',
            noteTooLong: (max) => atMost(max),
            pickFirst: 'Choisissez un joueur dans la liste, ou collez une licence.',
            add: 'Ajouter',
            addedNotice: (who) => `${who} entre pendant la maintenance.`,
        },
    },
    bans: {
        openBans: 'Ouvrir la page Bans',
        insert: 'Insérer',
        preview: 'Aperçu, avec un ban d’exemple',
        example: {
            reason: 'Aimbot, vu en stream',
            code: 'K7QM-2XPA',
            name: 'kaito',
            by: 'maxime',
        },
        endsReads: (at, never) =>
            `{ends} donne «\u00a0${at}\u00a0», ou «\u00a0${never}\u00a0» si le ban n’a pas de fin.`,
        messageMissing: 'Écrivez un message\u00a0: un joueur banni en lit toujours un.',
        messageTooLong: (max) => atMost(max),
        bans: 'Bans',
        kicks: 'Kicks',
        kickPreview: 'Aperçu, avec un kick d’exemple',
        kickExample: { reason: 'RDM à l’hôpital', by: 'maxime' },
        kickMessageMissing: 'Écrivez un message\u00a0: un joueur kické en lit toujours un.',
        kickSaved: 'Enregistré. Le prochain kick le lit.',
        tokensOutOfRange: (max) => `De 0 à ${number(max)}.`,
        templates: 'Modèles, dans l’ordre où la fenêtre de ban les propose',
        noTemplates:
            'Aucun modèle pour l’instant\u00a0: la fenêtre de ban demande une durée et une raison à chaque fois.',
        addTemplate: 'Ajouter un modèle',
        templatesFull: (max) =>
            `${number(max)} modèles au plus\u00a0: retirez-en un pour en ajouter un autre.`,
        moveUp: (template) => `Monter «\u00a0\u00a0${template}\u00a0\u00a0»`,
        moveDown: (template) => `Descendre «\u00a0\u00a0${template}\u00a0\u00a0»`,
        editTemplate: (template) => `Modifier «\u00a0\u00a0${template}\u00a0\u00a0»`,
        removeTemplate: (template) => `Retirer «\u00a0\u00a0${template}\u00a0\u00a0»`,
        templateDialog: {
            add: 'Ajouter un modèle',
            edit: 'Modifier le modèle',
            reasonHint: 'Ce que la fenêtre de ban remplit comme raison, que lit le joueur banni.',
            listed: 'Cette raison est déjà listée avec cette durée.',
            kept: 'Il est gardé une fois les réglages enregistrés.',
            submitAdd: 'Ajouter',
            submitEdit: 'Terminé',
        },
        saved: 'Enregistré. La prochaine connexion et le prochain ban le lisent.',
        discarded: 'Changements abandonnés.',
        readOnly: READ_ONLY,
        loadFailed: 'Ces réglages n’ont pas pu être lus.',
    },
    data: {
        changes: 'Fichiers modifiés',
        drops: 'Déconnexions',
        players: 'Joueurs',
        statistics: 'Statistiques',
        openChanges: 'Ouvrir la page Fichiers modifiés',
        samples: (days) => `Relevés toutes les cinq secondes · ${day(days)}`,
        minutes: (days) => `Moyennes par minute · ${day(days)}`,
        hours: 'Moyennes par heure et passages · gardés pour toujours',
        loadFailed: 'Ces valeurs n’ont pas pu être lues.',
    },
    tools: {
        openTools: 'Ouvrir la page Outils',
    },
    backups: {
        openBackups: 'Ouvrir la page Sauvegardes',
        noTimes: 'Aucune heure fixe',
        noDestination: 'Aucune pour l’instant\u00a0: une sauvegarde doit aller quelque part.',
        destination: (name, enabled) => (enabled ? name : `${name} (désactivée)`),
    },
    features: {
        count: (on, all) => `${number(on)} sur ${number(all)} activées`,
        locked: 'Une fonctionnalité verrouillée dans observer.toml ne peut pas être activée d’ici, même par le propriétaire\u00a0: seule une personne ayant accès à la machine le peut.',
        readOnly:
            'Votre compte peut voir ces interrupteurs\u202f; seul le propriétaire active ou désactive une fonctionnalité, mot de passe redemandé.',
        alwaysOn: 'Toujours actif',
        alwaysOnBody:
            'la supervision de FXServer, la console en direct et ses journaux, les comptes et la connexion, le journal d’audit, le planning des redémarrages et les builds de FXServer. Observer ne peut pas tourner sans eux.',
        loadFailed: 'Les fonctionnalités n’ont pas pu être lues.',
        requiresThen: (names, name) =>
            `Après avoir activé ${list(names)}, désactivez puis réactivez ${name}, ou redémarrez Observer\u00a0: elle ne démarre pas d’elle-même.`,
        states: {
            on: 'Activée',
            off: 'Désactivée',
            locked: 'Verrouillée dans observer.toml',
            notConfigured: 'Activée, mais elle attend son adresse',
            portRefused: 'Activée, mais son port ne s’est pas ouvert',
            requires: (names) => `Activée, mais attend ${list(names)}`,
            pending: {
                now: 'Activée, en cours de démarrage',
                nextServerStart: 'Activée au prochain démarrage de FXServer',
                observerRestart: 'Activée au prochain démarrage d’Observer',
            },
        },
        turnOn: {
            now: 'L’activer s’applique tout de suite',
            nextServerStart: 'L’activer s’applique au prochain démarrage de FXServer',
            observerRestart: 'L’activer demande un redémarrage d’Observer',
        },
        turnOff: {
            now: 'La désactiver s’applique tout de suite',
            nextServerStart: 'La désactiver s’applique au prochain démarrage de FXServer',
            observerRestart: 'La désactiver demande un redémarrage d’Observer',
        },
        cadences: {
            every: (every) => `toutes les ${every}`,
            continuous: 'en continu',
            observerStart: 'à chaque démarrage d’Observer',
            serverStart: 'à chaque démarrage de FXServer',
            crash: 'après un crash',
            hang: 'quand FXServer se bloque',
        },
        listens: (address) => `écoute sur ${address}`,
        serverFolder: {
            untouched: null,
            reads: 'lit le dossier serveur',
            writes: 'écrit dans le dossier serveur',
        },
        file: (path, size) => (size === null ? path : `${path} · ${size}`),
        whileOff: (tasks) => `Désactivée, elle termine encore ${list(tasks)}.`,
        tasks: {
            nodesPort: 'l’accueil des connexions des nœuds sur le port du hub',
            hubLink: 'la liaison ouverte vers le hub',
            recordingBuffers:
                'les dernières minutes des joueurs marqués et les enregistrements de leurs morts',
            sftpServer: 'le serveur SFTP',
            sftpUpkeep: 'le compte des connexions SFTP échouées',
            uploadsSweep: 'le nettoyage des envois inachevés',
            snapshots: 'l’instantané du dossier serveur',
            changesUpkeep: 'la conservation des fichiers modifiés',
            toolsAtStart: 'l’outil avant chaque démarrage',
            toolsHeal: 'la remise des entrées qu’un correctif a retirées',
            processRecords: 'l’enregistrement des processus',
            connections: 'la liste des connexions',
            crashAnalysis: 'l’analyse des crashs',
            hangSnapshot: 'l’instantané d’un serveur bloqué',
            diagnosticsUpkeep: 'la conservation des crash dumps',
            sampler: 'les relevés',
            metricsUpkeep: 'les agrégats et la conservation des statistiques',
            playersFollower: 'le suivi des arrivées et départs des joueurs',
            dropsWorker: 'l’analyse des déconnexions',
            updateCheck: 'la recherche d’une version plus récente',
            updateProbation: 'la validation d’une mise à jour une fois Observer redémarré',
            hookLines: 'les deux lignes dans l’ordonnanceur Lua du build',
            hookCounts: 'la lecture de ce que comptent les ressources',
            entityList: 'la liste des entités pendant que quelqu’un les regarde',
            logWriter: 'l’écriture des lignes des canaux de journaux',
            logsUpkeep: 'la conservation des canaux de journaux',
            clothingBuilds: 'la construction de chaque projet de vêtements après un changement',
            clothingDeploy: 'la mise en place des constructions de vêtements avant un démarrage',
            viewResource: 'l’écriture de la ressource des vues des joueurs dans le build de FXServer',
            viewRelay: 'le relais de la vue d’un joueur pendant que quelqu’un la regarde',
        },
        turnedOn: (name) => `${name} est activée.`,
        turnedOnLater: (name, state) => `${name}\u00a0: ${state}.`,
        turnedOff: (name) => `${name} est désactivée\u00a0: ses tâches se sont arrêtées.`,
    },
    sftpAddress: {
        waits: 'Il attend son adresse, que le propriétaire donne sous Accès aux fichiers.',
        refusedShort: 'Son port ne s’est pas ouvert à l’adresse donnée.',
        give: 'Lui donner son adresse',
        see: 'Voir pourquoi',
        ownerGives:
            'SFTP est activé, mais il attend son adresse\u00a0: le propriétaire la donne sur cette page.',
        none: 'Pas encore d’adresse\u00a0: SFTP n’écoute nulle part, et personne ne se connecte.',
        listening: (listen) => `Écoute sur ${listen}`,
        closed: (listen) => `N’écoute pas. Son adresse est ${listen}.`,
        off: (listen) =>
            `SFTP est désactivé sous Fonctionnalités. Activé, il écoute tout de suite sur ${listen}.`,
        locked: (listen) =>
            `observer.toml désactive SFTP\u00a0: il n’écoute nulle part. Son adresse est ${listen}.`,
        refused: (listen) => `Le port ne s’est pas ouvert sur ${listen}.`,
        said: (reason) => `L’hôte a répondu\u00a0: ${reason}`,
        key: 'Clé d’hôte',
        copyKey: 'Copier l’empreinte de la clé d’hôte',
        pinned: 'observer.toml nomme cette adresse\u00a0: elle se change dans ce fichier, puis avec un redémarrage d’Observer. Sans sa section [sftp], l’adresse se donne ici.',
        reach: 'Qui atteint le port',
        reaches: {
            every: 'D’autres machines',
            local: 'Cette machine seulement',
            other: 'Une adresse',
        },
        reachAbout: {
            every: 'Écoute sur chaque adresse de l’hôte (0.0.0.0). Le port doit aussi être ouvert dans le pare-feu de l’hôte, et dans celui de votre hébergeur s’il en a un.',
            local: 'Écoute sur 127.0.0.1\u00a0: pour un tunnel SSH, ou un programme sur l’hôte lui-même. Aucune autre machine ne l’atteint.',
            other: 'Écoute sur une des adresses de l’hôte, celle d’un réseau privé par exemple.',
        },
        host: 'Adresse',
        hostHint: 'Une adresse IP de l’hôte, pas un nom.',
        port: 'Port',
        portHint: 'De 1 à 65535. Observer propose 40126.',
        open: 'Ouvrir le port',
        move: 'Déplacer le port',
        again: 'Réessayer',
        close: 'Fermer le port',
        applies: 'S’applique tout de suite\u00a0: ni Observer ni FXServer ne redémarrent.',
    },
    servers: {
        list: 'Serveurs',
        off: 'Plusieurs serveurs est désactivé\u00a0: Observer fait tourner son premier serveur seul. Activez-le sous Fonctionnalités pour en ajouter.',
        loadFailed: 'Les serveurs n’ont pas pu être lus.',
        notRunning: 'Arrêté',
        rename: 'Renommer',
        name: 'Nom',
        save: 'Enregistrer',
        renamed: 'Renommé.',
        moved: 'Ordre enregistré.',
        up: (name) => `Monter ${name}`,
        down: (name) => `Descendre ${name}`,
        remove: (name) => `Retirer ${name}…`,
        removeTitle: (name) => `Retirer ${name}\u202f?`,
        removeAbout:
            'Ses réglages de lancement, son planning, son choix de build, ses réglages de sauvegarde, ses outils et ses enregistrements s’en vont. Son dossier dans le dossier de données d’Observer est mis de côté sous servers/.removed, et son dossier serveur reste tel quel. Son FXServer doit d’abord être arrêté.',
        removeConfirm: 'Retirer le serveur',
        removed: 'Retiré.',
        add: 'Ajouter un serveur',
        id: 'ID',
        idHint: 'Dans les adresses du panel et le dossier de données\u00a0: il ne change jamais.',
        idRule: (max) => `Lettres minuscules, chiffres et tirets, ${max} au plus, ni au début ni à la fin.`,
        nameMissing: 'Donnez un nom au serveur.',
        addButton: 'Ajouter',
        added: (name) => `${name} ajouté. Configurez son dossier sous Lancement, puis choisissez son build.`,
    },
    nodes: {
        list: 'Nœuds',
        off: 'Cet Observer n’est pas un hub. Donnez à observer.toml une section [hub], activez la fonctionnalité Hub sous Fonctionnalités, puis redémarrez Observer.',
        loadFailed: 'Les nœuds n’ont pas pu être lus.',
        empty: 'Aucun nœud pour l’instant. Ajoutez-en un ci-dessous : le hub montre alors la chaîne à y coller.',
        states: {
            pairing: 'En attente d’appairage',
            expired: 'Chaîne expirée',
            online: 'En ligne',
            offline: 'Hors ligne',
            outdated: 'À mettre à jour',
        },
        key: (key) => `clé ${key}`,
        onlineSince: (when) => `En ligne depuis le ${when}.`,
        lastSeen: (when) => `Vu pour la dernière fois le ${when}.`,
        neverSeen: 'Pas vu depuis son appairage.',
        runs: (version) => `Observer ${version}.`,
        outdated: (version) =>
            version === null
                ? 'Fait tourner une autre version d’Observer que ce hub : mettez l’un des deux à jour.'
                : `Fait tourner Observer ${version}, une autre version que ce hub : mettez l’un des deux à jour.`,
        waiting: (until) => `Sa chaîne vaut jusqu’à ${until}.`,
        expired: 'Sa chaîne a expiré sans servir : montrez-en une nouvelle pour l’appairer.',
        servers: 'Serveurs',
        lastServers: 'Serveurs, tels que vus la dernière fois',
        notRunning: 'arrêté',
        serverState: (name, state) => `${name} · ${state}`,
        newString: 'Nouvelle chaîne d’appairage',
        behind: (version, hub) => `Fait tourner Observer ${version}, plus ancien que le ${hub} de ce hub.`,
        askUpdate: 'Demander la mise à jour…',
        updateTitle: (name, version) => `Demander à ${name} de passer à Observer ${version} ?`,
        updateAbout: (name, from, to) =>
            `${name} ${from === null ? 'fait tourner une version plus ancienne' : `fait tourner Observer ${from}`}. À sa prochaine tentative de connexion, il installe ${to} aussitôt, comme une installation depuis son propre panel : ses serveurs en marche s’arrêtent avec le préavis habituel, puis redémarrent sous la nouvelle version.`,
        updateOnly: (to) =>
            `Il ne le fait que si son propriétaire laisse ce hub faire tourner du code sur son hôte, que sa fonctionnalité Mises à jour est activée, qu’il peut installer une version publiée (un build compilé depuis les sources ne le peut pas) et que ${to} est la dernière publiée. Sinon, il écrit pourquoi dans son journal d’audit, qui arrive ici dans le Journal d’audit, sous Nœuds, une fois qu’il fait tourner ${to}. La demande tient jusque-là.`,
        updateConfirm: 'Demander la mise à jour',
        updateAsked: (name) => `Demandé. ${name} l’apprend à sa prochaine tentative de connexion.`,
        updateWaiting: (version, asked) =>
            `Observer ${version} demandé le ${asked} : le nœud l’apprend à sa prochaine tentative de connexion.`,
        updateTold: (version, asked, told) =>
            `Observer ${version} demandé le ${asked}, transmis la dernière fois le ${told} : s’il n’est pas passé à cette version, son journal d’audit dit pourquoi.`,
        remove: (name) => `Retirer ${name}…`,
        removeTitle: (name) => `Retirer ${name} ?`,
        removeAbout:
            'Le hub oublie sa clé et ferme sa liaison : il ne peut plus se connecter, et les copies de son journal d’audit gardées ici s’en vont. Ses serveurs continuent de tourner sur leur hôte. Pour l’appairer de nouveau, ajoutez-le à nouveau.',
        removeConfirm: 'Retirer le nœud',
        removed: 'Retiré.',
        add: 'Ajouter un nœud',
        name: 'Nom',
        id: 'ID',
        idHint: 'Dans les adresses du hub et dans le journal d’audit : il ne change jamais.',
        idRule: (max) => `Lettres minuscules, chiffres et tirets, ${max} au plus, ni au début ni à la fin.`,
        nameMissing: 'Donnez un nom au nœud.',
        addButton: 'Ajouter',
        pairing: {
            title: (name) => `Appairer ${name}`,
            body: 'Sur le nœud, sa fonctionnalité Nœud activée, collez cette chaîne sous Paramètres › Nœud. Ou lancez observer node pair sur son hôte, et collez-la là.',
            once: (until) =>
                `Elle n’est montrée qu’une fois, n’appaire qu’une fois, et vaut jusqu’à ${until}. Qui la détient peut s’appairer comme ce nœud jusque-là : transmettez-la comme un mot de passe.`,
            again: 'Le nœud garde sa liaison jusqu’à ce qu’il s’appaire avec cette chaîne ; la clé qu’il apporte remplace alors la précédente.',
            label: 'Chaîne d’appairage',
            done: 'Terminé',
        },
    },
    node: {
        off: 'Cet Observer n’est pas un nœud. Activez la fonctionnalité Nœud sous Fonctionnalités, puis redémarrez Observer.',
        loadFailed: 'La liaison avec le hub n’a pas pu être lue.',
        pair: 'S’appairer à un hub',
        pairing: 'Chaîne d’appairage',
        pairingHint:
            'Le propriétaire du hub ajoute cet Observer sous Paramètres › Nœuds, qui montre la chaîne une fois. Elle ne sert qu’une fois, pendant 30 minutes.',
        pairButton: 'Appairer',
        pairingMissing: 'Collez la chaîne que montre le hub.',
        paired: (url) => `Appairé avec ${url}.`,
        hub: 'Hub',
        link: 'Liaison',
        links: {
            connecting: 'Connexion…',
            online: 'Connecté',
            offline: 'Pas connecté',
            outdated: 'Versions différentes',
            revoked: 'Refusé par le hub',
        },
        since: (when) => `depuis le ${when}`,
        revokedAbout:
            'Le hub ne connaît plus la clé de cet Observer : il a été retiré au hub, ou le fichier de clé a été perdu. Oubliez le hub, puis appairez-vous de nouveau avec une nouvelle chaîne.',
        outdatedAbout:
            'Le hub et le nœud font tourner des versions différentes d’Observer : rien ne passe avant que l’un des deux soit mis à jour.',
        address: 'Adresse',
        nodeId: 'Connu du hub comme',
        hubKey: 'Clé du hub',
        certificate: 'Certificat',
        pinned: 'Épinglé à l’appairage',
        authorities: 'Vérifié auprès des autorités du système',
        pairedAt: 'Appairé',
        auditPending: 'Entrées d’audit à envoyer',
        unpair: 'Oublier le hub…',
        unpairTitle: 'Oublier le hub ?',
        unpairAbout:
            'La clé de cet Observer est effacée et la liaison se ferme : le hub ne peut plus atteindre ses serveurs. S’appairer de nouveau demande une nouvelle chaîne au hub.',
        unpairConfirm: 'Oublier le hub',
        unpaired: 'Le hub est oublié.',
        limits: 'Ce que le hub peut faire',
        saved: 'Enregistré.',
        discarded: 'Modifications abandonnées.',
        awayTitle: 'Garder ce panel à son hôte ?',
        awayAbout:
            'Vous atteignez ce panel depuis une autre machine. Une fois ceci enregistré, ce navigateur le perd : on y entre alors par le hub, ou par un navigateur sur l’hôte.',
        awayConfirm: 'Enregistrer',
    },
    updates: {
        off: 'Les vérifications de mises à jour sont désactivées\u00a0: Observer ne contacte jamais GitHub, et rien ne s’installe.',
        turnOn: 'Les activer dans Fonctionnalités',
        loadFailed: 'Les mises à jour n’ont pas pu être lues.',
        group: 'Versions d’Observer',
        saved: 'Enregistré.',
        discarded: 'Modifications abandonnées.',
        nextRestart: (time) =>
            `Le prochain redémarrage planifié est ${time}\u00a0: une version trouvée d’ici là s’installe à ce moment.`,
        noRestart:
            'Aucun redémarrage n’est planifié tant que FXServer tourne\u00a0: une version trouvée attend qu’il y en ait un. Planifiez des redémarrages dans Redémarrages.',
        planned: (version, time) =>
            `Observer ${version} est vérifié et s’installe au prochain redémarrage planifié, ${time}.`,
        plannedNoRestart: (version) => `Observer ${version} est vérifié et attend un redémarrage planifié.`,
        underWay: (version) => `Observer ${version} est en cours de téléchargement et de vérification.`,
        seeIt: 'Le voir sur la page À propos, où vous pouvez l’annuler',
        confirmTitle: 'Laisser les nouvelles versions s’installer d’elles-mêmes\u202f?',
        confirmNote:
            'La page À propos dit ce qui est prévu et quand, et l’annule\u202f; une fenêtre le dit quand vous ouvrez le panel. Désactivez ceci ici à tout moment.',
        confirm: 'Activer',
    },
    panel: {
        file: (path) => `Lu dans ${path} au démarrage d’Observer.`,
        noHosts: 'Aucun\u00a0: le panel ne répond qu’à ses adresses et à localhost.',
        noProxies: 'Aucun\u00a0: le panel prend chaque connexion telle qu’elle arrive, en HTTP simple.',
        loadFailed: 'Les valeurs de observer.toml n’ont pas pu être lues.',
    },
});
