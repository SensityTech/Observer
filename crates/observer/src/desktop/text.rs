//! Every word the status window and the tray icon show, in English or in French. The panel says the
//! same things in `web/src/i18n/en.ts` and `web/src/i18n/fr/`; where both say one thing, they say it
//! in the same words. The language is the Windows session's, read once as Observer starts.

use std::fmt::Write as _;
use std::sync::OnceLock;

use jiff::Timestamp;
use jiff::tz::TimeZone;
use observer_domain::accounts::Language;
use observer_domain::error::ErrorCode;
use observer_domain::schedule::NextRestart;
use observer_domain::server::{LaunchReadiness, PlayerCount, ServerState};

/// The most a tray tooltip holds, its closing NUL aside.
pub const TOOLTIP_CHARS: usize = 127;

const NBSP: char = '\u{a0}';
const MONTHS: [&str; 12] = [
    "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc.",
];

/// The words in the language of the Windows session, English unless it is French.
pub fn words() -> Words {
    static WORDS: OnceLock<Words> = OnceLock::new();
    *WORDS.get_or_init(|| {
        let tag = observer_platform::ui_language().unwrap_or_default();
        Words::new(if tag.starts_with("fr") {
            Language::Fr
        } else {
            Language::En
        })
    })
}

/// The window's words in one language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Words {
    french: bool,
}

impl Words {
    pub const fn new(language: Language) -> Self {
        Self {
            french: matches!(language, Language::Fr),
        }
    }

