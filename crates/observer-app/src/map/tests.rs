use std::net::{IpAddr, SocketAddr};

use observer_domain::map::{MapBounds, MapImagery};
use observer_domain::permissions::Permissions;
use observer_domain::schedule::{ScheduleSettings, ScheduleStatus};
use observer_store::scratch::Scratch;

use super::*;
use crate::{
    Accounts, Client, Metrics, MetricsSetup, PasswordCost, PlayersSetup, PlayersTask, Running, Servers, Setup,
};

/// The state database in a temporary folder, with the services the live map stands on.
struct Lab {
    dir: Scratch,
    db: Database,
    clock: Clock,
    supervision: Supervision,
    players: Players,
    _playing: PlayersTask,
    _running: Running,
}

impl Lab {
    async fn new() -> Self {
        let dir = Scratch::new();
        let db = dir.database().await;
        let clock = Clock::manual("2026-11-09T20:00:00Z".parse().unwrap());
        let accounts = Accounts::new(db.clone(), clock.clone(), PasswordCost::TEST)
            .await
            .unwrap();
        let data_dir = dir.path().join("data");
        let (supervision, running) = Supervision::start(
            Setup {
                servers: Servers::new(db.clone(), clock.clone()),
                db: db.clone(),
                clock: clock.clone(),
                accounts,
                data_dir: data_dir.clone(),
                panel: SocketAddr::from(([127, 0, 0, 1], 41975)),
                artifacts: data_dir.join("artifacts"),
                console_logs: data_dir.join("logs/console"),
                log: None,
            },
            |_| {},
        )
        .await
        .unwrap();
        let metrics = Metrics::open(MetricsSetup {
            path: dir.path().join("metrics.sqlite3"),
            clock: clock.clone(),
        })
        .await
        .unwrap();
        dir.closes(metrics.clone().close());
        let status = ScheduleStatus {
            settings: ScheduleSettings::default(),
            version: None,
            zone: "Europe/Paris".to_owned(),
            next: None,
            upcoming: Vec::new(),
            one_off: None,
        };
        let (players, playing) = Players::start(PlayersSetup {
            db: db.clone(),
            metrics,
            clock: clock.clone(),
            supervision: supervision.clone(),
            schedule: watch::channel(status).1,
            data_dir: data_dir.clone(),
            server_dir: data_dir.clone(),
        })
        .await
        .unwrap();
        Self {
            dir,
            db,
            clock,
            supervision,
            players,
            _playing: playing,
            _running: running,
        }
    }

    fn map(&self) -> (LiveMap, MapTask) {
        LiveMap::start(MapSetup {
            db: self.db.clone(),
            clock: self.clock.clone(),
            supervision: self.supervision.clone(),
            players: self.players.clone(),
            data_dir: self.dir.path().join("data"),
        })
    }

    /// A PNG header of `width` by `height`, written on the host, followed by some bytes.
    fn png(&self, name: &str, width: u32, height: u32) -> String {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        png.extend_from_slice(&width.to_be_bytes());
        png.extend_from_slice(&height.to_be_bytes());
        png.extend_from_slice(&[7; 1000]);
        let path = self.dir.path().join(name);
        std::fs::write(&path, png).unwrap();
        path.to_string_lossy().into_owned()
    }

    /// A PNG of `width` by `height` that decodes, written on the host.
    fn real_png(&self, name: &str, width: u32, height: u32) -> String {
        let path = self.dir.path().join(name);
        let mut encoder = png::Encoder::new(std::fs::File::create(&path).unwrap(), width, height);
        encoder.set_color(png::ColorType::Rgb);
        let mut writer = encoder.write_header().unwrap();
        writer
            .write_image_data(&vec![120; width as usize * height as usize * 3])
            .unwrap();
        writer.finish().unwrap();
        path.to_string_lossy().into_owned()
    }

