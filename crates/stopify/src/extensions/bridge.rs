//! Async Spotify host bridge for extensions. Runs on Tokio worker tasks without ever exposing the
//! listener's Spotify credentials to JavaScript.
use super::engine::PlaylistRemoveItem;
use crate::model::{Route, LIKED};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use stopify_core::actions::{self, PlaylistMetadataUpdate, PlaylistPosition, RootlistPosition};
use stopify_core::catalog::{
    load_album, load_artist, load_library_folder, load_library_v3, load_liked_songs_for,
    load_playlist_for, load_search, load_tracks, Card, ImageSet, LibraryItem, LibraryKind, Track,
    COLLECTION_TRACKS_URI, LIKED_SONGS_URI,
};
use stopify_core::client::ApiClient;
use stopify_core::pathfinder::Pathfinder;
use stopify_core::spclient::SpClient;

/// Real-time library or playlist mutation event broadcast to listening extensions.
#[derive(Clone, Debug)]
pub enum ChangeNotice {
    Library {
        add: bool,
        uris: Vec<String>,
    },
    Playlist {
        uri: String,
        operation: &'static str,
        uris: Vec<String>,
    },
}

/// An async Spotify operation requested by an extension.
#[derive(Clone, Debug)]
pub enum ApiRequest {
    RootlistContents,
    CreatePlaylist {
        name: String,
        description: Option<String>,
        public: Option<bool>,
        position: Option<String>,
        anchor: Option<String>,
    },
    CreateFolder {
        name: String,
        position: Option<String>,
        anchor: Option<String>,
    },
    RenameFolder {
        uri: String,
        name: String,
    },
    RemoveFromRootlist {
        uris: Vec<String>,
    },
    MoveInRootlist {
        uris: Vec<String>,
        position: String,
        anchor: Option<String>,
    },
    PlaylistContents {
        uri: String,
        offset: usize,
        limit: usize,
    },
    PlaylistAdd {
        uri: String,
        uris: Vec<String>,
        position: Option<String>,
        anchor: Option<String>,
    },
    PlaylistRemove {
        uri: String,
        items: Vec<PlaylistRemoveItem>,
    },
    PlaylistMove {
        uri: String,
        uids: Vec<String>,
        position: String,
        anchor: Option<String>,
    },
    PlaylistUpdate {
        uri: String,
        name: Option<String>,
        description: Option<String>,
    },
    PlaylistResync {
        uri: String,
    },
    LibraryTracks {
        offset: usize,
        limit: usize,
        sort_field: Option<String>,
        sort_order: Option<String>,
    },
    LibraryContains {
        uris: Vec<String>,
    },
    LibraryModify {
        uris: Vec<String>,
        add: bool,
    },
    CatalogTracks {
        uris: Vec<String>,
    },
    CatalogAlbum {
        uri: String,
    },
    CatalogArtist {
        uri: String,
    },
    CatalogSearch {
        query: String,
        limit: Option<usize>,
    },
    CatalogTempos {
        uris: Vec<String>,
    },
    Profile,
}

/// Result of running an [`ApiRequest`] on the worker.
pub struct ApiOutcome {
    pub result: Result<Value, String>,
    pub refresh: Vec<Route>,
    pub notice: Option<ChangeNotice>,
    pub likes_delta: Option<(Vec<String>, bool)>,
}

impl ApiOutcome {
    fn ok(value: Value) -> Self {
        Self { result: Ok(value), refresh: Vec::new(), notice: None, likes_delta: None }
    }
    fn err(msg: impl Into<String>) -> Self {
        Self { result: Err(msg.into()), refresh: Vec::new(), notice: None, likes_delta: None }
    }
}

fn id_of(uri: &str) -> &str {
    uri.rsplit(':').next().unwrap_or("")
}

fn images_json(art: &ImageSet) -> Vec<Value> {
    art.sources
        .iter()
        .filter(|s| s.url.starts_with("https://"))
        .map(|s| json!({ "url": s.url, "width": s.width, "height": s.height }))
        .collect()
}