    const fn pick(self, english: &'static str, french: &'static str) -> &'static str {
        if self.french { french } else { english }
    }

    pub const fn title(self) -> &'static str {
        self.pick("Observer", "Observer")
    }
    pub const fn unknown(self) -> &'static str {
        self.pick("n/a", "n/d")
    }
    pub const fn players_label(self) -> &'static str {
        self.pick("Players", "Joueurs")
    }
    pub const fn build_label(self) -> &'static str {
        self.pick("Build", "Build")
    }
    pub const fn next_restart_label(self) -> &'static str {
        self.pick("Next restart", "Prochain redémarrage")
    }
    pub const fn none(self) -> &'static str {
        self.pick("None", "Aucun")
    }
    pub const fn panel(self) -> &'static str {
        self.pick("Panel", "Panel")
    }
    pub const fn open_panel(self) -> &'static str {
        self.pick("Open the panel", "Ouvrir le panel")
    }
    pub const fn show_window(self) -> &'static str {
        self.pick("Show the window", "Afficher la fenêtre")
    }
    pub const fn open_data_folder(self) -> &'static str {
        self.pick("Open the data folder", "Ouvrir le dossier de données")
    }
    pub const fn quit(self) -> &'static str {
        self.pick("Quit Observer…", "Quitter Observer…")
    }
    /// The icon shown while the Windows service runs Observer: closing it leaves the service.
    pub const fn close_icon(self) -> &'static str {
        self.pick("Close this icon", "Fermer cette icône")
    }
    pub const fn start(self) -> &'static str {
        self.pick("Start", "Démarrer")
    }
    pub const fn stop(self) -> &'static str {
        self.pick("Stop", "Arrêter")
    }
    pub const fn restart(self) -> &'static str {
        self.pick("Restart", "Redémarrer")
    }
    pub const fn stop_asking(self) -> &'static str {
        self.pick("Stop…", "Arrêter…")
    }
    pub const fn restart_asking(self) -> &'static str {
        self.pick("Restart…", "Redémarrer…")
    }
    pub const fn cancel(self) -> &'static str {
        self.pick("Cancel", "Annuler")
    }
    pub const fn stopping_observer(self) -> &'static str {
        self.pick(
            "Stopping FXServer, then Observer…",
            "Arrêt de FXServer, puis d’Observer…",
        )
    }
    /// The state while FXServer stops for a restart, to start again.
    pub const fn restarting(self) -> &'static str {
        self.pick("Restarting", "Redémarrage")
    }
    /// What a control says while its request is on its way.
    pub const fn start_sent(self) -> &'static str {
        self.pick("Starting…", "Démarrage…")
    }
    pub const fn stop_sent(self) -> &'static str {
        self.pick("Stopping…", "Arrêt…")
    }
    pub const fn restart_sent(self) -> &'static str {
        self.pick("Restarting…", "Redémarrage…")
    }
    /// The version's hover text when no commit is known, as the About page words it.
    pub const fn development_build(self) -> &'static str {
        self.pick("Development build", "Build de développement")
    }

    pub const fn setup_title(self) -> &'static str {
        self.pick("Create the owner account", "Créer le compte propriétaire")
    }
    pub const fn open_setup(self) -> &'static str {
        self.pick("Open the setup page", "Ouvrir la page de configuration")
    }
    pub const fn copy_link(self) -> &'static str {
        self.pick("Copy the link", "Copier le lien")
    }
    pub const fn link_copied(self) -> &'static str {
        self.pick("Copied", "Copié")
    }
    pub const fn link_expired(self) -> &'static str {
        self.pick("This link has expired.", "Ce lien a expiré.")
    }
    pub const fn new_link(self) -> &'static str {
        self.pick("New link", "Nouveau lien")
    }

    pub const fn restart_title(self) -> &'static str {
        self.pick("Restart FXServer?", "Redémarrer FXServer\u{202f}?")
    }
    pub const fn stop_title(self) -> &'static str {
        self.pick("Stop FXServer?", "Arrêter FXServer\u{202f}?")
    }
    pub const fn keep_stopped_title(self) -> &'static str {
        self.pick("Keep FXServer stopped?", "Garder FXServer arrêté\u{202f}?")
    }
    pub const fn quit_title(self) -> &'static str {
        self.pick("Quit Observer?", "Quitter Observer\u{202f}?")
    }
    pub const fn notice_first(self) -> &'static str {
        self.pick(
            "Resources receive observer:shuttingDown first, then FXServer quits; whatever does not end in 15 seconds is killed.",
            "Les ressources reçoivent d’abord observer:shuttingDown, puis FXServer quitte\u{202f}; ce qui ne s’est pas terminé en 15 secondes est arrêté de force.",
        )
    }
    pub const fn keep_stopped(self) -> &'static str {
        self.pick(
            "FXServer is not running. Stopping it cancels any automatic restart and leaves it stopped until someone starts it.",
            "FXServer ne tourne pas. L’arrêter annule tout redémarrage automatique et le laisse arrêté jusqu’à ce que quelqu’un le démarre.",
        )
    }
    pub const fn confirm_restart(self) -> &'static str {
        self.pick("Restart", "Redémarrer")
    }
    pub const fn confirm_stop(self) -> &'static str {
        self.pick("Stop server", "Arrêter le serveur")
    }
    pub const fn confirm_keep_stopped(self) -> &'static str {
        self.pick("Keep it stopped", "Le garder arrêté")
    }
    pub const fn confirm_quit_running(self) -> &'static str {
        self.pick("Quit and stop FXServer", "Quitter et arrêter FXServer")
    }
    pub const fn confirm_quit(self) -> &'static str {
        self.pick("Quit Observer", "Quitter Observer")
    }

    pub const fn not_configured(self) -> &'static str {
        self.pick(
            "FXServer has no launch settings yet.",
            "FXServer n’a pas encore de réglages de lancement.",
        )
    }
    pub const fn invalid(self) -> &'static str {
        self.pick(
            "The launch settings need fixing in Settings, under Launch.",
            "Les réglages de lancement sont à corriger dans Paramètres, sous Lancement.",
        )
    }
    pub const fn no_build(self) -> &'static str {
        self.pick(
            "No build is selected: install or import one on the FXServer builds page.",
            "Aucun build n’est sélectionné\u{a0}: installez-en ou importez-en un sur la page Builds FXServer.",
        )
    }
    pub const fn running(self) -> &'static str {
        self.pick("FXServer is already running.", "FXServer tourne déjà.")
    }
    pub const fn not_running(self) -> &'static str {
        self.pick("FXServer is not running.", "FXServer ne tourne pas.")
    }
    pub const fn server_stopping(self) -> &'static str {
        self.pick("FXServer is stopping.", "FXServer s’arrête.")
    }
    pub const fn observer_stopping(self) -> &'static str {
        self.pick("Observer is stopping.", "Observer s’arrête.")
    }

    pub const fn launch_not_configured(self) -> &'static str {
        self.pick(
            "FXServer has no launch settings yet. The owner saves them in the server setup.",
            "FXServer n’a pas encore de réglages de lancement. Le propriétaire les enregistre dans la configuration du serveur.",
        )
    }
    pub const fn launch_failed(self) -> &'static str {
        self.pick(
            "FXServer could not start. The console says why.",
            "FXServer n’a pas pu démarrer. La console dit pourquoi.",
        )
    }
    pub const fn no_build_selected(self) -> &'static str {
        self.pick(
            "No build is selected yet. Install or import one on the FXServer builds page.",
            "Aucun build n’est encore sélectionné. Installez-en ou importez-en un sur la page Builds FXServer.",
        )
    }
    pub const fn stopping_refusal(self) -> &'static str {
        self.pick(
            "FXServer is stopping. Start it again once it has stopped.",
            "FXServer s’arrête. Redémarrez-le une fois qu’il est arrêté.",
        )
    }
    pub const fn shutting_down(self) -> &'static str {
        self.pick(
            "Observer is stopping, and FXServer with it.",
            "Observer s’arrête, et FXServer avec lui.",
        )
    }
    pub const fn internal(self) -> &'static str {
        self.pick(
            "Observer hit an internal error. Its log has the details.",
            "Observer a rencontré une erreur interne. Son journal donne les détails.",
        )
    }
    pub const fn unknown_failure(self) -> &'static str {
        self.pick(
            "Something went wrong. Try again.",
            "Une erreur est survenue. Réessayez.",
        )
    }

    /// The panel's word for each state.
    pub const fn state(self, state: ServerState) -> &'static str {
        match state {
            ServerState::Stopped => self.pick("Stopped", "Arrêté"),
            ServerState::Starting => self.pick("Starting", "Démarrage"),
            ServerState::Online => self.pick("Online", "En ligne"),
            ServerState::Degraded => self.pick("Degraded", "Dégradé"),
            ServerState::Hung => self.pick("Not responding", "Ne répond plus"),
            ServerState::Stopping => self.pick("Stopping", "Arrêt en cours"),
            ServerState::Crashed => self.pick("Crashed", "Planté"),
            ServerState::CrashLoop => self.pick("Crash loop", "Crashs en boucle"),
        }
    }

    /// What the owner still has to do before FXServer can start, if anything.
    pub const fn launch_note(self, launch: LaunchReadiness) -> Option<&'static str> {
        match launch {
            LaunchReadiness::Ready => None,
            LaunchReadiness::NotConfigured => Some(self.launch_not_configured()),
            LaunchReadiness::Invalid => Some(self.invalid()),
            LaunchReadiness::NoBuild => Some(self.no_build_selected()),
        }
    }

    /// `12 / 64`, `12` without the maximum, `n/a` while FXServer has not told.
    pub fn players(self, players: Option<PlayerCount>) -> String {
        match players {
            Some(PlayerCount {
                online,
                max: Some(max),
            }) => format!("{} / {}", self.grouped(online), self.grouped(max)),
            Some(PlayerCount { online, max: None }) => self.grouped(online),
            None => self.unknown().to_owned(),
        }
    }

    pub fn build(self, build: Option<u32>) -> String {
        build.map_or_else(|| self.unknown().to_owned(), |build| build.to_string())
    }

    /// `up 2h 14m`.
    pub fn uptime(self, started_at: Timestamp, now: Timestamp) -> String {
        let lasted = self.duration(now.duration_since(started_at).as_secs());
        if self.french {
            format!("démarré il y a {lasted}")
        } else {
            format!("up {lasted}")
        }
    }

    /// The panel's durations: `12 s`, `15 min`, `2h 14m`, `3h`, `3d 4h` (`2 h 14 min`, `3 j 4 h` in
    /// French), never below zero.
    pub fn duration(self, seconds: i64) -> String {
        let (hour, day, minutes_after) = if self.french {
            ("\u{a0}h", "\u{a0}j", "\u{a0}min")
        } else {
            ("h", "d", "m")
        };
        let space = if self.french { NBSP } else { ' ' };
        let seconds = seconds.max(0);
        if seconds < 60 {
            return format!("{seconds}{space}s");
        }
        if seconds < 3600 {
            return format!("{}{space}min", (seconds + 59) / 60);
        }
        let minutes = seconds / 60;
        if minutes < 24 * 60 {
            let hours = minutes / 60;
            return match minutes % 60 {
                0 => format!("{hours}{hour}"),
                rest => format!("{hours}{hour} {rest}{minutes_after}"),
            };
        }
        let hours = minutes / 60;
        match hours % 24 {
            0 => format!("{}{day}", hours / 24),
            rest => format!("{}{day} {rest}{hour}", hours / 24),
        }
    }

    /// `04:00 (in 3h 12m)` in the schedule's zone, `29 Oct 04:00 (in 1d 2h)` on another day there,
    /// `None` when nothing is ahead.
    pub fn next_restart(self, next: Option<&NextRestart>, zone: &TimeZone, now: Timestamp) -> String {
        let Some(next) = next else {
            return self.none().to_owned();
        };
        let at = next.at.to_zoned_datetime(zone.clone());
        let today = now.to_zoned_datetime(zone.clone()).date() == at.date();
        let clock = at.strftime("%H:%M").to_string();
        let time = if today {
            clock
        } else if self.french {
            let month = usize::try_from(at.month() - 1)
                .ok()
                .and_then(|index| MONTHS.get(index))
                .copied()
                .unwrap_or_default();
            format!("{}{NBSP}{month} {clock}", at.day())
        } else {
            format!("{} {clock}", at.strftime("%-d %b"))
        };
        let left = self.duration(now.duration_until(next.at).as_secs());
        if self.french {
            format!("{time} (dans {left})")
        } else {
            format!("{time} (in {left})")
        }
    }

    /// `Works once, until 14:32.`, in the host's time.
    pub fn link_expiry(self, expires_at: Timestamp, zone: &TimeZone) -> String {
        let until = expires_at.to_zoned_datetime(zone.clone()).strftime("%H:%M");
        if self.french {
            format!("Fonctionne une fois, jusqu’à {until}.")
        } else {
            format!("Works once, until {until}.")
        }
    }

    /// `12 players are connected. They will be disconnected.`
    pub fn connected(self, players: u64) -> String {
        match (players, self.french) {
            (0, false) => "No player is connected.".to_owned(),
            (0, true) => "Aucun joueur n’est connecté.".to_owned(),
            (1, false) => "1 player is connected. They will be disconnected.".to_owned(),
            (1, true) => format!("1{NBSP}joueur est connecté. Il sera déconnecté."),
            (players, false) => format!(
                "{} players are connected. They will be disconnected.",
                self.grouped(players)
            ),
            (players, true) => format!(
                "{}{NBSP}joueurs sont connectés. Ils seront déconnectés.",
                self.grouped(players)
            ),
        }
    }

    /// What quitting does to the server, while it runs with `players`, or while it does not.
    pub fn quit_body(self, players: Option<u64>) -> String {
        match players {
            Some(players) if self.french => {
                format!("FXServer s’arrête avec lui. {}", self.connected(players))
            }
            Some(players) => format!("FXServer stops with it. {}", self.connected(players)),
            None => self.not_running().to_owned(),
        }
    }

    /// `Start failed. FXServer could not start. The console says why.`
    pub fn failed(self, action: &str, code: Option<ErrorCode>) -> String {
        if self.french {
            format!("{action}\u{a0}: échec. {}", self.refusal(code))
        } else {
            format!("{action} failed. {}", self.refusal(code))
        }
    }

    /// A refusal, from its code, in the panel's words (`errors` in the catalogs). `None` is a failure
    /// of Observer itself; a code the window does not expect gets the panel's fallback, never its name.
    pub const fn refusal(self, code: Option<ErrorCode>) -> &'static str {
        match code {
            Some(ErrorCode::LaunchNotConfigured) => self.launch_not_configured(),
            Some(ErrorCode::InvalidLaunchSettings) => self.invalid(),
            Some(ErrorCode::LaunchFailed) => self.launch_failed(),
            Some(ErrorCode::NoBuildSelected) => self.no_build_selected(),
            Some(ErrorCode::ServerRunning) => self.running(),
            Some(ErrorCode::ServerNotRunning) => self.not_running(),
            Some(ErrorCode::ServerStopping) => self.stopping_refusal(),
            Some(ErrorCode::ShuttingDown) => self.shutting_down(),
            None | Some(ErrorCode::Internal) => self.internal(),
            Some(_) => self.unknown_failure(),
        }
    }

    /// `Start is not available. FXServer has no launch settings yet.`, when a control that is off is
    /// pressed: the panel's `controls.unavailable`.
    pub fn unavailable(self, control: &str, reason: &str) -> String {
        let control = control.trim_end_matches('…');
        if self.french {
            format!("{control} n’est pas disponible. {reason}")
        } else {
            format!("{control} is not available. {reason}")
        }
    }

    /// `Online · 12 / 64 players`, or the state alone while FXServer has not told.
    pub fn server_line(self, state: ServerState, players: Option<PlayerCount>) -> String {
        let mut text = self.state(state).to_owned();
        if let Some(players) = players {
            let counted = self.players(Some(players));
            let _ = if self.french {
                write!(text, " · {counted} joueurs")
            } else {
                write!(text, " · {counted} players")
            };
        }
        text
    }

    /// `Observer · Online · 12 / 64 players · port 40125`, cut to what a tooltip holds.
    pub fn tooltip(self, state: Option<ServerState>, players: Option<PlayerCount>, port: u16) -> String {
        let text = match state {
            None => format!("Observer · {}", self.state(ServerState::Stopping)),
            Some(server) => format!("Observer · {} · port {port}", self.server_line(server, players)),
        };
        text.chars().take(TOOLTIP_CHARS).collect()
    }

    /// `Observer · Windows service · port 40125`: the icon shown while the service runs Observer.
    pub fn service_tooltip(self, port: u16) -> String {
        if self.french {
            format!("Observer · service Windows · port {port}")
        } else {
            format!("Observer · Windows service · port {port}")
        }
    }

    /// `2,048`, or `2 048` with a narrow no-break space in French, as the panel groups them.
    fn grouped(self, value: u64) -> String {
        let separator = if self.french { '\u{202f}' } else { ',' };
        let digits = value.to_string();
        let mut grouped = String::with_capacity(digits.len() + digits.len() / 3 * 3);
        for (index, digit) in digits.chars().enumerate() {
            if index > 0 && (digits.len() - index).is_multiple_of(3) {
                grouped.push(separator);
            }
            grouped.push(digit);
        }
        grouped
    }
}

