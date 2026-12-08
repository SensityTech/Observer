use std::net::IpAddr;

use observer_domain::permissions::Permissions;
use observer_fxserver::views::{RecordKind, encode_record, records};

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

fn ids(net_id: u32) -> (String, String) {
    (format!("view{net_id}"), format!("{net_id:032}"))
}

fn join(book: &mut Book, net_id: u32, username: &str, now: Instant) -> Joined {
    book.join(
        player(net_id),
        caller(username),
        ids(net_id),
        now,
        Timestamp::UNIX_EPOCH,
    )
    .unwrap()
}

fn feed(view: &str, state: FeedState, kinds: &[RecordKind]) -> Feed {
    let mut bytes = Vec::new();
    for (at, kind) in kinds.iter().enumerate() {
        bytes.extend(encode_record(*kind, i64::try_from(at).unwrap(), &[7; 4]));
    }
    Feed {
        view: view.to_owned(),
        state,
        reason: None,
        gap: false,
        records: records(&Bytes::from(bytes)).unwrap(),
    }
}

fn drain(joined: &mut Joined) -> Vec<Packet> {
    let mut packets = Vec::new();
    while let Ok(packet) = joined.feed.try_recv() {
        packets.push(packet);
    }
    packets
}

fn kinds(packets: &[Packet]) -> Vec<u8> {
    packets
        .iter()
        .filter_map(|packet| match packet {
            Packet::Record(bytes) => Some(bytes[0]),
            Packet::Message(_) => None,
        })
        .collect()
}

