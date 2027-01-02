use crate::libs::audio::EngineCommand;
use crate::libs::playback::{PlaybackState, QueueOrigin};
use crate::libs::track::Track;
use crate::plugins::config::Repeat;

fn make_track(id: &str) -> Track {
    Track {
        id: id.to_string(),
        path: format!("/music/{}.mp3", id),
        title: format!("Track {}", id),
        album: "Album".to_string(),
        album_artist: "Artist".to_string(),
        album_artist_sort: "Artist".to_string(),
        artists: vec!["Artist".to_string()],
        genres: vec![],
        year: Some(2025),
        duration: 180,
        track_no: None,
        track_of: None,
        disk_no: None,
        disk_of: None,
        is_compilation: false,
    }
}

#[test]
fn start_next_previous_and_repeat_modes() {
    let mut state = PlaybackState::new(1.0, false, Some(1.0), Repeat::None, false);
    let tracks = vec![make_track("1"), make_track("2"), make_track("3")];

    let cmds = state.start(tracks.clone(), Some("1".into()), QueueOrigin::Library);
    assert!(matches!(
        cmds.as_slice(),
        [EngineCommand::Load { autoplay: true, .. }]
    ));
    assert_eq!(state.current_track().unwrap().id, "1");
    assert!(state.is_playing());

    let cmds = state.next();
    assert!(matches!(
        cmds.as_slice(),
        [EngineCommand::Load { autoplay: true, .. }]
    ));
    assert_eq!(state.current_track().unwrap().id, "2");

    state.set_current_time_from_engine(12.0);
    let cmds = state.previous();
    assert!(matches!(
        cmds.as_slice(),
        [EngineCommand::Seek(t), EngineCommand::Play] if *t == 0.0
    ));
    assert_eq!(state.current_track().unwrap().id, "2");
    assert_eq!(state.current_time(), 0.0);

    let _ = state.previous();
    assert_eq!(state.current_track().unwrap().id, "1");

    let _ = state.next();
    let _ = state.next();
    assert_eq!(state.current_track().unwrap().id, "3");

    let cmds = state.next();
    assert!(matches!(cmds.as_slice(), [EngineCommand::Stop]));
    assert!(state.current_track().is_none());
    assert!(!state.is_playing());

    let _ = state.start(tracks, Some("3".into()), QueueOrigin::Library);
    assert!(matches!(state.toggle_repeat(), Repeat::All));
    let _ = state.next();
    assert_eq!(state.current_track().unwrap().id, "1");

    assert!(matches!(state.toggle_repeat(), Repeat::One));
    let cmds = state.next();
    assert!(matches!(
        cmds.as_slice(),
        [EngineCommand::Seek(t), EngineCommand::Play] if *t == 0.0
    ));
    assert_eq!(state.current_track().unwrap().id, "1");

    assert!(matches!(state.toggle_repeat(), Repeat::None));
}

#[test]
fn shuffle_preserves_current_track_and_newly_queued_tracks() {
    let mut state = PlaybackState::new(1.0, false, Some(1.0), Repeat::None, false);
    let tracks = vec![
        make_track("1"),
        make_track("2"),
        make_track("3"),
        make_track("4"),
    ];

    let _ = state.start(tracks, Some("2".into()), QueueOrigin::Library);
    assert!(state.toggle_shuffle());
    assert_eq!(state.snapshot().queue_cursor, Some(0));
    assert_eq!(state.current_track().unwrap().id, "2");

    state.add_to_queue(vec![make_track("5")]);
    assert_eq!(state.snapshot().queue.len(), 5);

    assert!(!state.toggle_shuffle());
    assert_eq!(state.current_track().unwrap().id, "2");
    assert_eq!(state.snapshot().queue.len(), 5);
    assert!(state.snapshot().queue.iter().any(|t| t.id == "5"));
}

#[test]
fn add_to_empty_queue_then_play_loads_track() {
    let mut state = PlaybackState::new(1.0, false, Some(1.0), Repeat::None, false);
    state.add_to_queue(vec![make_track("1")]);
    assert_eq!(state.snapshot().queue_cursor, Some(0));

    let cmds = state.play();
    assert!(matches!(
        cmds.as_slice(),
        [EngineCommand::Load { autoplay: true, .. }]
    ));
    assert!(state.is_playing());
}

#[test]
fn queue_mutations_remove_clear_and_reorder() {
    let mut state = PlaybackState::new(1.0, false, Some(1.0), Repeat::None, false);
    let tracks = vec![make_track("1"), make_track("2"), make_track("3")];
    let _ = state.start(tracks, Some("1".into()), QueueOrigin::Library);

    state.add_next_in_queue(vec![make_track("4")]);
    let snap = state.snapshot();
    let ids: Vec<_> = snap.queue.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, vec!["1", "4", "2", "3"]);

    state.remove_from_queue(0);
    let snap = state.snapshot();
    let ids: Vec<_> = snap.queue.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, vec!["1", "2", "3"]);

    state.set_queue(vec![make_track("3"), make_track("1"), make_track("2")]);
    assert_eq!(state.snapshot().queue_cursor, Some(1));
    assert_eq!(state.current_track().unwrap().id, "1");

    state.clear_queue();
    assert_eq!(state.snapshot().queue.len(), 2);
    assert_eq!(state.current_track().unwrap().id, "1");
}

#[test]
fn start_with_missing_track_id_is_noop() {
    let mut state = PlaybackState::new(1.0, false, Some(1.0), Repeat::None, false);
    let cmds = state.start(
        vec![make_track("1")],
        Some("does-not-exist".into()),
        QueueOrigin::Library,
    );
    assert!(cmds.is_empty());
    assert!(state.current_track().is_none());
}