#[cfg(test)]
mod tests {
    use observer_domain::schedule::RestartSource;

    use super::*;

    const EN: Words = Words::new(Language::En);
    const FR: Words = Words::new(Language::Fr);

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    fn next(at: Timestamp) -> NextRestart {
        NextRestart {
            at,
            source: RestartSource::Schedule,
            by: None,
            delayed_from: None,
        }
    }

    #[test]
    fn states_read_as_the_panel_words_them() {
        let states = [
            ServerState::Stopped,
            ServerState::Starting,
            ServerState::Online,
            ServerState::Degraded,
            ServerState::Hung,
            ServerState::Stopping,
            ServerState::Crashed,
            ServerState::CrashLoop,
        ];
        let english: Vec<_> = states.into_iter().map(|state| EN.state(state)).collect();
        let french: Vec<_> = states.into_iter().map(|state| FR.state(state)).collect();

        assert_eq!(
            english,
            [
                "Stopped",
                "Starting",
                "Online",
                "Degraded",
                "Not responding",
                "Stopping",
                "Crashed",
                "Crash loop"
            ]
        );
        assert_eq!(
            french,
            [
                "Arrêté",
                "Démarrage",
                "En ligne",
                "Dégradé",
                "Ne répond plus",
                "Arrêt en cours",
                "Planté",
                "Crashs en boucle"
            ]
        );
    }