pub fn track_json(t: &Track, uid: Option<&str>) -> Value {
    let images = images_json(&t.art);
    let artists: Vec<Value> = t
        .artists
        .iter()
        .map(|a| json!({ "uri": a.uri, "id": id_of(&a.uri), "name": a.name }))
        .collect();
    let album_uri = t.album.as_ref().map_or("", |a| a.uri.as_str());
    let album_name = t.album.as_ref().map_or("", |a| a.name.as_str());
    json!({
        "uri": t.uri,
        "id": id_of(&t.uri),
        "uid": uid.unwrap_or(""),
        "type": t.uri.split(':').nth(1).unwrap_or("track"),
        "name": t.title,
        "title": t.title,
        "artists": artists,
        "album": {
            "uri": album_uri,
            "id": id_of(album_uri),
            "name": album_name,
            "images": images,
        },
        "duration": { "milliseconds": t.duration_ms },
        "durationMs": t.duration_ms,
        "isExplicit": t.explicit,
        "isPlayable": t.playable,
        "addedAt": t.added_at,
        "trackNumber": t.track_number,
        "discNumber": t.disc_number,
        "images": images,
        "color": t.color.map(|c| format!("#{c:06x}")),
    })
}

fn card_json(c: &Card) -> Value {
    json!({
        "uri": c.uri,
        "id": id_of(&c.uri),
        "name": c.title,
        "subtitle": c.subtitle,
        "images": images_json(&c.art),
    })
}

fn parse_rootlist_position(position: Option<&str>, anchor: Option<&str>) -> RootlistPosition {
    match position.unwrap_or("top").to_ascii_lowercase().as_str() {
        "bottom" | "end" => RootlistPosition::Bottom,
        "before" => match anchor.filter(|a| !a.is_empty() && *a != "start") {
            Some(uri) => RootlistPosition::BeforeUri(uri.to_owned()),
            None => RootlistPosition::Top,
        },
        "after" => match anchor.filter(|a| !a.is_empty() && *a != "end") {
            Some(uri) => RootlistPosition::AfterUri(uri.to_owned()),
            None => RootlistPosition::Bottom,
        },
        _ => RootlistPosition::Top,
    }
}

fn parse_playlist_position(position: Option<&str>, anchor: Option<&str>) -> PlaylistPosition {
    match position.unwrap_or("bottom").to_ascii_lowercase().as_str() {
        "top" | "start" => PlaylistPosition::Top,
        "before" => match anchor.filter(|a| !a.is_empty() && *a != "start") {
            Some(uid) => PlaylistPosition::BeforeUid(uid.to_owned()),
            None => PlaylistPosition::Top,
        },
        "after" => match anchor.filter(|a| !a.is_empty() && *a != "end") {
            Some(uid) => PlaylistPosition::AfterUid(uid.to_owned()),
            None => PlaylistPosition::Bottom,
        },
        _ => PlaylistPosition::Bottom,
    }
}

fn playlist_item_json(item: &LibraryItem, viewer: Option<&str>) -> Value {
    let own = item.subtitle.eq_ignore_ascii_case("You")
        || viewer.is_some_and(|u| !u.is_empty() && item.subtitle.eq_ignore_ascii_case(u));
    json!({
        "type": "playlist",
        "uri": item.uri,
        "id": id_of(&item.uri),
        "name": item.name,
        "owner": item.subtitle,
        "isOwnedBySelf": own,
        "canAdd": own,
        "totalLength": item.count,
        "pinned": item.pinned,
        "addedAt": item.added_at,
        "images": images_json(&item.art),
    })
}

async fn load_folder_tree(
    pf: &Pathfinder,
    viewer: Option<&str>,
    items: Vec<LibraryItem>,
    depth: usize,
    seen: &mut HashSet<String>,
) -> Vec<Value> {
    let mut out = Vec::new();
    for item in items {
        match item.kind {
            LibraryKind::Playlist => out.push(playlist_item_json(&item, viewer)),
            LibraryKind::Folder if depth < 4 && seen.len() < 60 && seen.insert(item.uri.clone()) => {
                let children = match load_library_folder(pf, viewer, Some(&item.uri)).await {
                    Ok(lib) => Box::pin(load_folder_tree(pf, viewer, lib.items, depth + 1, seen)).await,
                    Err(_) => Vec::new(),
                };
                out.push(json!({
                    "type": "folder",
                    "uri": item.uri,
                    "name": item.name,
                    "items": children,
                }));
            }
            _ => (),
        }
    }
    out
}