    /// A JPEG header of `side` by `side`, progressive, written on the host.
    fn progressive_jpeg(&self, name: &str, side: u16) -> String {
        let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xC2, 0x00, 0x11, 0x08];
        jpeg.extend_from_slice(&side.to_be_bytes());
        jpeg.extend_from_slice(&side.to_be_bytes());
        jpeg.extend_from_slice(&[0; 64]);
        let path = self.dir.path().join(name);
        std::fs::write(&path, jpeg).unwrap();
        path.to_string_lossy().into_owned()
    }
}

/// The image's tiles once its cut in the background is over.
async fn tiles_once_cut(map: &LiveMap) -> Option<MapTiles> {
    for _ in 0..500 {
        match map.view().await.unwrap().tiles {
            Some(MapTiles::Cutting) => tokio::time::sleep(Duration::from_millis(10)).await,
            other => return other,
        }
    }
    panic!("the image was never cut");
}

fn owner() -> Caller {
    Caller {
        session_id: 1,
        user_id: 1,
        username: "ada".to_owned(),
        is_owner: true,
        permissions: Permissions::NONE,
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

fn problem(error: Error) -> serde_json::Value {
    match error {
        Error::Refused(error) => error.params["problem"].clone(),
        other => panic!("not a refusal: {other:?}"),
    }
}

#[tokio::test]
async fn an_image_on_the_host_is_copied_in_and_replaces_the_one_before() {
    let lab = Lab::new().await;
    let (map, task) = lab.map();
    let first = lab.png("atlas.png", 8192, 8192);
    let second = lab.png("satellite.png", 4096, 4096);

    let added = map.set_image(&owner(), &first).await.unwrap();
    let (kept, kind) = map.image_file().await.unwrap();
    let replaced = map.set_image(&owner(), &second).await.unwrap();
    let (now_kept, _) = map.image_file().await.unwrap();

    assert_eq!((added.width, added.height, added.bytes), (8192, 8192, 1024));
    assert_eq!(added.added_by, "ada");
    assert_eq!(kind, ImageKind::Png);
    assert!(!kept.exists(), "the first copy stays behind");
    assert!(now_kept.exists());
    assert_ne!(added.version, replaced.version);
    assert_eq!(map.view().await.unwrap().image, Some(replaced));
    map.remove_image(&owner()).await.unwrap();
    assert!(!now_kept.exists());
    assert_eq!(map.view().await.unwrap().image, None);
    task.close().await;
}

#[tokio::test]
async fn what_is_not_a_local_image_of_a_sane_size_is_refused() {
    let lab = Lab::new().await;
    let (map, task) = lab.map();
    let text = lab.dir.path().join("notes.txt");
    std::fs::write(&text, "not an image").unwrap();
    let huge = lab.png("huge.png", 20_000, 100);

    assert_eq!(
        problem(map.set_image(&owner(), "relative.png").await.unwrap_err()),
        "notLocal"
    );
    assert_eq!(
        problem(
            map.set_image(&owner(), &lab.dir.path().join("none.png").to_string_lossy())
                .await
                .unwrap_err()
        ),
        "missing"
    );
    assert_eq!(
        problem(
            map.set_image(&owner(), &text.to_string_lossy())
                .await
                .unwrap_err()
        ),
        "notAnImage"
    );
    assert_eq!(
        problem(map.set_image(&owner(), &huge).await.unwrap_err()),
        "tooLarge"
    );
    assert!(map.image_file().await.is_err());
    task.close().await;
}

#[tokio::test]
async fn settings_are_checked_before_they_are_kept() {
    let lab = Lab::new().await;
    let (map, task) = lab.map();
    let placed = MapSettings {
        imagery: MapImagery::Image,
        bounds: Some(MapBounds {
            west: -5640.0,
            east: 6470.0,
            south: -4140.0,
            north: 7970.0,
        }),
        new_hours: 5,
        veteran_hours: 50,
        every_seconds: 1,
    };

    let refused = map
        .change_settings(
            &owner(),
            MapSettings {
                veteran_hours: 5,
                ..placed.clone()
            },
        )
        .await;
    map.change_settings(&owner(), placed.clone()).await.unwrap();

    assert!(matches!(refused, Err(Error::Refused(error)) if error.code == ErrorCode::InvalidMapSettings));
    assert_eq!(map.settings().await.unwrap(), placed);
    task.close().await;
}

#[test]
fn players_go_from_the_map_once_no_position_came_for_a_lease() {
    let at: Timestamp = "2026-11-09T20:00:00Z".parse().unwrap();
    let player = MapPlayer {
        net_id: 3,
        player: Some(7),
        name: Some("kaito".to_owned()),
        label: None,
        total_ms: Some(1),
        x: 1.0,
        y: 2.0,
        z: 3.0,
        heading: 0.0,
    };
    let mut live = MapLive {
        players: vec![player],
        at: Some(at),
        waiting: 1,
        onesync: true,
    };

    assert!(!forget_stale(&mut live, at + jiff::SignedDuration::from_secs(29)));
    assert_eq!(live.players.len(), 1);
    assert!(forget_stale(&mut live, at + jiff::SignedDuration::from_secs(31)));
    assert_eq!((live.players.len(), live.waiting), (0, 0));
    assert!(!forget_stale(&mut live, at + jiff::SignedDuration::from_secs(60)));
}

#[tokio::test]
async fn the_map_counts_who_watches_it_until_they_leave() {
    let lab = Lab::new().await;
    let (map, task) = lab.map();

    let (snapshot, _, first) = map.watch();
    let (_, _, second) = map.watch();
    assert_eq!(*map.inner.watchers.subscribe().borrow(), 2);
    drop(first);
    drop(second);

    assert_eq!(*map.inner.watchers.subscribe().borrow(), 0);
    assert_eq!(snapshot.players, []);
    assert!(snapshot.onesync);
    task.close().await;
}

#[tokio::test]
async fn an_image_is_cut_into_tiles_once_and_its_tiles_go_with_it() {
    let lab = Lab::new().await;
    let (map, task) = lab.map();
    let first = lab.real_png("atlas.png", 600, 300);
    let second = lab.real_png("roads.png", 300, 300);

    let added = map.set_image(&owner(), &first).await.unwrap();
    assert_eq!(
        tiles_once_cut(&map).await,
        Some(MapTiles::Ready {
            deepest: 2,
            size: 256
        })
    );
    let (tile, kind) = map.tile_file(&added.version, 2, 2, 1).unwrap();
    assert!(tile.exists());
    assert_eq!(kind, "image/jpeg");
    assert!(map.tile_file("0bad", 2, 2, 1).is_err());
    assert!(map.tile_file(&added.version, 2, 3, 0).is_err());
    assert!(map.tile_file(&added.version, 3, 0, 0).is_err());

    let replaced = map.set_image(&owner(), &second).await.unwrap();
    assert_eq!(
        tiles_once_cut(&map).await,
        Some(MapTiles::Ready {
            deepest: 1,
            size: 256
        })
    );
    assert!(!tile.exists(), "the first image's tiles stay behind");
    assert!(map.tile_file(&added.version, 0, 0, 0).is_err());
    let (kept, _) = map.tile_file(&replaced.version, 0, 0, 0).unwrap();
    task.close().await;

    // Started again, the map takes the tiles already cut and clears what a stop left of others.
    let folder = lab.dir.path().join("data").join("map");
    let mark = folder.join(format!("tiles-{}", replaced.version)).join("mark");
    std::fs::write(&mark, "").unwrap();
    let stale = folder.join("tiles-0bad.partial");
    std::fs::create_dir_all(stale.join("0")).unwrap();
    let under_way = folder.join(format!("tiles-{}.partial", replaced.version));
    std::fs::create_dir_all(&under_way).unwrap();
    let (map, task) = lab.map();
    assert_eq!(
        tiles_once_cut(&map).await,
        Some(MapTiles::Ready {
            deepest: 1,
            size: 256
        })
    );
    assert!(mark.exists(), "the image was cut again");
    assert!(!stale.exists());
    assert!(under_way.exists(), "the cut of the image kept may be under way");

    map.remove_image(&owner()).await.unwrap();
    assert!(!kept.exists());
    assert_eq!(map.view().await.unwrap().tiles, None);
    task.close().await;
}

#[tokio::test]
async fn an_image_that_cannot_be_cut_is_said_so_and_served_whole() {
    let lab = Lab::new().await;
    let (map, task) = lab.map();
    let huge = lab.progressive_jpeg("satellite.jpg", 12_000);
    let broken = lab.png("broken.png", 2048, 2048);

    let added = map.set_image(&owner(), &huge).await.unwrap();
    assert_eq!(tiles_once_cut(&map).await, Some(MapTiles::TooLarge));
    assert!(map.tile_file(&added.version, 0, 0, 0).is_err());
    assert!(map.image_file().await.is_ok());
    map.set_image(&owner(), &broken).await.unwrap();
    assert_eq!(tiles_once_cut(&map).await, Some(MapTiles::Failed));
    task.close().await;
}

#[tokio::test]
async fn the_cut_follows_the_image_stored_whatever_order_the_changes_come_back_in() {
    let lab = Lab::new().await;
    let (map, task) = lab.map();
    let first = lab.real_png("atlas.png", 600, 300);
    map.set_image(&owner(), &first).await.unwrap();
    assert_eq!(
        tiles_once_cut(&map).await,
        Some(MapTiles::Ready {
            deepest: 2,
            size: 256
        })
    );

    // Another image stored while the cut still follows the first: the change that stored it came
    // back before an older one, or its request ended before it could follow.
    let later = lab.real_png("roads.png", 300, 300);
    let file = "map-0bad1dea.png".to_owned();
    std::fs::copy(&later, lab.dir.path().join("data").join("map").join(&file)).unwrap();
    let image = MapImage {
        width: 300,
        height: 300,
        bytes: 1,
        added_at: lab.clock.now(),
        added_by: "grace".to_owned(),
        version: "0bad1dea".to_owned(),
    };
    let server = map.server();
    lab.db
        .write(move |tx| -> Result<(), Error> { Ok(stored::save_image(tx, &server, Some((&image, &file)))?) })
        .await
        .unwrap();
    assert_eq!(
        tiles_once_cut(&map).await,
        Some(MapTiles::Ready {
            deepest: 1,
            size: 256
        })
    );
    assert!(map.tile_file("0bad1dea", 1, 0, 0).is_ok());

    // And a removal that came back last, which left no cut while an image is stored.
    map.end_cut().await;
    assert_eq!(
        tiles_once_cut(&map).await,
        Some(MapTiles::Ready {
            deepest: 1,
            size: 256
        })
    );
    task.close().await;
}

#[tokio::test]
async fn two_images_given_at_once_leave_the_tiles_of_the_one_stored() {
    let lab = Lab::new().await;
    let (map, task) = lab.map();
    let first = lab.real_png("atlas.png", 600, 300);
    let second = lab.real_png("roads.png", 300, 300);

    let owner = owner();
    for _ in 0..4 {
        let (one, two) = tokio::join!(map.set_image(&owner, &first), map.set_image(&owner, &second));
        one.unwrap();
        two.unwrap();
        let tiles = tiles_once_cut(&map).await;
        let stored = map.view().await.unwrap().image.unwrap();

        let deepest = if stored.width == 600 { 2 } else { 1 };
        assert_eq!(tiles, Some(MapTiles::Ready { deepest, size: 256 }));
        assert!(map.tile_file(&stored.version, 0, 0, 0).is_ok());
    }
    task.close().await;
}