    #[test]
    fn facts_say_n_a_while_fxserver_has_not_told() {
        let count = |online, max| Some(PlayerCount { online, max });

        assert_eq!(EN.players(count(12, Some(64))), "12 / 64");
        assert_eq!(EN.players(count(2048, Some(2048))), "2,048 / 2,048");
        assert_eq!(FR.players(count(2048, Some(2048))), "2\u{202f}048 / 2\u{202f}048");
        assert_eq!(EN.players(count(3, None)), "3");
        assert_eq!(EN.players(None), "n/a");
        assert_eq!(FR.players(None), "n/d");
        assert_eq!(EN.build(Some(37872)), "37872");
        assert_eq!(EN.build(None), "n/a");
    }

    #[test]
    fn durations_read_as_the_panel_reads_them() {
        let cases = [
            (-5, "0 s", "0\u{a0}s"),
            (12, "12 s", "12\u{a0}s"),
            (61, "2 min", "2\u{a0}min"),
            (900, "15 min", "15\u{a0}min"),
            (3 * 3600, "3h", "3\u{a0}h"),
            (2 * 3600 + 14 * 60 + 30, "2h 14m", "2\u{a0}h 14\u{a0}min"),
            (3 * 86_400 + 4 * 3600 + 59, "3d 4h", "3\u{a0}j 4\u{a0}h"),
            (2 * 86_400, "2d", "2\u{a0}j"),
        ];
        for (seconds, english, french) in cases {
            assert_eq!(EN.duration(seconds), english, "{seconds} s");
            assert_eq!(FR.duration(seconds), french, "{seconds} s");
        }
        let (start, now) = (at("2026-10-29T08:00:00Z"), at("2026-10-29T10:14:00Z"));
        assert_eq!(EN.uptime(start, now), "up 2h 14m");
        assert_eq!(FR.uptime(start, now), "démarré il y a 2\u{a0}h 14\u{a0}min");
    }

