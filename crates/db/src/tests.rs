use std::path::PathBuf;

use cadence_definitions::SortDirection;

use metadata::{SUPPORTED_AUDIO_EXTENSIONS, is_supported_audio_path};
use model::{NewTrack, QueueRecord, SortField, TrackFilter};

use crate::*;

#[test]
fn test_supported_audio_extensions_and_path_check() {
    assert!(SUPPORTED_AUDIO_EXTENSIONS.contains(&"mp3"));
    assert!(SUPPORTED_AUDIO_EXTENSIONS.contains(&"flac"));
    assert!(SUPPORTED_AUDIO_EXTENSIONS.contains(&"ogg"));

    assert!(is_supported_audio_path("song.mp3"));
    assert!(is_supported_audio_path("artist/track.FLAC"));
    assert!(is_supported_audio_path("/music/album/01.opus"));
    assert!(!is_supported_audio_path("image.jpg"));
    assert!(!is_supported_audio_path("notes.txt"));
    assert!(!is_supported_audio_path("file_without_ext"));
}

#[tokio::test]
async fn test_database_lifecycle_and_pagination() {
    let db = LibraryDatabase::in_memory()
        .await
        .expect("Failed to create in-memory db");

    // Insert test tracks
    for i in 1..=105 {
        let track = NewTrack {
            file_path: format!("/music/track_{:03}.flac", i),
            title: format!("Song {:03}", i),
            artist: if i % 2 == 0 {
                "Artist Beta".to_string()
            } else {
                "Artist Alpha".to_string()
            },
            album: if i <= 50 {
                "Album One".to_string()
            } else {
                "Album Two".to_string()
            },
            genre: Some("Electronic".to_string()),
            duration_ms: (i as u64) * 2000,
            track_num: Some(i as u32),
            year: Some(2000),
            ..Default::default()
        };
        db.insert_or_update_track(&track)
            .await
            .expect("Failed to insert track");
    }

    // Test total count
    let total = db.get_total_track_count(None).await.expect("Count failed");
    assert_eq!(total, 105);

    // Test filtered count
    let alpha_filter = TrackFilter::parse("Alpha");
    let alpha_count = db
        .get_total_track_count(Some(&alpha_filter))
        .await
        .expect("Filter count failed");
    assert_eq!(alpha_count, 53); // odd numbers from 1 to 105

    // Scoped album filter is exact (not a substring of title/artist)
    let album_one = TrackFilter::parse("album:\"Album One\"");
    let album_one_count = db
        .get_total_track_count(Some(&album_one))
        .await
        .expect("Album filter count failed");
    assert_eq!(album_one_count, 50);

    let album_rows = db
        .get_all_track_rows_filtered(
            Some(&album_one),
            SortField::TrackNum,
            SortDirection::Ascending,
        )
        .await
        .expect("Album rows failed");
    assert_eq!(album_rows.len(), 50);
    assert!(album_rows.iter().all(|t| t.album.as_ref() == "Album One"));

    // Year filter binds an integer column through a text placeholder.
    let year_filter = TrackFilter::parse("year:2000");
    assert_eq!(
        db.get_total_track_count(Some(&year_filter)).await.unwrap(),
        105
    );

    // Test window pagination (limit 20, offset 0)
    let page1 = db
        .get_track_rows_window(0, 20, None, SortField::Title, SortDirection::Ascending)
        .await
        .expect("Window failed");
    assert_eq!(page1.len(), 20);
    assert_eq!(page1[0].title, "Song 001");
    assert_eq!(page1[19].title, "Song 020");

    // Test second page (limit 20, offset 20)
    let page2 = db
        .get_track_rows_window(20, 20, None, SortField::Title, SortDirection::Ascending)
        .await
        .expect("Window failed");
    assert_eq!(page2.len(), 20);
    assert_eq!(page2[0].title, "Song 021");

    // Test last partial page (offset 100, limit 20 -> 5 tracks)
    let page6 = db
        .get_track_rows_window(100, 20, None, SortField::Title, SortDirection::Ascending)
        .await
        .expect("Window failed");
    assert_eq!(page6.len(), 5);

    // Test album aggregation
    let albums = db.get_albums().await.expect("Albums failed");
    assert!(!albums.is_empty());

    // Test artist aggregation
    let artists = db.get_artists().await.expect("Artists failed");
    assert_eq!(artists.len(), 2);
}