#[test]
fn a_second_viewer_joins_the_view_under_way_rather_than_asking_the_game_again() {
    let now = Instant::now();
    let mut book = Book::default();
    join(&mut book, 4, "ada", now);
    let second = join(&mut book, 4, "grace", now);

    assert_eq!(book.asks(1, now).len(), 1);
    assert_eq!(
        second.backlog[1],
        Packet::Message(PlayerViewMessage::Viewers { count: 2 })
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
        .join(player(4), caller("ada"), ids(4), now, Timestamp::UNIX_EPOCH)
        .err()
        .unwrap();
    assert_eq!(refused.code, ErrorCode::TooManyViews);
    assert_eq!(refused.params["max"], 3);

    for _ in 1..MAX_VIEWERS {
        join(&mut book, 1, "grace", now);
    }
    let refused = book
        .join(player(1), caller("ada"), ids(1), now, Timestamp::UNIX_EPOCH)
        .err()
        .unwrap();
    assert_eq!(refused.code, ErrorCode::TooManyViewers);
}

#[test]
fn who_joins_gets_the_settings_and_the_frames_since_the_last_key_frame() {
    let now = Instant::now();
    let mut book = Book::default();
    let mut first = join(&mut book, 4, "ada", now);
    book.asks(1, now);
    book.apply(
        vec![feed(
            "view4",
            FeedState::Live,
            &[
                RecordKind::Settings,
                RecordKind::Frame,
                RecordKind::KeyFrame,
                RecordKind::Frame,
                RecordKind::KeyFrame,
                RecordKind::Frame,
            ],
        )],
        now,
    );
    // A frame before any key frame decodes to nothing: it goes nowhere.
    assert_eq!(kinds(&drain(&mut first)), [2, 1, 0, 1, 0]);
    assert_eq!(drain(&mut first), []);

    let second = join(&mut book, 4, "grace", now);
    assert_eq!(
        second.backlog[0],
        Packet::Message(PlayerViewMessage::State {
            state: PlayerViewState::Live
        })
    );
    assert_eq!(kinds(&second.backlog), [2, 1, 0]);
}

#[test]
fn after_records_were_dropped_frames_wait_for_the_next_key_frame() {
    let now = Instant::now();
    let mut book = Book::default();
    let mut joined = join(&mut book, 4, "ada", now);
    book.asks(1, now);
    book.apply(
        vec![feed(
            "view4",
            FeedState::Live,
            &[RecordKind::Settings, RecordKind::KeyFrame],
        )],
        now,
    );
    drain(&mut joined);
    let mut gap = feed(
        "view4",
        FeedState::Live,
        &[RecordKind::Frame, RecordKind::KeyFrame, RecordKind::Frame],
    );
    gap.gap = true;
    book.apply(vec![gap], now);

    assert_eq!(kinds(&drain(&mut joined)), [1, 0]);
}

#[test]
fn a_view_stalls_without_records_and_ends_when_the_game_never_answers() {
    let start = Instant::now();
    let mut book = Book::default();
    let mut silent = join(&mut book, 1, "ada", start);
    let mut live = join(&mut book, 2, "ada", start);
    book.asks(1, start);
    book.apply(
        vec![feed("view2", FeedState::Live, &[RecordKind::KeyFrame])],
        start,
    );
    drain(&mut live);

    book.tick(start + STALL_AFTER);
    assert!(
        drain(&mut live).contains(&Packet::Message(PlayerViewMessage::State {
            state: PlayerViewState::Stalled
        }))
    );
    book.tick(start + ANSWER_WITHIN);
    assert!(
        drain(&mut silent).contains(&Packet::Message(PlayerViewMessage::Ended {
            reason: PlayerViewEnd::NoAnswer
        }))
    );
    assert_eq!(book.asks(1, start + ANSWER_WITHIN).len(), 1);
}

#[test]
fn a_view_ends_at_its_longest_length() {
    let start = Instant::now();
    let mut book = Book::default();
    let mut joined = join(&mut book, 1, "ada", start);
    book.asks(1, start);
    book.apply(
        vec![feed("view1", FeedState::Live, &[RecordKind::KeyFrame])],
        start,
    );
    let later = start + Duration::from_secs(60);
    let ask = &book.asks(1, later)[0];
    assert_eq!(
        ask.for_ms,
        u64::try_from(LENGTH.saturating_sub(Duration::from_secs(60)).as_millis()).unwrap()
    );

    book.apply(
        vec![feed("view1", FeedState::Live, &[RecordKind::Frame])],
        start + LENGTH,
    );
    book.tick(start + LENGTH);
    assert!(
        drain(&mut joined).contains(&Packet::Message(PlayerViewMessage::Ended {
            reason: PlayerViewEnd::TimeUp
        }))
    );
    assert_eq!(book.asks(1, start + LENGTH), []);
}

#[test]
fn the_end_the_game_reports_reaches_every_viewer_and_their_audit() {
    let now = Instant::now();
    let mut book = Book::default();
    let mut joined = join(&mut book, 4, "ada", now);
    book.asks(1, now);
    let mut ended = feed("view4", FeedState::Ended, &[]);
    ended.reason = Some(FeedEnd::Left);
    book.apply(vec![ended], now);

    assert!(
        drain(&mut joined).contains(&Packet::Message(PlayerViewMessage::Ended {
            reason: PlayerViewEnd::Left
        }))
    );
    let left = book.leave(joined.viewer, now + Duration::from_secs(42)).unwrap();
    assert_eq!(left.reason, Some(PlayerViewEnd::Left));
    assert_eq!(left.seconds, 42);
    assert_eq!(left.caller.username, "ada");
    book.tick(now + Duration::from_secs(42));
    assert!(book.is_empty());
}

#[test]
fn a_view_nobody_watches_lingers_then_goes() {
    let now = Instant::now();
    let mut book = Book::default();
    let joined = join(&mut book, 4, "ada", now);
    let left = book.leave(joined.viewer, now).unwrap();
    assert_eq!(left.reason, None);

    book.tick(now + LINGER - Duration::from_millis(1));
    assert_eq!(book.asks(1, now).len(), 1);
    let back = join(&mut book, 4, "ada", now + LINGER - Duration::from_millis(1));
    assert_eq!(back.backlog.len(), 2);
    book.leave(back.viewer, now + LINGER);
    book.tick(now + LINGER * 2);
    assert!(book.is_empty());
}

#[test]
fn a_restart_of_the_server_ends_the_views_of_the_start_before() {
    let now = Instant::now();
    let mut book = Book::default();
    let mut joined = join(&mut book, 4, "ada", now);
    assert_eq!(book.asks(1, now).len(), 1);

    assert_eq!(book.asks(2, now), []);
    assert!(
        drain(&mut joined).contains(&Packet::Message(PlayerViewMessage::Ended {
            reason: PlayerViewEnd::ServerStopped
        }))
    );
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
    book.join(
        other,
        caller("ada"),
        ("next".into(), "t".repeat(32)),
        now,
        Timestamp::UNIX_EPOCH,
    )
    .unwrap();

    assert!(
        drain(&mut first).contains(&Packet::Message(PlayerViewMessage::Ended {
            reason: PlayerViewEnd::Left
        }))
    );
    let asks = book.asks(1, now);
    assert_eq!(asks.len(), 1);
    assert_eq!(asks[0].view, "next");
    assert_eq!(asks[0].license.as_deref(), Some("license:other"));
}

#[test]
fn a_frame_and_a_key_frame_are_told_apart_by_their_first_byte() {
    let frame = Packet::Record(Bytes::from(encode_record(RecordKind::Frame, 0, &[])));
    let key = Packet::Record(Bytes::from(encode_record(RecordKind::KeyFrame, 0, &[])));
    assert!(frame.is_frame() && !frame.is_key_frame());
    assert!(key.is_key_frame() && !key.is_frame());
}
