use std::net::IpAddr;

use observer_domain::permissions::Permissions;

use super::*;
use crate::Client;

fn caller(username: &str) -> Caller {
    Caller {
        session_id: 1,
        user_id: 1,
        username: username.to_owned(),
        is_owner: false,
        permissions: Permissions::PLAYERS_WATCH,
        must_change_password: false,
        discord: false,
        two_factor: false,
        must_set_up_two_factor: false,
        reauthenticated_at: None,
        client: Client {
            ip: IpAddr::from([127, 0, 0, 1]),
            user_agent: None,
        },
        server: None,
        access: observer_domain::access::Access::default(),
        hub: false,
    }
}

fn player(net_id: u32) -> Player {
    Player {
        net_id,
        name: Some(format!("player {net_id}")),
        license: Some(format!("license:{net_id:040}")),
    }
}

fn fresh(id: &str) -> Fresh {
    Fresh {
        room: Room::nowhere(id),
        token: "t".repeat(32),
        publish: Publish {
            url: "wss://live.example.com".to_owned(),
            token: format!("publisher of {id}"),
        },
    }
}

fn join(book: &mut Book, net_id: u32, username: &str, now: Instant) -> Joined {
    book.join(
        player(net_id),
        caller(username),
        fresh(&format!("view{net_id}")),
        now,
        Timestamp::UNIX_EPOCH,
    )
    .unwrap()
}

fn feed(view: &str, state: FeedState, alive: bool) -> Feed {
    Feed {
        view: view.to_owned(),
        state,
        reason: None,
        alive,
    }
}

/// The names of the rooms to close since the last call.
fn closing(book: &mut Book) -> Vec<String> {
    book.take_closing().into_iter().map(|room| room.name).collect()
}

fn drain(joined: &mut Joined) -> Vec<PlayerViewMessage> {
    let mut messages = Vec::new();
    while let Ok(message) = joined.feed.try_recv() {
        messages.push(message);
    }
    messages
}

#[test]
fn a_second_viewer_joins_the_view_under_way_rather_than_asking_the_game_again() {
    let now = Instant::now();
    let mut book = Book::default();
    let first = join(&mut book, 4, "ada", now);
    let second = join(&mut book, 4, "grace", now);

    let asks = book.asks(1, now);
    assert_eq!(asks.len(), 1);
    assert_eq!(asks[0].publish.token, "publisher of view4");
    assert_eq!(second.backlog[1], PlayerViewMessage::Viewers { count: 2 });
    assert_eq!((&*first.room.name, &*second.room.name), ("view4", "view4"));
    assert_ne!(
        first.identity, second.identity,
        "each viewer has a name of their own in the room"
    );
    assert_eq!(book.list()[0].viewers, ["ada", "grace"]);
}

#[test]
fn the_staff_watch_three_players_at_once_and_ten_viewers_each_at_most() {
    let now = Instant::now();
    let mut book = Book::default();
    for net_id in 1..=3 {
        join(&mut book, net_id, "ada", now);
    }
    let refused = book
        .join(
            player(4),
            caller("ada"),
            fresh("view4"),
            now,
            Timestamp::UNIX_EPOCH,
        )
        .err()
        .unwrap();
    assert_eq!(refused.code, ErrorCode::TooManyViews);
    assert_eq!(refused.params["max"], 3);

    for _ in 1..MAX_VIEWERS {
        join(&mut book, 1, "grace", now);
    }
    let refused = book
        .join(
            player(1),
            caller("ada"),
            fresh("other"),
            now,
            Timestamp::UNIX_EPOCH,
        )
        .err()
        .unwrap();
    assert_eq!(refused.code, ErrorCode::TooManyViewers);
}

#[test]
fn a_view_is_live_once_its_game_says_it_publishes_and_who_joins_then_is_told() {
    let now = Instant::now();
    let mut book = Book::default();
    let mut first = join(&mut book, 4, "ada", now);
    book.asks(1, now);
    book.apply(&[feed("view4", FeedState::Asking, false)], now);
    assert_eq!(drain(&mut first), [PlayerViewMessage::Viewers { count: 1 }]);

    book.apply(&[feed("view4", FeedState::Live, true)], now);
    assert_eq!(
        drain(&mut first),
        [PlayerViewMessage::State {
            state: PlayerViewState::Live
        }]
    );
    let second = join(&mut book, 4, "grace", now);
    assert_eq!(
        second.backlog[0],
        PlayerViewMessage::State {
            state: PlayerViewState::Live
        }
    );
}

#[test]
fn a_view_stalls_without_word_from_its_game_and_ends_when_the_game_never_answers() {
    let start = Instant::now();
    let mut book = Book::default();
    let mut silent = join(&mut book, 1, "ada", start);
    let mut live = join(&mut book, 2, "ada", start);
    book.asks(1, start);
    book.apply(&[feed("view2", FeedState::Live, true)], start);
    drain(&mut live);

    book.tick(start + STALL_AFTER);
    assert!(drain(&mut live).contains(&PlayerViewMessage::State {
        state: PlayerViewState::Stalled
    }));
    book.apply(&[feed("view2", FeedState::Live, true)], start + STALL_AFTER);
    assert!(drain(&mut live).contains(&PlayerViewMessage::State {
        state: PlayerViewState::Live
    }));
    book.tick(start + ANSWER_WITHIN);
    assert!(drain(&mut silent).contains(&PlayerViewMessage::Ended {
        reason: PlayerViewEnd::NoAnswer
    }));
    assert_eq!(book.asks(1, start + ANSWER_WITHIN).len(), 1);
    assert_eq!(closing(&mut book), ["view1"], "the silent view's room closes");
}