#[tokio::test]
async fn test_album_grouping_and_compilations() {
    let db = LibraryDatabase::in_memory()
        .await
        .expect("Failed to create in-memory db");

    // Compilation album with different track artists, no album_artist set
    let compilation_tracks = vec![
        NewTrack {
            file_path: "/music/comp_01.mp3".to_string(),
            title: "Summer Beat".to_string(),
            artist: "DJ Sol".to_string(),
            album_artist: None,
            album: "Summer Vibes 2024".to_string(),
            duration_ms: 180000,
            track_num: Some(1),
            year: Some(2024),
            ..Default::default()
        },
        NewTrack {
            file_path: "/music/comp_02.mp3".to_string(),
            title: "Ocean Waves".to_string(),
            artist: "Aqua Sound".to_string(),
            album_artist: None,
            album: "Summer Vibes 2024".to_string(),
            duration_ms: 210000,
            track_num: Some(2),
            year: Some(2024),
            ..Default::default()
        },
        NewTrack {
            file_path: "/music/comp_03.mp3".to_string(),
            title: "Sunset Glow".to_string(),
            artist: "Chill Master".to_string(),
            album_artist: None,
            album: "Summer Vibes 2024".to_string(),
            duration_ms: 195000,
            track_num: Some(3),
            year: Some(2024),
            ..Default::default()
        },
    ];

    for t in &compilation_tracks {
        db.insert_or_update_track(t)
            .await
            .expect("Insert track failed");
    }

    // Single-artist album
    let solo_tracks = vec![
        NewTrack {
            file_path: "/music/solo_01.mp3".to_string(),
            title: "Intro".to_string(),
            artist: "Luna".to_string(),
            album_artist: Some("Luna".to_string()),
            album: "Moonlight".to_string(),
            duration_ms: 120000,
            track_num: Some(1),
            year: Some(2022),
            ..Default::default()
        },
        NewTrack {
            file_path: "/music/solo_02.mp3".to_string(),
            title: "Starry Night".to_string(),
            artist: "Luna".to_string(),
            album_artist: Some("Luna".to_string()),
            album: "Moonlight".to_string(),
            duration_ms: 240000,
            track_num: Some(2),
            year: Some(2022),
            ..Default::default()
        },
    ];

    for t in &solo_tracks {
        db.insert_or_update_track(t)
            .await
            .expect("Insert track failed");
    }

    let albums = db.get_albums().await.expect("get_albums failed");
    assert_eq!(albums.len(), 2, "Should have exactly 2 aggregated albums");

    let comp_album = albums
        .iter()
        .find(|a| a.album.as_ref() == "Summer Vibes 2024")
        .unwrap();
    assert_eq!(comp_album.track_count, 3);
    assert_eq!(comp_album.artist.as_ref(), "Various Artists");
    assert_eq!(comp_album.year, Some(2024));
    assert!(comp_album.cover_track_id.is_some());

    let solo_album = albums
        .iter()
        .find(|a| a.album.as_ref() == "Moonlight")
        .unwrap();
    assert_eq!(solo_album.track_count, 2);
    assert_eq!(solo_album.artist.as_ref(), "Luna");
    assert_eq!(solo_album.year, Some(2022));
}

