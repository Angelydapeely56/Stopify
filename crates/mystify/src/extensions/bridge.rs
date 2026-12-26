//! Async Spotify host bridge for extensions. Runs on Tokio worker tasks without ever exposing the
//! listener's Spotify credentials to JavaScript.
use super::engine::PlaylistRemoveItem;
use crate::model::{Route, LIKED};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use mystify_core::actions::{self, PlaylistMetadataUpdate, PlaylistPosition, RootlistPosition};
use mystify_core::catalog::{
    load_album, load_artist, load_library_folder, load_library_v3, load_liked_songs_for,
    load_playlist_for, load_search, load_tracks, ArtistRef, Card, ImageSet, LibraryItem, LibraryKind, Track,
    COLLECTION_TRACKS_URI, LIKED_SONGS_URI,
};
use mystify_core::client::ApiClient;
use mystify_core::pathfinder::Pathfinder;
use mystify_core::spclient::SpClient;
use mystify_core::SpotifyError;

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
    fn refresh(self, routes: impl IntoIterator<Item = Route>) -> Self {
        Self { refresh: routes.into_iter().collect(), ..self }
    }
    fn notice(self, notice: ChangeNotice) -> Self {
        Self { notice: Some(notice), ..self }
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

fn artist_json(a: &ArtistRef) -> Value {
    json!({ "uri": a.uri, "id": id_of(&a.uri), "name": a.name })
}

fn tracks_json(tracks: &[Track]) -> Vec<Value> {
    tracks.iter().map(|t| track_json(t, None)).collect()
}

pub fn track_json(t: &Track, uid: Option<&str>) -> Value {
    let images = images_json(&t.art);
    let artists: Vec<Value> = t.artists.iter().map(artist_json).collect();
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

/// Turns an error of Spotify into the message an extension gets.
fn failed(what: &'static str) -> impl Fn(SpotifyError) -> String {
    move |e| format!("{what}: {e}")
}

fn required_name<'a>(name: &'a str, empty: &str) -> Result<&'a str, String> {
    let name = name.trim();
    if name.is_empty() { Err(empty.into()) } else { Ok(name) }
}

fn signed_in(user: &str) -> Result<(), String> {
    if user.is_empty() { Err("Not signed in".into()) } else { Ok(()) }
}

fn expect_playlist(uri: &str) -> Result<(), String> {
    if uri.starts_with("spotify:playlist:") { Ok(()) } else { Err("Expected a playlist URI".into()) }
}

fn only_tracks(uris: Vec<String>, limit: usize) -> Vec<String> {
    uris.into_iter().filter(|u| u.starts_with("spotify:track:")).take(limit).collect()
}

/// The part of a list an extension asked for, and the limit that applied.
fn window(offset: usize, limit: usize, total: usize) -> (std::ops::Range<usize>, usize) {
    let limit = if limit == 0 { 500 } else { limit.min(5000) };
    let start = offset.min(total);
    (start..start.saturating_add(limit).min(total), limit)
}

pub async fn execute(api: ApiClient, user: String, req: ApiRequest) -> ApiOutcome {
    run(api, &user, req).await.unwrap_or_else(|message| ApiOutcome {
        result: Err(message),
        refresh: Vec::new(),
        notice: None,
        likes_delta: None,
    })
}

