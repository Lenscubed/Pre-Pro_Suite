//! The optional online lookups for locations and call sheets: OpenStreetMap
//! for addresses (Nominatim) and hospitals (Overpass), and the US National
//! Weather Service for forecasts. They are off until the person turns them
//! on, and run only when they press a button or open a call sheet. Each
//! service asks apps to name themselves, so requests carry the app's name
//! and its project page, and nothing about the person.

use std::time::Duration;

use prepro_core::geo::{self, Hospital, LatLon, Place};

type CmdResult<T> = Result<T, String>;

fn client() -> CmdResult<reqwest::Client> {
    // The same TLS provider as sync (ring keeps the license check clean).
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    reqwest::Client::builder()
        .user_agent(concat!(
            "Pre-Pro Suite/",
            env!("CARGO_PKG_VERSION"),
            " (+https://github.com/Lenscubed/Pre-Pro_Suite)"
        ))
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())
}

fn offline(e: reqwest::Error) -> String {
    if e.is_timeout() || e.is_connect() {
        "Couldn't reach the internet. Check your connection and try again.".into()
    } else {
        format!("The lookup didn't work: {e}")
    }
}

async fn get(url: &str) -> CmdResult<String> {
    let r = client()?.get(url).send().await.map_err(offline)?;
    if !r.status().is_success() {
        return Err(format!(
            "The lookup didn't work (error {}).",
            r.status().as_u16()
        ));
    }
    r.text().await.map_err(offline)
}

/// Places that match an address, best first.
#[tauri::command]
pub async fn lookup_address(address: String) -> CmdResult<Vec<Place>> {
    if address.trim().is_empty() {
        return Ok(Vec::new());
    }
    Ok(geo::parse_nominatim(
        &get(&geo::nominatim_url(&address)).await?,
    ))
}

/// Hospitals near a position, ones with an emergency room first. Busy
/// servers are common, so each public server is tried in turn.
#[tauri::command]
pub async fn find_hospitals(lat: f64, lon: f64) -> CmdResult<Vec<Hospital>> {
    let at = LatLon { lat, lon };
    let c = client()?;
    let body = format!("data={}", geo::url_encode(&geo::hospitals_query(at)));
    let mut busy = false;
    for url in geo::OVERPASS_URLS {
        let sent = c
            .post(url)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body(body.clone())
            .timeout(Duration::from_secs(20))
            .send()
            .await;
        match sent {
            Ok(r) if r.status().is_success() => {
                if let Ok(text) = r.text().await
                    && text.trim_start().starts_with('{')
                {
                    return Ok(geo::parse_hospitals(&text, at));
                }
                busy = true;
            }
            // Busy, timed out, or down: try the next server.
            Ok(_) => busy = true,
            Err(e) if e.is_timeout() => busy = true,
            Err(_) => {}
        }
    }
    Err(if busy {
        "The hospital search servers are busy right now. Try again in a few minutes, or type the hospital in yourself.".into()
    } else {
        "Couldn't reach the internet. Check your connection and try again.".into()
    })
}

/// The forecast for a date at a position, in the US only. None when the
/// place is outside the US or the date is beyond the forecast (about a week).
#[tauri::command]
pub async fn fetch_forecast(lat: f64, lon: f64, date: String) -> CmdResult<Option<String>> {
    let at = LatLon { lat, lon };
    let c = client()?;
    let r = c
        .get(geo::nws_points_url(at))
        .send()
        .await
        .map_err(offline)?;
    if r.status().as_u16() == 404 {
        return Ok(None); // outside the US
    }
    let Some(url) = geo::parse_nws_points(&r.text().await.map_err(offline)?) else {
        return Ok(None);
    };
    Ok(geo::parse_nws_forecast(&get(&url).await?, &date))
}