    #[test]
    fn the_next_restart_reads_in_the_schedules_zone() {
        let paris = TimeZone::get("Europe/Paris").unwrap();
        // 00:48 in Paris.
        let now = at("2026-10-28T23:48:00Z");
        let tomorrow = next(at("2026-10-30T03:00:00Z"));

        assert_eq!(
            EN.next_restart(Some(&next(at("2026-10-29T03:00:00Z"))), &paris, now),
            "04:00 (in 3h 12m)"
        );
        assert_eq!(
            EN.next_restart(Some(&tomorrow), &paris, now),
            "30 Oct 04:00 (in 1d 3h)"
        );
        assert_eq!(
            FR.next_restart(Some(&tomorrow), &paris, now),
            "30\u{a0}oct. 04:00 (dans 1\u{a0}j 3\u{a0}h)"
        );
        assert_eq!(EN.next_restart(None, &paris, now), "None");
        assert_eq!(FR.next_restart(None, &paris, now), "Aucun");
    }

    #[test]
    fn quitting_says_what_happens_to_the_server_and_its_players() {
        assert_eq!(
            EN.quit_body(Some(12)),
            "FXServer stops with it. 12 players are connected. They will be disconnected."
        );
        assert_eq!(
            EN.quit_body(Some(1)),
            "FXServer stops with it. 1 player is connected. They will be disconnected."
        );
        assert_eq!(
            EN.quit_body(Some(0)),
            "FXServer stops with it. No player is connected."
        );
        assert_eq!(EN.quit_body(None), "FXServer is not running.");
        assert_eq!(
            FR.quit_body(Some(12)),
            "FXServer s’arrête avec lui. 12\u{a0}joueurs sont connectés. Ils seront déconnectés."
        );
        assert_eq!(FR.quit_body(None), "FXServer ne tourne pas.");
    }