async fn run(api: ApiClient, user: &str, req: ApiRequest) -> Result<ApiOutcome, String> {
    let viewer = (!user.is_empty()).then_some(user);
    Ok(match req {
        ApiRequest::RootlistContents => {
            let pf = Pathfinder::new(api);
            let lib = load_library_v3(&pf, viewer).await.map_err(failed("Couldn't load playlists"))?;
            let items = load_folder_tree(&pf, viewer, lib.items, 0, &mut HashSet::new()).await;
            ApiOutcome::ok(json!({
                "type": "folder",
                "uri": if user.is_empty() { String::new() } else { format!("spotify:user:{user}:rootlist") },
                "items": items,
            }))
        }
        ApiRequest::CreatePlaylist { name, description, public, position, anchor } => {
            let name = required_name(&name, "Playlist name cannot be empty")?;
            signed_in(user)?;
            let pos = parse_rootlist_position(position.as_deref(), anchor.as_deref());
            let uri = actions::create_playlist(&api, user, name, pos)
                .await
                .map_err(failed("Couldn't create playlist"))?;
            if let Some(desc) = description.as_deref().map(str::trim).filter(|d| !d.is_empty()) {
                let update = PlaylistMetadataUpdate {
                    name: None,
                    description: Some(desc),
                    clear_description: false,
                };
                let _ = actions::update_playlist_metadata(&api, &uri, update).await;
            }
            if let Some(public) = public {
                let _ = actions::set_playlist_public(&api, user, &uri, public).await;
            }
            ApiOutcome::ok(json!({ "uri": uri, "name": name })).refresh([Route::library()])
        }
        ApiRequest::CreateFolder { name, position, anchor } => {
            let name = required_name(&name, "Folder name cannot be empty")?;
            signed_in(user)?;
            let pos = parse_rootlist_position(position.as_deref(), anchor.as_deref());
            let uri = actions::create_folder(&api, user, name, pos)
                .await
                .map_err(failed("Couldn't create folder"))?;
            ApiOutcome::ok(json!({ "uri": uri, "name": name })).refresh([Route::library()])
        }
        ApiRequest::RenameFolder { uri, name } => {
            let name = required_name(&name, "Folder name cannot be empty")?;
            signed_in(user)?;
            actions::rename_folder(&api, user, &uri, name)
                .await
                .map_err(failed("Couldn't rename folder"))?;
            ApiOutcome::ok(Value::Null).refresh([Route::library()])
        }
        ApiRequest::RemoveFromRootlist { uris } => {
            signed_in(user)?;
            let (folders, others): (Vec<_>, Vec<_>) =
                uris.into_iter().take(50).partition(|u| u.contains(":folder:"));
            let playlists: Vec<_> =
                others.into_iter().filter(|u| u.starts_with("spotify:playlist:")).collect();
            for folder in &folders {
                actions::delete_folder(&api, user, folder)
                    .await
                    .map_err(failed("Couldn't delete folder"))?;
            }
            if !playlists.is_empty() {
                actions::remove_from_rootlist(&api, user, &playlists)
                    .await
                    .map_err(failed("Couldn't remove from library"))?;
            }
            ApiOutcome::ok(Value::Null).refresh([Route::library()])
        }
        ApiRequest::MoveInRootlist { uris, position, anchor } => {
            signed_in(user)?;
            let pos = parse_rootlist_position(Some(&position), anchor.as_deref());
            actions::move_in_rootlist(&api, user, &uris, pos)
                .await
                .map_err(failed("Couldn't move in library"))?;
            ApiOutcome::ok(Value::Null).refresh([Route::library()])
        }
        ApiRequest::PlaylistContents { uri, offset, limit } => {
            playlist_contents(&api, viewer, &uri, offset, limit).await?
        }
        ApiRequest::PlaylistAdd { uri, uris, position, anchor } => {
            expect_playlist(&uri)?;
            let valid: Vec<String> = uris
                .into_iter()
                .filter(|u| u.starts_with("spotify:track:") || u.starts_with("spotify:episode:"))
                .take(1000)
                .collect();
            if valid.is_empty() {
                return Ok(ApiOutcome::ok(json!({ "added": 0 })));
            }
            let pos = parse_playlist_position(position.as_deref(), anchor.as_deref());
            for chunk in valid.chunks(100) {
                actions::add_to_playlist(&api, &uri, chunk, pos.clone(), None)
                    .await
                    .map_err(failed("Couldn't add tracks to playlist"))?;
            }
            ApiOutcome::ok(json!({ "added": valid.len() }))
                .refresh([Route::item(&uri), Route::library()])
                .notice(ChangeNotice::Playlist { uri, operation: "add", uris: valid })
        }
        ApiRequest::PlaylistRemove { uri, items } => playlist_remove(&api, viewer, uri, items).await?,
        ApiRequest::PlaylistMove { uri, uids, position, anchor } => {
            expect_playlist(&uri)?;
            if uids.is_empty() {
                return Ok(ApiOutcome::ok(Value::Null));
            }
            let pos = parse_playlist_position(Some(&position), anchor.as_deref());
            actions::move_playlist_items(&api, &uri, &uids, pos)
                .await
                .map_err(failed("Couldn't move tracks in playlist"))?;
            ApiOutcome::ok(Value::Null)
                .refresh([Route::item(&uri)])
                .notice(ChangeNotice::Playlist { uri, operation: "move", uris: Vec::new() })
        }
        ApiRequest::PlaylistUpdate { uri, name, description } => {
            expect_playlist(&uri)?;
            let update = PlaylistMetadataUpdate {
                name: name.as_deref(),
                description: description.as_deref().filter(|d| !d.is_empty()),
                clear_description: description.as_deref() == Some(""),
            };
            actions::update_playlist_metadata(&api, &uri, update)
                .await
                .map_err(failed("Couldn't update playlist"))?;
            ApiOutcome::ok(Value::Null).refresh([Route::item(&uri), Route::library()])
        }
        ApiRequest::PlaylistResync { uri } => {
            ApiOutcome::ok(Value::Null).refresh(uri.starts_with("spotify:").then(|| Route::item(&uri)))
        }
        ApiRequest::LibraryTracks { offset, limit, sort_field, sort_order } => {
            let mut page = load_liked_songs_for(&SpClient::new(api.clone()), &api, viewer)
                .await
                .map_err(failed("Couldn't load Liked Songs"))?;
            sort_tracks(&mut page.tracks, sort_field.as_deref(), sort_order.as_deref());
            let total = page.tracks.len();
            let (range, limit) = window(offset, limit, total);
            ApiOutcome::ok(json!({
                "offset": range.start,
                "items": tracks_json(&page.tracks[range]),
                "limit": limit,
                "totalLength": total,
                "unfilteredTotalLength": page.total_tracks.max(total as u64),
            }))
        }
        ApiRequest::LibraryContains { mut uris } => {
            uris.truncate(500);
            let mut out = Vec::with_capacity(uris.len());
            for chunk in uris.chunks(50) {
                let found = actions::are_in_library(&api, chunk)
                    .await
                    .map_err(failed("Couldn't check library"))?;
                out.extend(found.into_iter().map(|(_, saved)| saved));
            }
            ApiOutcome::ok(json!(out))
        }
        ApiRequest::LibraryModify { uris, add } => {
            let uris: Vec<String> =
                uris.into_iter().filter(|u| u.starts_with("spotify:")).take(200).collect();
            if uris.is_empty() {
                return Ok(ApiOutcome::ok(Value::Null));
            }
            for chunk in uris.chunks(50) {
                if add {
                    actions::add_to_library(&api, chunk, None).await
                } else {
                    actions::remove_from_library(&api, chunk).await
                }
                .map_err(failed("Couldn't update library"))?;
            }
            let tracks = only_tracks(uris.clone(), uris.len());
            ApiOutcome {
                likes_delta: (!tracks.is_empty()).then_some((tracks, add)),
                ..ApiOutcome::ok(Value::Null)
                    .refresh([Route::item(LIKED), Route::library()])
                    .notice(ChangeNotice::Library { add, uris })
            }
        }
        ApiRequest::CatalogTracks { uris } => {
            ApiOutcome::ok(json!(tracks_json(&load_tracks(&api, &only_tracks(uris, 100)).await)))
        }
        ApiRequest::CatalogAlbum { uri } => {
            let album = load_album(&Pathfinder::new(api), &uri)
                .await
                .map_err(failed("Couldn't load album"))?;
            ApiOutcome::ok(json!({
                "uri": album.uri,
                "id": id_of(&album.uri),
                "name": album.title,
                "artists": album.artists.iter().map(artist_json).collect::<Vec<_>>(),
                "year": album.year,
                "albumType": album.album_type,
                "label": album.label,
                "copyright": album.copyright,
                "totalMs": album.total_ms,
                "images": images_json(&album.art),
                "tracks": tracks_json(&album.tracks),
            }))
        }
        ApiRequest::CatalogArtist { uri } => {
            let artist = load_artist(&Pathfinder::new(api), &uri)
                .await
                .map_err(failed("Couldn't load artist"))?;
            ApiOutcome::ok(json!({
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
                "topTracks": tracks_json(&artist.top_tracks),
                "albums": artist.albums.iter().map(card_json).collect::<Vec<_>>(),
                "singles": artist.singles.iter().map(card_json).collect::<Vec<_>>(),
            }))
        }
        ApiRequest::CatalogSearch { query, limit } => {
            let limit = limit.unwrap_or(20).clamp(1, 50);
            let data = load_search(&Pathfinder::new(api), query.trim())
                .await
                .map_err(failed("Search failed"))?;
            let cards = |list: &[Card]| list.iter().take(limit).map(card_json).collect::<Vec<_>>();
            ApiOutcome::ok(json!({
                "query": data.query,
                "tracks": tracks_json(&data.tracks[..data.tracks.len().min(limit)]),
                "albums": cards(&data.albums),
                "artists": cards(&data.artists),
                "playlists": cards(&data.playlists),
            }))
        }
        ApiRequest::CatalogTempos { uris } => {
            let sp = SpClient::new(api);
            let mut out: HashMap<String, Value> = HashMap::new();
            for chunk in only_tracks(uris, 200).chunks(mystify_core::mix::TEMPO_BATCH) {
                let tempos = sp.tempos(chunk).await.map_err(failed("Couldn't load tempos"))?;
                out.extend(tempos.into_iter().map(|(uri, t)| {
                    let color = t.color.map(|c| format!("#{c:06x}"));
                    (uri, json!({ "bpm": t.bpm, "key": t.key, "color": color }))
                }));
            }
            ApiOutcome::ok(json!(out))
        }
        ApiRequest::Profile => {
            let p = actions::load_profile(&api).await.map_err(failed("Couldn't load profile"))?;
            ApiOutcome::ok(json!({
                "uri": p.uri,
                "username": p.username,
                "displayName": p.display_name,
            }))
        }
    })
}