pub async fn execute(api: ApiClient, user: String, req: ApiRequest) -> ApiOutcome {
    let viewer = (!user.is_empty()).then_some(user.as_str());
    match req {
        ApiRequest::RootlistContents => {
            let pf = Pathfinder::new(api);
            match load_library_v3(&pf, viewer).await {
                Ok(lib) => {
                    let mut seen = HashSet::new();
                    let items = load_folder_tree(&pf, viewer, lib.items, 0, &mut seen).await;
                    ApiOutcome::ok(json!({
                        "type": "folder",
                        "uri": if user.is_empty() { String::new() } else { format!("spotify:user:{user}:rootlist") },
                        "items": items,
                    }))
                }
                Err(e) => ApiOutcome::err(format!("Couldn't load playlists: {e}")),
            }
        }
        ApiRequest::CreatePlaylist { name, description, public, position, anchor } => {
            let name = name.trim();
            if name.is_empty() {
                return ApiOutcome::err("Playlist name cannot be empty");
            }
            if user.is_empty() {
                return ApiOutcome::err("Not signed in");
            }
            let pos = parse_rootlist_position(position.as_deref(), anchor.as_deref());
            match actions::create_playlist(&api, &user, name, pos).await {
                Ok(uri) => {
                    if let Some(desc) = description.as_deref().map(str::trim).filter(|d| !d.is_empty()) {
                        let _ = actions::update_playlist_metadata(
                            &api,
                            &uri,
                            PlaylistMetadataUpdate {
                                name: None,
                                description: Some(desc),
                                clear_description: false,
                            },
                        )
                        .await;
                    }
                    if let Some(pub_flag) = public {
                        let _ = actions::set_playlist_public(&api, &user, &uri, pub_flag).await;
                    }
                    ApiOutcome {
                        result: Ok(json!({ "uri": uri, "name": name })),
                        refresh: vec![Route::library()],
                        notice: None,
                        likes_delta: None,
                    }
                }
                Err(e) => ApiOutcome::err(format!("Couldn't create playlist: {e}")),
            }
        }
        ApiRequest::CreateFolder { name, position, anchor } => {
            let name = name.trim();
            if name.is_empty() {
                return ApiOutcome::err("Folder name cannot be empty");
            }
            if user.is_empty() {
                return ApiOutcome::err("Not signed in");
            }
            let pos = parse_rootlist_position(position.as_deref(), anchor.as_deref());
            match actions::create_folder(&api, &user, name, pos).await {
                Ok(uri) => ApiOutcome {
                    result: Ok(json!({ "uri": uri, "name": name })),
                    refresh: vec![Route::library()],
                    notice: None,
                    likes_delta: None,
                },
                Err(e) => ApiOutcome::err(format!("Couldn't create folder: {e}")),
            }
        }
        ApiRequest::RenameFolder { uri, name } => {
            let name = name.trim();
            if name.is_empty() {
                return ApiOutcome::err("Folder name cannot be empty");
            }
            if user.is_empty() {
                return ApiOutcome::err("Not signed in");
            }
            match actions::rename_folder(&api, &user, &uri, name).await {
                Ok(()) => ApiOutcome {
                    result: Ok(Value::Null),
                    refresh: vec![Route::library()],
                    notice: None,
                    likes_delta: None,
                },
                Err(e) => ApiOutcome::err(format!("Couldn't rename folder: {e}")),
            }
        }
        ApiRequest::RemoveFromRootlist { uris } => {
            if user.is_empty() {
                return ApiOutcome::err("Not signed in");
            }
            let mut regular = Vec::new();
            let mut folders = Vec::new();
            for u in uris.into_iter().take(50) {
                if u.contains(":folder:") {
                    folders.push(u);
                } else if u.starts_with("spotify:playlist:") {
                    regular.push(u);
                }
            }
            for folder in &folders {
                if let Err(e) = actions::delete_folder(&api, &user, folder).await {
                    return ApiOutcome::err(format!("Couldn't delete folder: {e}"));
                }
            }
            if !regular.is_empty() {
                if let Err(e) = actions::remove_from_rootlist(&api, &user, &regular).await {
                    return ApiOutcome::err(format!("Couldn't remove from library: {e}"));
                }
            }
            ApiOutcome {
                result: Ok(Value::Null),
                refresh: vec![Route::library()],
                notice: None,
                likes_delta: None,
            }
        }
        ApiRequest::MoveInRootlist { uris, position, anchor } => {
            if user.is_empty() {
                return ApiOutcome::err("Not signed in");
            }
            let pos = parse_rootlist_position(Some(&position), anchor.as_deref());
            match actions::move_in_rootlist(&api, &user, &uris, pos).await {
                Ok(()) => ApiOutcome {
                    result: Ok(Value::Null),
                    refresh: vec![Route::library()],
                    notice: None,
                    likes_delta: None,
                },
                Err(e) => ApiOutcome::err(format!("Couldn't move in library: {e}")),
            }
        }
        ApiRequest::PlaylistContents { uri, offset, limit } => {
            let sp = SpClient::new(api.clone());
            let loaded = if uri == COLLECTION_TRACKS_URI || uri == LIKED_SONGS_URI {
                load_liked_songs_for(&sp, &api, viewer).await
            } else {
                load_playlist_for(&sp, &api, &uri, viewer).await
            };
            match loaded {
                Ok(page) => {
                    let total = page.tracks.len();
                    let lim = if limit == 0 { 500 } else { limit.min(5000) };
                    let start = offset.min(total);
                    let end = start.saturating_add(lim).min(total);
                    let items: Vec<Value> = (start..end)
                        .map(|i| {
                            let uid = page.uids.get(i).map(String::as_str);
                            track_json(&page.tracks[i], uid)
                        })
                        .collect();
                    let own = page.owner.eq_ignore_ascii_case("You")
                        || viewer.is_some_and(|u| !u.is_empty() && page.owner_id.eq_ignore_ascii_case(u));
                    ApiOutcome::ok(json!({
                        "uri": page.uri,
                        "name": page.title,
                        "description": page.description,
                        "owner": {
                            "uri": if page.owner_id.is_empty() { String::new() } else { format!("spotify:user:{}", page.owner_id) },
                            "username": page.owner_id,
                            "displayName": page.owner,
                        },
                        "isOwnedBySelf": own,
                        "canAdd": own,
                        "images": images_json(&page.art),
                        "offset": start,
                        "limit": lim,
                        "totalLength": total,
                        "unfilteredTotalLength": page.total_tracks.max(total as u64),
                        "items": items,
                    }))
                }
                Err(e) => ApiOutcome::err(format!("Couldn't load playlist: {e}")),
            }
        }
        ApiRequest::PlaylistAdd { uri, uris, position, anchor } => {
            if !uri.starts_with("spotify:playlist:") {
                return ApiOutcome::err("Expected a playlist URI");
            }
            let valid: Vec<String> = uris
                .into_iter()
                .filter(|u| u.starts_with("spotify:track:") || u.starts_with("spotify:episode:"))
                .take(1000)
                .collect();
            if valid.is_empty() {
                return ApiOutcome::ok(json!({ "added": 0 }));
            }
            let pos = parse_playlist_position(position.as_deref(), anchor.as_deref());
            for chunk in valid.chunks(100) {
                if let Err(e) = actions::add_to_playlist(&api, &uri, chunk, pos.clone(), None).await {
                    return ApiOutcome::err(format!("Couldn't add tracks to playlist: {e}"));
                }
            }
            ApiOutcome {
                result: Ok(json!({ "added": valid.len() })),
                refresh: vec![Route::item(&uri), Route::library()],
                notice: Some(ChangeNotice::Playlist {
                    uri,
                    operation: "add",
                    uris: valid,
                }),
                likes_delta: None,
            }
        }
        ApiRequest::PlaylistRemove { uri, items } => {
            if !uri.starts_with("spotify:playlist:") {
                return ApiOutcome::err("Expected a playlist URI");
            }
            let mut uids = Vec::new();
            let mut need_lookup = Vec::new();
            let mut affected_uris = Vec::new();
            for item in items.into_iter().take(1000) {
                if !item.uri.is_empty() {
                    affected_uris.push(item.uri.clone());
                }
                if !item.uid.is_empty() {
                    uids.push(item.uid);
                } else if !item.uri.is_empty() {
                    need_lookup.push(item.uri);
                }
            }
            if !need_lookup.is_empty() {
                let sp = SpClient::new(api.clone());
                match load_playlist_for(&sp, &api, &uri, viewer).await {
                    Ok(page) => {
                        let wanted: HashSet<String> = need_lookup.into_iter().collect();
                        for (track, uid) in page.tracks.iter().zip(page.uids.iter()) {
                            if wanted.contains(&track.uri) && !uid.is_empty() {
                                uids.push(uid.clone());
                            }
                        }
                    }
                    Err(e) => return ApiOutcome::err(format!("Couldn't resolve playlist tracks: {e}")),
                }
            }
            let mut seen = HashSet::new();
            uids.retain(|u| seen.insert(u.clone()));
            if uids.is_empty() {
                return ApiOutcome::ok(json!({ "removed": 0 }));
            }
            for chunk in uids.chunks(100) {
                if let Err(e) = actions::remove_from_playlist(&api, &uri, chunk).await {
                    return ApiOutcome::err(format!("Couldn't remove tracks from playlist: {e}"));
                }
            }
            ApiOutcome {
                result: Ok(json!({ "removed": uids.len() })),
                refresh: vec![Route::item(&uri), Route::library()],
                notice: Some(ChangeNotice::Playlist {
                    uri,
                    operation: "remove",
                    uris: affected_uris,
                }),
                likes_delta: None,
            }
        }
        ApiRequest::PlaylistMove { uri, uids, position, anchor } => {
            if !uri.starts_with("spotify:playlist:") {
                return ApiOutcome::err("Expected a playlist URI");
            }
            if uids.is_empty() {
                return ApiOutcome::ok(Value::Null);
            }
            let pos = parse_playlist_position(Some(&position), anchor.as_deref());
            match actions::move_playlist_items(&api, &uri, &uids, pos).await {
                Ok(()) => ApiOutcome {
                    result: Ok(Value::Null),
                    refresh: vec![Route::item(&uri)],
                    notice: Some(ChangeNotice::Playlist {
                        uri,
                        operation: "move",
                        uris: Vec::new(),
                    }),
                    likes_delta: None,
                },
                Err(e) => ApiOutcome::err(format!("Couldn't move tracks in playlist: {e}")),
            }
        }
        ApiRequest::PlaylistUpdate { uri, name, description } => {
            if !uri.starts_with("spotify:playlist:") {
                return ApiOutcome::err("Expected a playlist URI");
            }
            let clear_description = description.as_deref().is_some_and(|d| d.is_empty());
            let desc = description.as_deref().filter(|d| !d.is_empty());
            let update = PlaylistMetadataUpdate {
                name: name.as_deref(),
                description: desc,
                clear_description,
            };
            match actions::update_playlist_metadata(&api, &uri, update).await {
                Ok(()) => ApiOutcome {
                    result: Ok(Value::Null),
                    refresh: vec![Route::item(&uri), Route::library()],
                    notice: None,
                    likes_delta: None,
                },
                Err(e) => ApiOutcome::err(format!("Couldn't update playlist: {e}")),
            }
        }
        ApiRequest::PlaylistResync { uri } => ApiOutcome {
            result: Ok(Value::Null),
            refresh: if uri.starts_with("spotify:") { vec![Route::item(&uri)] } else { Vec::new() },
            notice: None,
            likes_delta: None,
        },
        ApiRequest::LibraryTracks { offset, limit, sort_field, sort_order } => {
            let sp = SpClient::new(api.clone());
            match load_liked_songs_for(&sp, &api, viewer).await {
                Ok(mut page) => {
                    let desc = !sort_order
                        .as_deref()
                        .is_some_and(|o| o.eq_ignore_ascii_case("ASC"));
                    match sort_field.as_deref().unwrap_or("").to_ascii_uppercase().as_str() {
                        "ADDED_AT" => {
                            if !desc {
                                page.tracks.reverse();
                            }
                        }
                        "NAME" | "TITLE" => {
                            page.tracks.sort_by(|a, b| {
                                let ord = a.title.to_lowercase().cmp(&b.title.to_lowercase());
                                if desc { ord.reverse() } else { ord }
                            });
                        }
                        "ARTIST" => {
                            page.tracks.sort_by(|a, b| {
                                let ord = a.artist_names.to_lowercase().cmp(&b.artist_names.to_lowercase());
                                if desc { ord.reverse() } else { ord }
                            });
                        }
                        _ => (),
                    }
                    let total = page.tracks.len();
                    let lim = if limit == 0 { 500 } else { limit.min(5000) };
                    let start = offset.min(total);
                    let end = start.saturating_add(lim).min(total);
                    let items: Vec<Value> = page.tracks[start..end]
                        .iter()
                        .map(|t| track_json(t, None))
                        .collect();
                    ApiOutcome::ok(json!({
                        "items": items,
                        "offset": start,
                        "limit": lim,
                        "totalLength": total,
                        "unfilteredTotalLength": page.total_tracks.max(total as u64),
                    }))
                }
                Err(e) => ApiOutcome::err(format!("Couldn't load Liked Songs: {e}")),
            }
        }
        ApiRequest::LibraryContains { uris } => {
            let uris: Vec<String> = uris.into_iter().take(500).collect();
            let mut out = Vec::with_capacity(uris.len());
            for chunk in uris.chunks(50) {
                match actions::are_in_library(&api, chunk).await {
                    Ok(res) => out.extend(res.into_iter().map(|(_, saved)| saved)),
                    Err(e) => return ApiOutcome::err(format!("Couldn't check library: {e}")),
                }
            }
            ApiOutcome::ok(json!(out))
        }
        ApiRequest::LibraryModify { uris, add } => {
            let uris: Vec<String> = uris
                .into_iter()
                .filter(|u| u.starts_with("spotify:"))
                .take(200)
                .collect();
            if uris.is_empty() {
                return ApiOutcome::ok(Value::Null);
            }
            for chunk in uris.chunks(50) {
                let res = if add {
                    actions::add_to_library(&api, chunk, None).await
                } else {
                    actions::remove_from_library(&api, chunk).await
                };
                if let Err(e) = res {
                    return ApiOutcome::err(format!("Couldn't update library: {e}"));
                }
            }
            let track_uris: Vec<String> = uris
                .iter()
                .filter(|u| u.starts_with("spotify:track:"))
                .cloned()
                .collect();
            ApiOutcome {
                result: Ok(Value::Null),
                refresh: vec![Route::item(LIKED), Route::library()],
                notice: Some(ChangeNotice::Library { add, uris }),
                likes_delta: (!track_uris.is_empty()).then_some((track_uris, add)),
            }
        }
        ApiRequest::CatalogTracks { uris } => {
            let uris: Vec<String> = uris
                .into_iter()
                .filter(|u| u.starts_with("spotify:track:"))
                .take(100)
                .collect();
            let tracks = load_tracks(&api, &uris).await;
            let items: Vec<Value> = tracks.iter().map(|t| track_json(t, None)).collect();
            ApiOutcome::ok(json!(items))
        }
        ApiRequest::CatalogAlbum { uri } => {
            let pf = Pathfinder::new(api);
            match load_album(&pf, &uri).await {
                Ok(album) => ApiOutcome::ok(json!({
                    "uri": album.uri,
                    "id": id_of(&album.uri),
                    "name": album.title,
                    "artists": album.artists.iter().map(|a| json!({ "uri": a.uri, "id": id_of(&a.uri), "name": a.name })).collect::<Vec<_>>(),
                    "year": album.year,
                    "albumType": album.album_type,
                    "label": album.label,
                    "copyright": album.copyright,
                    "totalMs": album.total_ms,
                    "images": images_json(&album.art),
                    "tracks": album.tracks.iter().map(|t| track_json(t, None)).collect::<Vec<_>>(),
                })),
                Err(e) => ApiOutcome::err(format!("Couldn't load album: {e}")),
            }
        }
        ApiRequest::CatalogArtist { uri } => {
            let pf = Pathfinder::new(api);
            match load_artist(&pf, &uri).await {
                Ok(artist) => ApiOutcome::ok(json!({
                    "uri": artist.uri,
                    "id": id_of(&artist.uri),
                    "name": artist.name,
                    "bio": artist.bio,
                    "monthlyListeners": artist.monthly_listeners,
                    "followers": artist.followers,
                    "verified": artist.verified,
                    "releaseCount": artist.release_count,
                    "earlyYear": artist.early_year,
                    "editorialPlaylists": artist.editorial_playlists,
                    "topCities": artist.top_cities.iter().map(|c| json!({
                        "city": c.city,
                        "country": c.country,
                        "listeners": c.listeners,
                    })).collect::<Vec<_>>(),
                    "externalLinks": artist.external_links.iter().map(|l| json!({
                        "name": l.name,
                        "url": l.url,
                    })).collect::<Vec<_>>(),
                    "images": images_json(&artist.art),
                    "topTracks": artist.top_tracks.iter().map(|t| track_json(t, None)).collect::<Vec<_>>(),
                    "albums": artist.albums.iter().map(card_json).collect::<Vec<_>>(),
                    "singles": artist.singles.iter().map(card_json).collect::<Vec<_>>(),
                })),
                Err(e) => ApiOutcome::err(format!("Couldn't load artist: {e}")),
            }
        }
        ApiRequest::CatalogSearch { query, limit } => {
            let pf = Pathfinder::new(api);
            let lim = limit.unwrap_or(20).clamp(1, 50);
            match load_search(&pf, query.trim()).await {
                Ok(data) => ApiOutcome::ok(json!({
                    "query": data.query,
                    "tracks": data.tracks.iter().take(lim).map(|t| track_json(t, None)).collect::<Vec<_>>(),
                    "albums": data.albums.iter().take(lim).map(card_json).collect::<Vec<_>>(),
                    "artists": data.artists.iter().take(lim).map(card_json).collect::<Vec<_>>(),
                    "playlists": data.playlists.iter().take(lim).map(card_json).collect::<Vec<_>>(),
                })),
                Err(e) => ApiOutcome::err(format!("Search failed: {e}")),
            }
        }
        ApiRequest::CatalogTempos { uris } => {
            let sp = SpClient::new(api);
            let uris: Vec<String> = uris
                .into_iter()
                .filter(|u| u.starts_with("spotify:track:"))
                .take(200)
                .collect();
            let mut out: HashMap<String, Value> = HashMap::new();
            for chunk in uris.chunks(stopify_core::mix::TEMPO_BATCH) {
                match sp.tempos(chunk).await {
                    Ok(map) => {
                        for (u, t) in map {
                            out.insert(
                                u,
                                json!({
                                    "bpm": t.bpm,
                                    "key": t.key,
                                    "color": t.color.map(|c| format!("#{c:06x}")),
                                }),
                            );
                        }
                    }
                    Err(e) => return ApiOutcome::err(format!("Couldn't load tempos: {e}")),
                }
            }
            ApiOutcome::ok(json!(out))
        }
        ApiRequest::Profile => match actions::load_profile(&api).await {
            Ok(p) => ApiOutcome::ok(json!({
                "uri": p.uri,
                "username": p.username,
                "displayName": p.display_name,
            })),
            Err(e) => ApiOutcome::err(format!("Couldn't load profile: {e}")),
        },
    }
}