    #[test]
    fn every_refusal_has_its_sentence() {
        let cases = [
            (
                ErrorCode::LaunchNotConfigured,
                "FXServer has no launch settings yet. The owner saves them in the server setup.",
            ),
            (
                ErrorCode::InvalidLaunchSettings,
                "The launch settings need fixing in Settings, under Launch.",
            ),
            (
                ErrorCode::LaunchFailed,
                "FXServer could not start. The console says why.",
            ),
            (
                ErrorCode::NoBuildSelected,
                "No build is selected yet. Install or import one on the FXServer builds page.",
            ),
            (ErrorCode::ServerRunning, "FXServer is already running."),
            (ErrorCode::ServerNotRunning, "FXServer is not running."),
            (
                ErrorCode::ServerStopping,
                "FXServer is stopping. Start it again once it has stopped.",
            ),
            (
                ErrorCode::ShuttingDown,
                "Observer is stopping, and FXServer with it.",
            ),
            (
                ErrorCode::Internal,
                "Observer hit an internal error. Its log has the details.",
            ),
            (ErrorCode::NotFound, "Something went wrong. Try again."),
        ];
        for (code, sentence) in cases {
            assert_eq!(EN.refusal(Some(code)), sentence, "{code:?}");
        }
        assert_eq!(
            EN.refusal(None),
            "Observer hit an internal error. Its log has the details."
        );
        assert_eq!(
            EN.failed(EN.start(), Some(ErrorCode::LaunchFailed)),
            "Start failed. FXServer could not start. The console says why."
        );
        assert_eq!(
            FR.failed(FR.start(), Some(ErrorCode::LaunchFailed)),
            "Démarrer\u{a0}: échec. FXServer n’a pas pu démarrer. La console dit pourquoi."
        );
    }