#[tokio::test]
async fn test_extra_metadata_tags_persistence() {
    let db = LibraryDatabase::in_memory()
        .await
        .expect("Failed to create in-memory db");

    let track = NewTrack {
        file_path: "/music/classical_01.flac".to_string(),
        title: "Symphony No. 5 in C Minor, Op. 67: I. Allegro con brio".to_string(),
        artist: "Vienna Philharmonic".to_string(),
        album_artist: Some("Ludwig van Beethoven".to_string()),
        album: "Beethoven: The Symphonies".to_string(),
        genre: Some("Classical".to_string()),
        duration_ms: 432000,
        track_num: Some(1),
        disc_num: Some(2),
        year: Some(1975),
        composer: Some("Ludwig van Beethoven".to_string()),
        label: Some("Deutsche Grammophon".to_string()),
        musicbrainz_track_id: Some("9b48c4fa-4d64-4e78-9e6b-0b5c1ec824c1".to_string()),
        musicbrainz_artist_id: Some("1f9a2795-2ec3-4412-b250-9d0071582216".to_string()),
        musicbrainz_album_id: Some("d8329ecb-3e58-450f-a4ec-4f123c52a925".to_string()),
    };

    let id = db
        .insert_or_update_track(&track)
        .await
        .expect("Insert track failed");
    let fetched = db
        .get_track_by_id(id)
        .await
        .expect("Query failed")
        .expect("Track not found");

    assert_eq!(fetched.title, track.title);
    assert_eq!(
        fetched.album_artist,
        Some("Ludwig van Beethoven".to_string())
    );
    assert_eq!(fetched.disc_num, Some(2));
    assert_eq!(fetched.year, Some(1975));
    assert_eq!(fetched.composer, Some("Ludwig van Beethoven".to_string()));
    assert_eq!(fetched.label, Some("Deutsche Grammophon".to_string()));
    assert_eq!(
        fetched.musicbrainz_track_id,
        Some("9b48c4fa-4d64-4e78-9e6b-0b5c1ec824c1".to_string())
    );
    assert_eq!(
        fetched.musicbrainz_artist_id,
        Some("1f9a2795-2ec3-4412-b250-9d0071582216".to_string())
    );
    assert_eq!(
        fetched.musicbrainz_album_id,
        Some("d8329ecb-3e58-450f-a4ec-4f123c52a925".to_string())
    );
}

#[tokio::test]
async fn test_library_folders_and_clear_tracks() {
    let db = LibraryDatabase::in_memory()
        .await
        .expect("Failed to create in-memory db");

    // Initially empty
    let folders = db.get_library_folders().await.expect("get folders failed");
    assert!(folders.is_empty());

    // Add folders
    let added = db
        .add_library_folder("/home/user/Music")
        .await
        .expect("add folder failed");
    assert!(added);
    let added_dup = db
        .add_library_folder("/home/user/Music")
        .await
        .expect("add dup failed");
    assert!(!added_dup); // Ignored due to UNIQUE constraint
    db.add_library_folder("/mnt/external/Audio")
        .await
        .expect("add 2nd folder failed");

    let folders = db.get_library_folders().await.expect("get folders failed");
    assert_eq!(folders.len(), 2);
    assert!(folders.contains(&"/home/user/Music".to_string()));
    assert!(folders.contains(&"/mnt/external/Audio".to_string()));

    // Remove folder
    let removed = db
        .remove_library_folder("/home/user/Music")
        .await
        .expect("remove failed");
    assert!(removed);
    let folders = db.get_library_folders().await.expect("get folders failed");
    assert_eq!(folders.len(), 1);
    assert_eq!(folders[0], "/mnt/external/Audio");

    // Insert track and verify clear_all_tracks
    let track = NewTrack {
        file_path: "/mnt/external/Audio/test.mp3".to_string(),
        title: "Test".to_string(),
        artist: "Test Artist".to_string(),
        album: "Test Album".to_string(),
        genre: None,
        duration_ms: 60000,
        ..Default::default()
    };
    db.insert_or_update_track(&track)
        .await
        .expect("insert track failed");
    assert_eq!(db.get_total_track_count(None).await.unwrap(), 1);

    let cleared = db.clear_all_tracks().await.expect("clear failed");
    assert_eq!(cleared, 1);
    assert_eq!(db.get_total_track_count(None).await.unwrap(), 0);
}

