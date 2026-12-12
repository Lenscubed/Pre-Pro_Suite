//! The read-only phone view for the set. Anyone with an invite link opens it
//! in their phone's browser: today's call sheet, their own call time, and
//! the schedule. It refreshes on its own and keeps the last copy for when
//! the signal drops. Nothing on it can be changed.

use axum::Router;
use axum::extract::{Query, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{Html, IntoResponse, Json, Response};
use axum::routing::get;
use prepro_core::{CallSheet, Uuid, Workspace};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::protocol::{self, ServerMsg};
use crate::server::{Room, Server, ServerState, TokenPath, room_for};

const PAGE: &str = include_str!("phone.html");

pub(crate) fn routes() -> Router<Arc<Server>> {
    Router::new()
        .route("/join/{token}", get(page))
        .route("/api/phone/{token}", get(data))
        .route("/sw.js", get(worker))
}

#[derive(Debug, Clone, Serialize)]
struct DayLink {
    id: Uuid,
    number: usize,
    /// "Day 3", or "2nd unit day 1".
    label: String,
    date: String,
}

/// This person's own call, found by matching their name to the crew list
/// or the cast's actors.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct MyCall {
    /// e.g. "Gaffer" or "MARA".
    pub as_what: String,
    pub call: String,
    /// For cast: pickup and makeup times too.
    pub details: Vec<(String, String)>,
}

#[derive(Debug, Clone, Serialize)]
struct PhoneData {
    production: String,
    name: String,
    days: Vec<DayLink>,
    sheet: Option<CallSheet>,
    mine: Option<MyCall>,
    /// The published version shown, when the production publishes call
    /// sheets; the page then shows that frozen copy.
    published: Option<PublishedInfo>,
    /// Call sheets reach phones only once published.
    publishing: bool,
    /// The day's script pages (sides), once its call sheet is sent.
    sides: Vec<SidePage>,
    /// When the server built this, so the page can say how fresh it is.
    at: String,
}

#[derive(Debug, Clone, Serialize)]
struct SidePage {
    number: String,
    /// (characters from the left margin, text, crossed out) per line; None is a blank line.
    lines: Vec<Option<(usize, String, bool)>>,
}

/// The sides for a day, as plain lines for a phone to show.
fn sides_for(ws: &Workspace, day: Uuid) -> Vec<SidePage> {
    let Ok(sets) = ws.sides(day) else {
        return Vec::new();
    };
    sets.into_iter()
        .flat_map(|p| {
            let keep = p.keep.unwrap_or_default();
            p.pages.into_iter().map(move |page| SidePage {
                number: page.number,
                lines: page
                    .lines
                    .into_iter()
                    .map(|l| {
                        l.map(|l| {
                            let w = l.text.chars().count();
                            let x = match l.align.as_str() {
                                "right" => 60usize.saturating_sub(w),
                                "center" => 60usize.saturating_sub(w) / 2,
                                _ => l.indent,
                            };
                            let out = !l.sid.as_ref().is_some_and(|s| keep.contains(s));
                            (x, l.text, out)
                        })
                    })
                    .collect(),
            })
        })
        .collect()
}

#[derive(Debug, Clone, Serialize)]
struct PublishedInfo {
    version: u32,
    published_at: String,
}

#[derive(Debug, Deserialize)]
struct DayQuery {
    day: Option<Uuid>,
}

fn no_store(mut r: Response) -> Response {
    r.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r.headers_mut()
        .insert("Referrer-Policy", HeaderValue::from_static("no-referrer"));
    r
}

async fn page(State(server): ServerState, token: TokenPath) -> Response {
    if room_for(&server, &token.0).is_none() {
        return no_store(
            (
                StatusCode::NOT_FOUND,
                Html("<!doctype html><meta charset=utf-8><meta name=viewport content='width=device-width'><body style='font-family:system-ui;padding:2rem'><h1>Link not valid</h1><p>This invite link isn't valid any more. Ask your producer for a new one.</p>"),
            )
                .into_response(),
        );
    }
    let mut r = Html(PAGE).into_response();
    r.headers_mut().insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(
            "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'; worker-src 'self'; manifest-src 'self'",
        ),
    );
    no_store(r)
}

async fn worker() -> Response {
    let mut r = (
        [(header::CONTENT_TYPE, "text/javascript")],
        include_str!("phone-sw.js"),
    )
        .into_response();
    r.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    r
}

/// The day to show: today's if there is one, else the next one coming up,
/// else the last one.
pub fn pick_day(ws: &Workspace, today: &str) -> Option<Uuid> {
    let days = ws.board().days;
    if let Some(d) = days.iter().find(|d| d.date == today) {
        return Some(d.id);
    }
    let upcoming = days
        .iter()
        .filter(|d| !d.date.is_empty() && d.date.as_str() > today)
        .min_by(|a, b| a.date.cmp(&b.date));
    upcoming.or(days.last()).map(|d| d.id)
}

/// Finds a person's own call on a sheet.
pub fn my_call(sheet: &CallSheet, name: &str) -> Option<MyCall> {
    let wanted = name.trim().to_lowercase();
    if wanted.is_empty() {
        return None;
    }
    if let Some(c) = sheet
        .crew
        .iter()
        .find(|c| c.member.name.trim().to_lowercase() == wanted)
    {
        let call = if c.call.is_empty() {
            sheet.times.crew_call.clone()
        } else {
            c.call.clone()
        };
        return Some(MyCall {
            as_what: if c.member.role.is_empty() {
                c.member.department.clone()
            } else {
                c.member.role.clone()
            },
            call,
            details: Vec::new(),
        });
    }
    sheet
        .cast
        .iter()
        .find(|c| c.actor.trim().to_lowercase() == wanted)
        .map(|c| {
            let mut details = Vec::new();
            for (label, v) in [("Pickup", &c.pickup), ("Makeup", &c.makeup)] {
                if !v.is_empty() {
                    details.push((label.to_owned(), v.clone()));
                }
            }
            MyCall {
                as_what: c.character.clone(),
                call: c.on_set.clone(),
                details,
            }
        })
}