    #[test]
    fn a_control_that_is_off_says_why_when_pressed() {
        assert_eq!(
            EN.unavailable(EN.start(), EN.not_configured()),
            "Start is not available. FXServer has no launch settings yet."
        );
        assert_eq!(
            EN.unavailable(EN.start(), EN.no_build()),
            "Start is not available. No build is selected: install or import one on the FXServer builds page."
        );
        assert_eq!(
            EN.unavailable(EN.quit(), EN.observer_stopping()),
            "Quit Observer is not available. Observer is stopping."
        );
        assert_eq!(
            FR.unavailable(FR.quit(), FR.observer_stopping()),
            "Quitter Observer n’est pas disponible. Observer s’arrête."
        );
    }

    #[test]
    fn the_tooltip_fits_with_the_longest_values() {
        let most = Some(PlayerCount {
            online: 2048,
            max: Some(2048),
        });

        for words in [EN, FR] {
            let longest = words.tooltip(Some(ServerState::Hung), most, 65535);
            assert!(longest.chars().count() <= TOOLTIP_CHARS, "{longest}");
            assert!(words.service_tooltip(65535).chars().count() <= TOOLTIP_CHARS);
        }
        assert_eq!(
            EN.tooltip(Some(ServerState::Hung), most, 65535),
            "Observer · Not responding · 2,048 / 2,048 players · port 65535"
        );
        assert_eq!(
            EN.tooltip(Some(ServerState::Stopped), None, 40125),
            "Observer · Stopped · port 40125"
        );
        assert_eq!(EN.tooltip(None, most, 40125), "Observer · Stopping");
        assert_eq!(FR.tooltip(None, most, 40125), "Observer · Arrêt en cours");
    }