#[tokio::test]
#[cfg(unix)]
async fn test_scan_directory_symlink_traversal() {
    let base_temp = std::env::temp_dir().join(format!(
        "melody_test_scan_{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let real_dir = base_temp.join("real_music");
    let scan_dir = base_temp.join("library_root");
    let _ = std::fs::create_dir_all(&real_dir);
    let _ = std::fs::create_dir_all(&scan_dir);

    // Create a symlink to real_dir inside scan_dir
    let symlinked_folder = scan_dir.join("symlinked_artists");
    std::os::unix::fs::symlink(&real_dir, &symlinked_folder).expect("symlink creation failed");

    // Put a dummy audio file in real_dir
    let track_path = real_dir.join("song.mp3");
    std::fs::write(&track_path, b"test audio content").expect("write failed");

    let db = LibraryDatabase::in_memory()
        .await
        .expect("Failed to create in-memory db");

    let summary = db
        .scan_directory(&scan_dir, None::<fn(usize, usize)>)
        .await
        .expect("Scan directory failed");

    // The file inside the symlinked directory was traversed and processed
    assert!(summary.scanned_files >= 1);

    let _ = std::fs::remove_dir_all(&base_temp);
}

#[tokio::test]
async fn test_scan_directories_progress_callback() {
    let base_temp = std::env::temp_dir().join(format!(
        "melody_test_progress_{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let dir1 = base_temp.join("folder1");
    let dir2 = base_temp.join("folder2");
    let _ = std::fs::create_dir_all(&dir1);
    let _ = std::fs::create_dir_all(&dir2);

    std::fs::write(dir1.join("song1.mp3"), b"audio").unwrap();
    std::fs::write(dir1.join("song2.flac"), b"audio").unwrap();
    std::fs::write(dir2.join("song3.ogg"), b"audio").unwrap();

    let db = LibraryDatabase::in_memory()
        .await
        .expect("Failed to create in-memory db");

    let progress_events = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let progress_clone = progress_events.clone();

    let summary = db
        .scan_directories(
            &[&dir1, &dir2],
            Some(move |cur, tot| {
                progress_clone.lock().unwrap().push((cur, tot));
            }),
        )
        .await
        .expect("scan_directories failed");

    assert_eq!(summary.scanned_files, 3);
    let events = progress_events.lock().unwrap().clone();
    assert!(!events.is_empty());
    // Initial event reports (0, 3)
    assert_eq!(events[0], (0, 3));
    // Final event reports (3, 3)
    assert_eq!(events.last().copied(), Some((3, 3)));

    let _ = std::fs::remove_dir_all(&base_temp);
}

#[tokio::test]
async fn test_playlist_file_references() {
    let db = LibraryDatabase::in_memory()
        .await
        .expect("Failed to create in-memory db");

    // Initially empty
    assert!(db.get_playlists().await.unwrap().is_empty());

    let id = db
        .upsert_playlist_file("/playlists/Chill.m3u8", "Chill", 3)
        .await
        .expect("upsert failed");
    assert!(id > 0);

    // Upsert same path refreshes count/name rather than duplicating
    db.upsert_playlist_file("/playlists/Chill.m3u8", "Chill Vibes", 4)
        .await
        .expect("re-upsert failed");
    let playlists = db.get_playlists().await.unwrap();
    assert_eq!(playlists.len(), 1);
    assert_eq!(playlists[0].name, "Chill Vibes");
    assert_eq!(playlists[0].track_count, 4);
    assert_eq!(playlists[0].tracks_label, "4 tracks");

    // Rename by id
    assert!(db.rename_playlist_file(id, "Focus").await.unwrap());
    assert_eq!(db.get_playlists().await.unwrap()[0].name, "Focus");

    // Path -> id resolution (only indexed tracks match)
    let track = NewTrack {
        file_path: "/music/a.flac".to_string(),
        title: "A".to_string(),
        artist: "Artist".to_string(),
        album: "Album".to_string(),
        duration_ms: 1000,
        ..Default::default()
    };
    db.insert_or_update_track(&track).await.unwrap();

    let map = db
        .get_track_ids_by_paths(&[
            "/music/a.flac".to_string(),
            "/music/missing.flac".to_string(),
        ])
        .await
        .unwrap();
    assert_eq!(map.len(), 1);
    assert!(map.contains_key("/music/a.flac"));

    // Remove reference
    assert!(db.remove_playlist_file(id).await.unwrap());
    assert!(db.get_playlists().await.unwrap().is_empty());

    // Removing a track does not touch playlist references
    db.upsert_playlist_file("/playlists/Keep.m3u8", "Keep", 1)
        .await
        .unwrap();
    db.clear_all_tracks().await.unwrap();
    assert_eq!(db.get_playlists().await.unwrap().len(), 1);
}

#[tokio::test]
async fn test_playback_queue_persistence() {
    let db = LibraryDatabase::in_memory()
        .await
        .expect("Failed to create in-memory db");

    let mut ids = Vec::new();
    for i in 1..=3 {
        let track = NewTrack {
            file_path: format!("/music/queue_{}.flac", i),
            title: format!("Queue Song {}", i),
            artist: "Artist".to_string(),
            album: "Album".to_string(),
            duration_ms: 1000 * i as u64,
            ..Default::default()
        };
        ids.push(db.insert_or_update_track(&track).await.unwrap());
    }

    let record = QueueRecord {
        id: 1,
        name: "My Queue".to_string(),
        current: 0,
        source_kind: "manual".to_string(),
        source_value: None,
        source_playlist: None,
        track_count: 0,
    };
    db.upsert_queue(&record).await.unwrap();
    db.replace_queue_tracks(1, &ids).await.unwrap();
    db.set_active_queue_id(Some(1)).await.unwrap();

    let queues = db.list_queues().await.unwrap();
    assert_eq!(queues.len(), 1);
    assert_eq!(queues[0].name, "My Queue");
    assert_eq!(queues[0].track_count, 3);

    let tracks = db.load_queue_tracks(1).await.unwrap();
    assert_eq!(tracks.len(), 3);
    assert_eq!(tracks[0].id, ids[0]);
    assert_eq!(tracks[2].id, ids[2]);

    assert_eq!(db.get_active_queue_id().await.unwrap(), Some(1));

    // Cursor updates persist.
    db.set_queue_current(1, 2).await.unwrap();
    let queues = db.list_queues().await.unwrap();
    assert_eq!(queues[0].current, 2);

    // Replacing membership rewrites ordering.
    db.replace_queue_tracks(1, &[ids[2], ids[1], ids[0]])
        .await
        .unwrap();
    let tracks = db.load_queue_tracks(1).await.unwrap();
    assert_eq!(tracks[0].id, ids[2]);

    // Large memberships span multiple insert chunks without losing order.
    let big: Vec<i64> = (0..650).map(|i| ids[i % ids.len()]).collect();
    db.replace_queue_tracks(1, &big).await.unwrap();
    let tracks = db.load_queue_tracks(1).await.unwrap();
    assert_eq!(tracks.len(), big.len());
    for (pos, track) in tracks.iter().enumerate() {
        assert_eq!(track.id, big[pos], "order preserved at position {pos}");
    }

    // Deletion clears the queue and can clear the active selection.
    db.delete_queue(1).await.unwrap();
    db.set_active_queue_id(None).await.unwrap();
    assert!(db.list_queues().await.unwrap().is_empty());
    assert_eq!(db.get_active_queue_id().await.unwrap(), None);

    // Deleting all other queues retains only the kept queue and its tracks.
    for qid in 1..=3 {
        let rec = QueueRecord {
            id: qid,
            name: format!("Queue {qid}"),
            current: 0,
            source_kind: "manual".to_string(),
            source_value: None,
            source_playlist: None,
            track_count: 1,
        };
        db.upsert_queue(&rec).await.unwrap();
        db.replace_queue_tracks(qid, &[ids[(qid - 1) as usize]])
            .await
            .unwrap();
    }
    db.delete_other_queues(2).await.unwrap();
    let remaining = db.list_queues().await.unwrap();
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].id, 2);
    let remaining_tracks = db.load_queue_tracks(2).await.unwrap();
    assert_eq!(remaining_tracks.len(), 1);
    assert_eq!(remaining_tracks[0].id, ids[1]);
    assert!(db.load_queue_tracks(1).await.unwrap().is_empty());
    assert!(db.load_queue_tracks(3).await.unwrap().is_empty());
}

#[tokio::test]
async fn test_insert_track_with_non_utf8_and_null_bytes() {
    let db = LibraryDatabase::in_memory()
        .await
        .expect("Failed to create in-memory db");

    // Construct a title with CP1252 / invalid UTF-8 byte (0x92 = right single quote in CP1252) and null byte
    let raw_bytes = b"the 8 o\x92clock\x00 news is going crazy";
    let sanitized = metadata::sanitize_tag_bytes(raw_bytes);
    assert_eq!(sanitized, "the 8 o’clock news is going crazy");

    let track = NewTrack {
        file_path: "/music/test_track\x00.wav".to_string(),
        title: sanitized,
        artist: "KRAL".to_string(),
        album: "全部大コンピ, Vol.05".to_string(),
        duration_ms: 180000,
        ..Default::default()
    };

    // Both single insert and batch insert must succeed without "TEXT value contains invalid UTF-8"
    let id = db
        .insert_or_update_track(&track)
        .await
        .expect("Single insert failed");
    assert!(id > 0);

    let batch = vec![track.clone()];
    let inserted = db
        .insert_tracks_batch(&batch)
        .await
        .expect("Batch insert failed");
    assert_eq!(inserted, 1);
}

#[tokio::test]
async fn test_filter_new_paths() {
    let db = LibraryDatabase::in_memory()
        .await
        .expect("in-memory db should initialize");

    let p1 = "/music/existing1.flac";
    let p2 = "/music/existing2.mp3";
    let p3 = "/music/brand_new.opus";

    let track1 = NewTrack {
        file_path: p1.to_string(),
        title: "Track 1".to_string(),
        artist: "Artist".to_string(),
        album_artist: None,
        album: "Album".to_string(),
        genre: None,
        duration_ms: 180_000,
        track_num: Some(1),
        disc_num: Some(1),
        year: Some(2025),
        composer: None,
        label: None,
        musicbrainz_track_id: None,
        musicbrainz_artist_id: None,
        musicbrainz_album_id: None,
    };

    let track2 = NewTrack {
        file_path: p2.to_string(),
        title: "Track 2".to_string(),
        artist: "Artist".to_string(),
        album_artist: None,
        album: "Album".to_string(),
        genre: None,
        duration_ms: 200_000,
        track_num: Some(2),
        disc_num: Some(1),
        year: Some(2025),
        composer: None,
        label: None,
        musicbrainz_track_id: None,
        musicbrainz_artist_id: None,
        musicbrainz_album_id: None,
    };

    db.insert_tracks_batch(&[track1, track2])
        .await
        .expect("batch insert");

    let test_paths = vec![PathBuf::from(p1), PathBuf::from(p2), PathBuf::from(p3)];

    let new_only = db
        .filter_new_paths(&test_paths)
        .await
        .expect("filter_new_paths");
    assert_eq!(new_only.len(), 1);
    assert_eq!(new_only[0], PathBuf::from(p3));
}

#[tokio::test]
async fn test_scan_directories_new_skips_existing_files() {
    let base_temp = std::env::temp_dir().join(format!(
        "melody_test_scan_new_{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = std::fs::create_dir_all(&base_temp);

    let song1 = base_temp.join("song1.mp3");
    let song2 = base_temp.join("song2.mp3");
    std::fs::write(&song1, b"audio 1").unwrap();

    let db = LibraryDatabase::in_memory().await.unwrap();

    let track1 = NewTrack {
        file_path: song1.to_string_lossy().to_string(),
        title: "Song 1".to_string(),
        artist: "Artist".to_string(),
        album_artist: None,
        album: "Album".to_string(),
        genre: None,
        duration_ms: 120_000,
        track_num: Some(1),
        disc_num: Some(1),
        year: Some(2025),
        composer: None,
        label: None,
        musicbrainz_track_id: None,
        musicbrainz_artist_id: None,
        musicbrainz_album_id: None,
    };
    db.insert_tracks_batch(&[track1]).await.unwrap();

    // First scan: song1 is already in DB, so 0 new files are scanned
    let summary1 = db
        .scan_directories_new(&[&base_temp], None::<fn(usize, usize)>)
        .await
        .unwrap();
    assert_eq!(summary1.scanned_files, 0);
    assert_eq!(summary1.inserted_tracks, 0);

    // Add song2 and scan again
    std::fs::write(&song2, b"audio 2").unwrap();
    let summary2 = db
        .scan_directories_new(&[&base_temp], None::<fn(usize, usize)>)
        .await
        .unwrap();
    // Only the new song2 is scanned!
    assert_eq!(summary2.scanned_files, 1);

    let _ = std::fs::remove_dir_all(&base_temp);
}

#[tokio::test]
async fn test_get_library_counts() {
    let db = LibraryDatabase::in_memory().await.unwrap();
    assert_eq!(
        db.get_library_counts().await.unwrap(),
        crate::LibraryCounts {
            tracks: 0,
            albums: 0,
            artists: 0,
        }
    );

    let tracks = vec![
        NewTrack {
            file_path: "/music/comp1.flac".to_string(),
            title: "Comp 1".to_string(),
            artist: "Artist A".to_string(),
            album_artist: Some("Various Artists".to_string()),
            album: "Compilation".to_string(),
            duration_ms: 100_000,
            ..Default::default()
        },
        NewTrack {
            file_path: "/music/comp2.flac".to_string(),
            title: "Comp 2".to_string(),
            artist: "Artist B".to_string(),
            album_artist: Some("Various Artists".to_string()),
            album: "Compilation".to_string(),
            duration_ms: 120_000,
            ..Default::default()
        },
        NewTrack {
            file_path: "/music/solo.flac".to_string(),
            title: "Solo".to_string(),
            artist: "Artist A".to_string(),
            album_artist: None,
            album: "Solo Album".to_string(),
            duration_ms: 180_000,
            ..Default::default()
        },
    ];
    db.insert_tracks_batch(&tracks).await.unwrap();

    let counts = db.get_library_counts().await.unwrap();
    assert_eq!(counts.tracks, 3);
    assert_eq!(counts.albums, db.get_albums().await.unwrap().len());
    assert_eq!(counts.artists, db.get_artists().await.unwrap().len());
    assert_eq!(counts.albums, 2);
    assert_eq!(counts.artists, 2);
}

#[tokio::test]
async fn test_multi_disc_track_num_sorting() {
    let db = LibraryDatabase::in_memory().await.unwrap();
    let tracks = vec![
        NewTrack {
            file_path: "/music/d2_t1.flac".to_string(),
            title: "Disc 2 Track 1".to_string(),
            artist: "Artist".to_string(),
            album: "Double Album".to_string(),
            duration_ms: 100_000,
            disc_num: Some(2),
            track_num: Some(1),
            ..Default::default()
        },
        NewTrack {
            file_path: "/music/d1_t2.flac".to_string(),
            title: "Disc 1 Track 2".to_string(),
            artist: "Artist".to_string(),
            album: "Double Album".to_string(),
            duration_ms: 100_000,
            disc_num: Some(1),
            track_num: Some(2),
            ..Default::default()
        },
        NewTrack {
            file_path: "/music/d1_t1.flac".to_string(),
            title: "Disc 1 Track 1".to_string(),
            artist: "Artist".to_string(),
            album: "Double Album".to_string(),
            duration_ms: 100_000,
            disc_num: Some(1),
            track_num: Some(1),
            ..Default::default()
        },
    ];
    db.insert_tracks_batch(&tracks).await.unwrap();

    let filter = TrackFilter::album("Double Album");
    let ordered = db
        .get_all_track_rows_filtered(Some(&filter), SortField::TrackNum, SortDirection::Ascending)
        .await
        .unwrap();
    let titles: Vec<&str> = ordered.iter().map(|t| t.title.as_str()).collect();
    assert_eq!(
        titles,
        vec!["Disc 1 Track 1", "Disc 1 Track 2", "Disc 2 Track 1"]
    );
}

#[tokio::test]
async fn test_filtered_albums_and_artists_queries() {
    let db = LibraryDatabase::in_memory().await.unwrap();
    let tracks = vec![
        NewTrack {
            file_path: "/music/kob_1.flac".to_string(),
            title: "So What".to_string(),
            artist: "Miles Davis".to_string(),
            album_artist: Some("Miles Davis".to_string()),
            album: "Kind of Blue".to_string(),
            genre: Some("Jazz".to_string()),
            year: Some(1959),
            composer: Some("Miles Davis".to_string()),
            label: Some("Columbia".to_string()),
            track_num: Some(1),
            disc_num: Some(1),
            duration_ms: 562_000,
            ..Default::default()
        },
        NewTrack {
            file_path: "/music/dsotm_1.flac".to_string(),
            title: "Time".to_string(),
            artist: "Pink Floyd".to_string(),
            album_artist: Some("Pink Floyd".to_string()),
            album: "The Dark Side of the Moon".to_string(),
            genre: Some("Progressive Rock".to_string()),
            year: Some(1973),
            composer: Some("Roger Waters".to_string()),
            label: Some("Harvest".to_string()),
            track_num: Some(4),
            disc_num: Some(1),
            duration_ms: 413_000,
            ..Default::default()
        },
        NewTrack {
            file_path: "/music/comp_1.flac".to_string(),
            title: "Blue Train".to_string(),
            artist: "John Coltrane".to_string(),
            album_artist: Some("Various Jazz".to_string()),
            album: "Blue Note Classics".to_string(),
            genre: Some("Jazz".to_string()),
            year: Some(1957),
            composer: Some("John Coltrane".to_string()),
            label: Some("Blue Note".to_string()),
            track_num: Some(1),
            disc_num: Some(1),
            duration_ms: 643_000,
            ..Default::default()
        },
    ];
    db.insert_tracks_batch(&tracks).await.unwrap();

    // Albums: free text matches album, artist, or album_artist (not track title alone)
    let f = TrackFilter::parse("Blue");
    let albums = db.get_albums_filtered(Some(&f)).await.unwrap();
    let names: Vec<&str> = albums.iter().map(|a| a.album.as_ref()).collect();
    assert_eq!(names, vec!["Blue Note Classics", "Kind of Blue"]);

    let f = TrackFilter::parse("Various Jazz");
    let albums = db.get_albums_filtered(Some(&f)).await.unwrap();
    assert_eq!(albums.len(), 1);
    assert_eq!(albums[0].album.as_ref(), "Blue Note Classics");

    let f = TrackFilter::parse("So What");
    let albums = db.get_albums_filtered(Some(&f)).await.unwrap();
    assert!(albums.is_empty());

    // Albums: scoped fields (genre, year, label, composer, album_artist)
    let f = TrackFilter::parse("genre:Jazz year:1959");
    let albums = db.get_albums_filtered(Some(&f)).await.unwrap();
    assert_eq!(albums.len(), 1);
    assert_eq!(albums[0].album.as_ref(), "Kind of Blue");

    let f = TrackFilter::parse("label:\"Blue Note\"");
    let albums = db.get_albums_filtered(Some(&f)).await.unwrap();
    assert_eq!(albums.len(), 1);
    assert_eq!(albums[0].album.as_ref(), "Blue Note Classics");

    let f = TrackFilter::parse("composer:\"Roger Waters\"");
    let albums = db.get_albums_filtered(Some(&f)).await.unwrap();
    assert_eq!(albums.len(), 1);
    assert_eq!(albums[0].album.as_ref(), "The Dark Side of the Moon");

    // Albums: track-only fields are ignored
    let f = TrackFilter::parse("title:Nonexistent track:99 disc:9");
    let albums = db.get_albums_filtered(Some(&f)).await.unwrap();
    assert_eq!(albums.len(), 3);

    // Artists: free text matches artist only (not album or title)
    let f = TrackFilter::parse("Coltrane");
    let artists = db.get_artists_filtered(Some(&f)).await.unwrap();
    assert_eq!(artists.len(), 1);
    assert_eq!(artists[0].artist.as_ref(), "John Coltrane");

    let f = TrackFilter::parse("Kind of Blue");
    let artists = db.get_artists_filtered(Some(&f)).await.unwrap();
    assert!(artists.is_empty());

    // Artists: scoped fields (genre, album, year, artist)
    let f = TrackFilter::parse("genre:Jazz");
    let artists = db.get_artists_filtered(Some(&f)).await.unwrap();
    let artist_names: Vec<&str> = artists.iter().map(|a| a.artist.as_ref()).collect();
    assert_eq!(artist_names, vec!["John Coltrane", "Miles Davis"]);

    let f = TrackFilter::parse("album:\"The Dark Side of the Moon\"");
    let artists = db.get_artists_filtered(Some(&f)).await.unwrap();
    assert_eq!(artists.len(), 1);
    assert_eq!(artists[0].artist.as_ref(), "Pink Floyd");

    let f = TrackFilter::parse("artist:\"Miles Davis\"");
    let artists = db.get_artists_filtered(Some(&f)).await.unwrap();
    assert_eq!(artists.len(), 1);
    assert_eq!(artists[0].artist.as_ref(), "Miles Davis");

    // Artists: track-only fields are ignored
    let f = TrackFilter::parse("title:Nonexistent track:99 disc:9");
    let artists = db.get_artists_filtered(Some(&f)).await.unwrap();
    assert_eq!(artists.len(), 3);
}