async fn data(State(server): ServerState, token: TokenPath, Query(q): Query<DayQuery>) -> Response {
    let Some((room, name)) = room_for(&server, &token.0) else {
        return no_store(StatusCode::NOT_FOUND.into_response());
    };
    crate::server::mark_joined_by_token(&server, &room, &token.0);
    let Ok(mut ws) = room.ws.lock() else {
        return no_store(StatusCode::SERVICE_UNAVAILABLE.into_response());
    };
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let board = ws.board();
    let days = board
        .days
        .iter()
        .map(|d| DayLink {
            id: d.id,
            number: d.number,
            label: d.label(),
            date: d.date.clone(),
        })
        .collect();
    let day = q
        .day
        .filter(|d| board.days.iter().any(|x| x.id == *d))
        .or_else(|| {
            // With a second unit, two days can share a date: show the one
            // this person is called on.
            let picked = pick_day(&ws, &today)?;
            let date = board.days.iter().find(|d| d.id == picked)?.date.clone();
            board
                .days
                .iter()
                .filter(|d| d.date == date && !date.is_empty())
                .find(|d| {
                    ws.call_sheet(d.id)
                        .is_ok_and(|s| my_call(&s, &name).is_some())
                })
                .map(|d| d.id)
                .or(Some(picked))
        });
    let publishing = true;
    let mut published = None;
    let sheet = match day {
        None => None,
        Some(d) if publishing => {
            // Crew see only what was published, never a half-done edit.
            let latest = ws.latest_published_call_sheet(d);
            if let Some(p) = &latest {
                published = Some(PublishedInfo {
                    version: p.version,
                    published_at: p.published_at.clone(),
                });
                record_open(&room, &mut ws, d, p.version, &name);
            }
            latest.map(|p| p.sheet)
        }
        Some(d) => ws.call_sheet(d).ok(),
    };
    let mine = sheet.as_ref().and_then(|s| my_call(s, &name));
    let sides = match (&sheet, day) {
        (Some(_), Some(d)) => sides_for(&ws, d),
        _ => Vec::new(),
    };
    let body = PhoneData {
        sides,
        production: ws.project().manifest().title.clone(),
        name,
        days,
        sheet,
        mine,
        published,
        publishing,
        at: chrono::Utc::now().to_rfc3339(),
    };
    no_store(Json(body).into_response())
}

/// Notes that this person opened a published call sheet, and sends the
/// change to everyone connected so the producer sees it.
fn record_open(room: &Room, ws: &mut Workspace, day: Uuid, version: u32, name: &str) {
    // The server's copy doesn't queue its own changes, except for this one.
    ws.set_sync_enabled(true);
    let recorded = ws.record_call_sheet_opened(day, version, name);
    let outgoing = ws.take_outgoing();
    ws.set_sync_enabled(false);
    if !matches!(recorded, Ok(true)) {
        return;
    }
    for (doc, update) in outgoing {
        room.send(
            0,
            None,
            ServerMsg::Update {
                doc,
                data: protocol::encode(&update),
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prepro_core::{CastPatch, CrewPatch};

    #[test]
    fn finds_the_right_day_and_my_call() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "X").unwrap();
        ws.import_script("INT. KITCHEN - NIGHT\n\nMARA\nHello.\n", "x")
            .unwrap();
        let a = ws.add_shoot_day("2027-01-04").unwrap().days[0].id;
        let b = ws.add_shoot_day("2027-01-06").unwrap().days[1].id;
        assert_eq!(pick_day(&ws, "2027-01-04"), Some(a));
        assert_eq!(pick_day(&ws, "2027-01-05"), Some(b));
        assert_eq!(pick_day(&ws, "2027-02-01"), Some(b));

        let crew = ws
            .add_crew(&CrewPatch {
                name: Some("Ana Ruiz".into()),
                role: Some("Gaffer".into()),
                ..Default::default()
            })
            .unwrap();
        ws.update_crew_call(a, crew[0].id, "6:00 AM").unwrap();
        ws.update_call_times(
            a,
            &prepro_core::CallTimesPatch {
                crew_call: Some("7:00 AM".into()),
                ..Default::default()
            },
        )
        .unwrap();
        let board = ws.board();
        let sid = board.unscheduled[0].sid.clone();
        ws.move_strip(&sid, Some(a), 0).unwrap();
        let mara = ws.add_element("cast", "MARA", "").unwrap();
        ws.update_cast(
            mara.id,
            &CastPatch {
                actor: Some("Sam Lee".into()),
                ..Default::default()
            },
        )
        .unwrap();
        ws.update_cast_call(
            a,
            Some(mara.id),
            "MARA",
            &prepro_core::CastCallPatch {
                on_set: Some("8:00 AM".into()),
                makeup: Some("7:15 AM".into()),
                ..Default::default()
            },
        )
        .unwrap();
        let sheet = ws.call_sheet(a).unwrap();
        let ana = my_call(&sheet, " ana ruiz").unwrap();
        assert_eq!(
            (ana.as_what.as_str(), ana.call.as_str()),
            ("Gaffer", "6:00 AM")
        );
        let sam = my_call(&sheet, "Sam Lee").unwrap();
        assert_eq!(sam.as_what, "MARA");
        assert_eq!(sam.call, "8:00 AM");
        assert_eq!(sam.details, vec![("Makeup".into(), "7:15 AM".into())]);
        assert!(my_call(&sheet, "Nobody").is_none());
    }
}