    #[test]
    fn another_servers_line_says_its_state_and_its_players() {
        let some = Some(PlayerCount {
            online: 3,
            max: Some(32),
        });

        assert_eq!(
            EN.server_line(ServerState::Online, some),
            "Online · 3 / 32 players"
        );
        assert_eq!(
            FR.server_line(ServerState::Online, some),
            "En ligne · 3 / 32 joueurs"
        );
        assert_eq!(EN.server_line(ServerState::Stopped, None), "Stopped");
    }

    #[test]
    fn the_setup_link_says_until_when_it_works() {
        let paris = TimeZone::get("Europe/Paris").unwrap();

        assert_eq!(
            EN.link_expiry(at("2026-10-29T13:32:00Z"), &paris),
            "Works once, until 14:32."
        );
        assert_eq!(
            FR.link_expiry(at("2026-10-29T13:32:00Z"), &paris),
            "Fonctionne une fois, jusqu’à 14:32."
        );
    }

    /// Changing one of these on either side is a decision: the window and the panel say them alike.
    #[test]
    fn the_sentences_the_panel_also_says_are_the_panels() {
        let catalog = [
            include_str!("../../../../web/src/i18n/en.ts"),
            include_str!("../../../../web/src/i18n/en/about.ts"),
        ]
        .concat();
        let shared = [
            EN.not_configured(),
            EN.invalid(),
            EN.no_build(),
            EN.running(),
            EN.not_running(),
            EN.server_stopping(),
            EN.launch_not_configured(),
            EN.launch_failed(),
            EN.no_build_selected(),
            EN.stopping_refusal(),
            EN.shutting_down(),
            EN.internal(),
            EN.unknown_failure(),
            EN.development_build(),
            EN.restarting(),
            EN.restart_title(),
            EN.stop_title(),
            EN.keep_stopped_title(),
            EN.notice_first(),
            EN.keep_stopped(),
            EN.confirm_stop(),
            EN.confirm_keep_stopped(),
            EN.next_restart_label(),
            "No player is connected.",
            "connected. They will be disconnected.",
            "Not responding",
            "Crash loop",
            "someone at the host",
            "is not available.",
        ];
        for sentence in shared {
            assert!(
                catalog.contains(&format!("'{sentence}'")) || catalog.contains(sentence),
                "en.ts no longer says {sentence:?}"
            );
        }
    }

    /// The French window says what the French panel says, its no-break spaces written as escapes there.
    #[test]
    fn the_french_sentences_the_panel_also_says_are_the_panels() {
        let catalog = [
            include_str!("../../../../web/src/i18n/fr/console.ts"),
            include_str!("../../../../web/src/i18n/fr/errors.ts"),
            include_str!("../../../../web/src/i18n/fr/cfg.ts"),
            include_str!("../../../../web/src/i18n/fr/about.ts"),
        ]
        .concat()
        .replace("\\u00a0", "\u{a0}")
        .replace("\\u202f", "\u{202f}");
        let shared = [
            FR.not_configured(),
            FR.invalid(),
            FR.no_build(),
            FR.running(),
            FR.not_running(),
            FR.server_stopping(),
            FR.launch_not_configured(),
            FR.launch_failed(),
            FR.no_build_selected(),
            FR.stopping_refusal(),
            FR.shutting_down(),
            FR.internal(),
            FR.unknown_failure(),
            FR.restart_title(),
            FR.stop_title(),
            FR.keep_stopped_title(),
            FR.notice_first(),
            FR.keep_stopped(),
            FR.confirm_stop(),
            FR.confirm_keep_stopped(),
            "Ne répond plus",
            "Crashs en boucle",
        ];
        for sentence in shared {
            assert!(catalog.contains(sentence), "fr/ no longer says {sentence:?}");
        }
    }
}