#[test]
fn a_view_ends_at_its_longest_length() {
    let start = Instant::now();
    let mut book = Book::default();
    let mut joined = join(&mut book, 1, "ada", start);
    book.asks(1, start);
    book.apply(&[feed("view1", FeedState::Live, true)], start);
    let later = start + Duration::from_secs(60);
    let ask = &book.asks(1, later)[0];
    assert_eq!(
        ask.for_ms,
        u64::try_from(LENGTH.saturating_sub(Duration::from_secs(60)).as_millis()).unwrap()
    );

    book.apply(&[feed("view1", FeedState::Live, true)], start + LENGTH);
    book.tick(start + LENGTH);
    assert!(drain(&mut joined).contains(&PlayerViewMessage::Ended {
        reason: PlayerViewEnd::TimeUp
    }));
    assert_eq!(book.asks(1, start + LENGTH), []);
    assert_eq!(closing(&mut book), ["view1"]);
}

#[test]
fn the_end_the_game_reports_reaches_every_viewer_and_their_audit() {
    let now = Instant::now();
    let mut book = Book::default();
    let mut joined = join(&mut book, 4, "ada", now);
    book.asks(1, now);
    let mut ended = feed("view4", FeedState::Ended, false);
    ended.reason = Some(FeedEnd::Left);
    book.apply(&[ended], now);

    assert!(drain(&mut joined).contains(&PlayerViewMessage::Ended {
        reason: PlayerViewEnd::Left
    }));
    let left = book.leave(joined.viewer, now + Duration::from_secs(42)).unwrap();
    assert_eq!(left.reason, Some(PlayerViewEnd::Left));
    assert_eq!(left.seconds, 42);
    assert_eq!(left.caller.username, "ada");
    assert_eq!((&*left.room.name, left.identity), ("view4", joined.identity));
    book.tick(now + Duration::from_secs(42));
    assert!(book.is_empty());
    assert_eq!(
        closing(&mut book),
        ["view4"],
        "closed once, though it ended then went"
    );
}

#[test]
fn a_view_nobody_watches_lingers_then_goes_with_its_room() {
    let now = Instant::now();
    let mut book = Book::default();
    let joined = join(&mut book, 4, "ada", now);
    let left = book.leave(joined.viewer, now).unwrap();
    assert_eq!(left.reason, None);

    book.tick(now + LINGER - Duration::from_millis(1));
    assert_eq!(book.asks(1, now).len(), 1);
    let back = join(&mut book, 4, "ada", now + LINGER - Duration::from_millis(1));
    assert_eq!(back.backlog.len(), 2);
    assert_eq!(closing(&mut book), Vec::<String>::new());
    book.leave(back.viewer, now + LINGER);
    book.tick(now + LINGER * 2);
    assert!(book.is_empty());
    assert_eq!(closing(&mut book), ["view4"]);
}

#[test]
fn a_restart_of_the_server_ends_the_views_of_the_start_before() {
    let now = Instant::now();
    let mut book = Book::default();
    let mut joined = join(&mut book, 4, "ada", now);
    assert_eq!(book.asks(1, now).len(), 1);

    assert_eq!(book.asks(2, now), []);
    assert!(drain(&mut joined).contains(&PlayerViewMessage::Ended {
        reason: PlayerViewEnd::ServerStopped
    }));
}

#[test]
fn a_view_sent_to_the_livekit_server_of_before_gives_way_to_a_new_one() {
    let now = Instant::now();
    let mut book = Book::default();
    let mut first = join(&mut book, 4, "ada", now);
    let moved = Fresh {
        publish: Publish {
            url: "wss://other.example.com".to_owned(),
            token: "publisher of next".to_owned(),
        },
        ..fresh("next")
    };
    let second = book
        .join(player(4), caller("grace"), moved, now, Timestamp::UNIX_EPOCH)
        .unwrap();

    assert!(drain(&mut first).contains(&PlayerViewMessage::Ended {
        reason: PlayerViewEnd::LivekitChanged
    }));
    assert_eq!(second.room.name, "next");
    let asks = book.asks(1, now);
    assert_eq!(asks.len(), 1);
    assert_eq!(asks[0].publish.url, "wss://other.example.com");
    assert_eq!(closing(&mut book), ["view4"]);
}

#[test]
fn a_server_id_another_player_holds_now_starts_a_view_of_its_own() {
    let now = Instant::now();
    let mut book = Book::default();
    let mut first = join(&mut book, 4, "ada", now);
    let other = Player {
        license: Some("license:other".to_owned()),
        ..player(4)
    };
    book.join(other, caller("ada"), fresh("next"), now, Timestamp::UNIX_EPOCH)
        .unwrap();

    assert!(drain(&mut first).contains(&PlayerViewMessage::Ended {
        reason: PlayerViewEnd::Left
    }));
    let asks = book.asks(1, now);
    assert_eq!(asks.len(), 1);
    assert_eq!(asks[0].view, "next");
    assert_eq!(asks[0].license.as_deref(), Some("license:other"));
    assert_eq!(closing(&mut book), ["view4"]);
}