async fn playlist_contents(
    api: &ApiClient,
    viewer: Option<&str>,
    uri: &str,
    offset: usize,
    limit: usize,
) -> Result<ApiOutcome, String> {
    let sp = SpClient::new(api.clone());
    let page = if uri == COLLECTION_TRACKS_URI || uri == LIKED_SONGS_URI {
        load_liked_songs_for(&sp, api, viewer).await
    } else {
        load_playlist_for(&sp, api, uri, viewer).await
    }
    .map_err(failed("Couldn't load playlist"))?;
    let total = page.tracks.len();
    let (range, limit) = window(offset, limit, total);
    let start = range.start;
    let items: Vec<Value> = range
        .map(|i| track_json(&page.tracks[i], page.uids.get(i).map(String::as_str)))
        .collect();
    let own = page.owner.eq_ignore_ascii_case("You")
        || viewer.is_some_and(|u| page.owner_id.eq_ignore_ascii_case(u));
    Ok(ApiOutcome::ok(json!({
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
        "limit": limit,
        "totalLength": total,
        "unfilteredTotalLength": page.total_tracks.max(total as u64),
        "items": items,
    })))
}

async fn playlist_remove(
    api: &ApiClient,
    viewer: Option<&str>,
    uri: String,
    items: Vec<PlaylistRemoveItem>,
) -> Result<ApiOutcome, String> {
    expect_playlist(&uri)?;
    let mut uids = Vec::new();
    // Songs named without the id of their row, which has to be looked up first.
    let mut unresolved = HashSet::new();
    let mut affected = Vec::new();
    for item in items.into_iter().take(1000) {
        if !item.uri.is_empty() {
            affected.push(item.uri.clone());
        }
        if !item.uid.is_empty() {
            uids.push(item.uid);
        } else if !item.uri.is_empty() {
            unresolved.insert(item.uri);
        }
    }
    if !unresolved.is_empty() {
        let page = load_playlist_for(&SpClient::new(api.clone()), api, &uri, viewer)
            .await
            .map_err(failed("Couldn't resolve playlist tracks"))?;
        uids.extend(
            page.tracks
                .iter()
                .zip(page.uids)
                .filter(|(track, uid)| unresolved.contains(&track.uri) && !uid.is_empty())
                .map(|(_, uid)| uid),
        );
    }
    let mut seen = HashSet::new();
    uids.retain(|u| seen.insert(u.clone()));
    if uids.is_empty() {
        return Ok(ApiOutcome::ok(json!({ "removed": 0 })));
    }
    for chunk in uids.chunks(100) {
        actions::remove_from_playlist(api, &uri, chunk)
            .await
            .map_err(failed("Couldn't remove tracks from playlist"))?;
    }
    Ok(ApiOutcome::ok(json!({ "removed": uids.len() }))
        .refresh([Route::item(&uri), Route::library()])
        .notice(ChangeNotice::Playlist { uri, operation: "remove", uris: affected }))
}

/// Sorts Liked Songs, which come newest first. Any order but `ASC` is descending.
fn sort_tracks(tracks: &mut [Track], field: Option<&str>, order: Option<&str>) {
    let ascending = order.is_some_and(|o| o.eq_ignore_ascii_case("ASC"));
    let mut sort_by = |key: fn(&Track) -> &str| {
        tracks.sort_by(|a, b| {
            let ord = key(a).to_lowercase().cmp(&key(b).to_lowercase());
            if ascending { ord } else { ord.reverse() }
        })
    };
    match field.unwrap_or("").to_ascii_uppercase().as_str() {
        "ADDED_AT" if ascending => tracks.reverse(),
        "NAME" | "TITLE" => sort_by(|t| &t.title),
        "ARTIST" => sort_by(|t| &t.artist_names),
        _ => (),
    }
}
