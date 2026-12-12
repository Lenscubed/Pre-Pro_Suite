//! Change alerts: when the schedule or call sheets change, the server emails
//! the crew a short note with their own link. There is no official mail
//! service; alerts go out through the production's own email account, which
//! the producer sets up once. Each person can be left out of alerts.
//!
//! Changes are gathered until things have been quiet for a few minutes, so
//! a producer moving ten strips sends one email, not ten.

use prepro_core::Comment;
use std::time::{Duration, Instant};

use lettre::message::{Mailbox, header::ContentType};
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use prepro_core::{PublishedSheet, Workspace};
use serde::{Deserialize, Serialize};

/// How to send email: the production's own account.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailSettings {
    /// e.g. `smtp.gmail.com`.
    pub host: String,
    /// 587 for STARTTLS (most providers), 465 for TLS.
    pub port: u16,
    /// `starttls`, `tls`, or `none` (only for a mail server on the same network).
    pub security: String,
    pub username: String,
    /// Kept only on the server. Never sent back to the app.
    #[serde(default)]
    pub password: String,
    /// The address emails come from, e.g. `office@myfilm.com`.
    pub from: String,
}

/// The settings as the app sees them: no password, only whether one is set.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailView {
    pub host: String,
    pub port: u16,
    pub security: String,
    pub username: String,
    pub has_password: bool,
    pub from: String,
}

impl MailSettings {
    pub fn view(&self) -> MailView {
        MailView {
            host: self.host.clone(),
            port: self.port,
            security: self.security.clone(),
            username: self.username.clone(),
            has_password: !self.password.is_empty(),
            from: self.from.clone(),
        }
    }

    fn transport(&self) -> Result<AsyncSmtpTransport<Tokio1Executor>, String> {
        crate::client::tls();
        let host = self.host.trim();
        if host.is_empty() {
            return Err("set the email server first".into());
        }
        let tls = || {
            TlsParameters::new(host.to_owned())
                .map_err(|e| format!("couldn't set up a secure connection to {host}: {e}"))
        };
        let mut b = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(host)
            .port(self.port)
            .timeout(Some(Duration::from_secs(20)));
        b = match self.security.as_str() {
            "tls" => b.tls(Tls::Wrapper(tls()?)),
            "none" => b.tls(Tls::None),
            _ => b.tls(Tls::Required(tls()?)),
        };
        if !self.username.is_empty() {
            b = b.credentials(Credentials::new(
                self.username.clone(),
                self.password.clone(),
            ));
        }
        Ok(b.build())
    }

    /// Sends one plain-text email.
    pub async fn send(
        &self,
        to: &str,
        to_name: &str,
        subject: &str,
        body: &str,
    ) -> Result<(), String> {
        let from: Mailbox = self
            .from
            .trim()
            .parse()
            .map_err(|_| format!("\"{}\" isn't an email address", self.from))?;
        let to: Mailbox = format!("{} <{}>", to_name.replace(['<', '>', '"'], ""), to.trim())
            .parse()
            .or_else(|_| to.trim().parse())
            .map_err(|_| format!("\"{to}\" isn't an email address"))?;
        let msg = Message::builder()
            .from(from)
            .to(to)
            .subject(subject)
            .header(ContentType::TEXT_PLAIN)
            .body(body.to_owned())
            .map_err(|e| e.to_string())?;
        self.transport()?
            .send(msg)
            .await
            .map(|_| ())
            .map_err(|e| format!("the email server said no: {e}"))
    }
}

/// Changes waiting to be announced.
#[derive(Debug, Default)]
pub(crate) struct Pending {
    since: Option<Instant>,
    last: Option<Instant>,
    by: Vec<String>,
}

impl Pending {
    pub(crate) fn note(&mut self, who: &str) {
        let now = Instant::now();
        self.since.get_or_insert(now);
        self.last = Some(now);
        if !self.by.iter().any(|b| b == who) {
            self.by.push(who.to_owned());
        }
    }

    /// Takes the batch once it has been quiet for `quiet`, or has waited
    /// for 30 minutes in all.
    pub(crate) fn take_if_ready(&mut self, quiet: Duration) -> Option<Vec<String>> {
        let (since, last) = (self.since?, self.last?);
        if last.elapsed() >= quiet || since.elapsed() >= Duration::from_secs(30 * 60) {
            let by = std::mem::take(&mut self.by);
            *self = Self::default();
            Some(by)
        } else {
            None
        }
    }
}

fn nice_date(iso: &str) -> String {
    chrono::NaiveDate::parse_from_str(iso, "%Y-%m-%d")
        .map(|d| d.format("%A, %B %-d").to_string())
        .unwrap_or_else(|_| {
            if iso.is_empty() {
                "no date yet".into()
            } else {
                iso.to_owned()
            }
        })
}

/// The email for one person.
pub(crate) fn compose(
    ws: &Workspace,
    to_name: &str,
    by: &[String],
    link: &str,
) -> (String, String) {
    let title = ws.project().manifest().title.clone();
    let subject = format!("{title}: the schedule changed");
    let mut body =
        format!("Hi {to_name},\n\nThe shooting schedule or call sheets for \"{title}\" changed");
    if !by.is_empty() {
        body.push_str(&format!(" (by {})", by.join(", ")));
    }
    body.push_str(".\n\n");
    let board = ws.board();
    for d in &board.days {
        let call = ws
            .call_sheet(d.id)
            .map(|s| s.times.crew_call)
            .unwrap_or_default();
        let scenes: Vec<String> = d
            .strips
            .iter()
            .filter_map(|s| match s {
                prepro_core::BoardStrip::Scene { scene } => Some(scene.number.clone()),
                _ => None,
            })
            .collect();
        body.push_str(&format!("{} · {}", d.label(), nice_date(&d.date)));
        if !call.is_empty() {
            body.push_str(&format!(" · crew call {call}"));
        }
        if !scenes.is_empty() {
            body.push_str(&format!(" · scenes {}", scenes.join(", ")));
        }
        body.push('\n');
    }
    body.push_str(&format!(
        "\nYour call sheet, always up to date: {link}\n\n\
         To stop these emails, ask your producer to turn off alerts for you.\n\
         Sent by your production's Pre-Pro Suite sync server.\n"
    ));
    (subject, body)
}

/// The email to someone mentioned with `@` in a comment.
pub(crate) fn compose_mention(
    title: &str,
    c: &Comment,
    to_name: &str,
    link: &str,
) -> (String, String) {
    let place = if c.place.is_empty() {
        String::new()
    } else {
        format!(" on {}", c.place)
    };
    let subject = format!("{title}: {} mentioned you{place}", c.author);
    let quote: String = c.text.lines().map(|l| format!("> {l}\n")).collect();
    let body = format!(
        "Hi {to_name},\n\n{} mentioned you in a comment{place}:\n\n{quote}\n\
         Open the production in Pre-Pro Suite to reply. Your call sheet: {link}\n\n\
         To stop these emails, ask your producer to turn off alerts for you.\n\
         Sent by your production's Pre-Pro Suite sync server.\n",
        c.author
    );
    (subject, body)
}

/// The email that goes out when a call sheet is published.
/// The invite email: who it's from, the link, and what opening it does.
pub(crate) fn compose_invite(
    production: &str,
    to_name: &str,
    from: &str,
    link: &str,
) -> (String, String) {
    let subject = format!("You're invited to {production}");
    let from = if from.is_empty() {
        "Your producer".to_string()
    } else {
        from.to_string()
    };
    let body = format!(
        "Hi {to_name},\n\n{from} invited you to work on {production} in Pre-Pro Suite.\n\n\
         Open your link:\n{link}\n\n\
         On a computer it shows how to install the app and join. On a phone it opens your call sheet.\n\n\
         This link is yours alone, so please don't share it.\n"
    );
    (subject, body)
}

pub(crate) fn compose_published(p: &PublishedSheet, to_name: &str, link: &str) -> (String, String) {
    let sheet = &p.sheet;
    let date = nice_date(&sheet.date);
    let label = sheet.label();
    let subject = if p.version > 1 {
        format!(
            "{}: call sheet for {label}, {date} (updated, version {})",
            sheet.production, p.version
        )
    } else {
        format!("{}: call sheet for {label}, {date}", sheet.production)
    };
    let mut body = format!(
        "Hi {to_name},\n\nThe call sheet for {label} of {} ({date}) is out",
        sheet.day_count
    );
    if p.version > 1 {
        body.push_str(&format!(
            ". This is version {}, and it replaces the earlier one",
            p.version
        ));
    }
    if !p.by.is_empty() {
        body.push_str(&format!(" (sent by {})", p.by));
    }
    body.push_str(".\n\n");
    if let Some(mine) = crate::phone::my_call(sheet, to_name)
        && !mine.call.is_empty()
    {
        body.push_str(&format!("Your call ({}): {}\n", mine.as_what, mine.call));
        for (label, v) in &mine.details {
            body.push_str(&format!("{label}: {v}\n"));
        }
    }
    for (label, v) in [
        ("Crew call", &sheet.times.crew_call),
        ("Shooting call", &sheet.times.shoot_call),
        ("Weather", &sheet.times.weather),
    ] {
        if !v.is_empty() {
            body.push_str(&format!("{label}: {v}\n"));
        }
    }
    let scenes: Vec<&str> = sheet.scenes.iter().map(|s| s.number.as_str()).collect();
    if !scenes.is_empty() {
        body.push_str(&format!("Scenes: {}\n", scenes.join(", ")));
    }
    body.push_str(&format!(
        "\nThe full call sheet: {link}\n\n\
         To stop these emails, ask your producer to turn off alerts for you.\n\
         Sent by your production's Pre-Pro Suite sync server.\n"
    ));
    (subject, body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_for_things_to_go_quiet() {
        let mut p = Pending::default();
        assert!(p.take_if_ready(Duration::ZERO).is_none());
        p.note("Jo");
        p.note("Ana");
        p.note("Jo");
        assert!(p.take_if_ready(Duration::from_secs(60)).is_none());
        assert_eq!(
            p.take_if_ready(Duration::ZERO),
            Some(vec!["Jo".into(), "Ana".into()])
        );
        assert!(p.take_if_ready(Duration::ZERO).is_none());
    }

    #[test]
    fn writes_a_mention_note() {
        let c = Comment {
            id: prepro_core::Uuid::new_v4(),
            target: "scene:a".into(),
            author: "Dana".into(),
            text: "@Sam can we get the blue van?\nThanks".into(),
            at: String::new(),
            resolved: false,
            mentions: vec!["Sam".into()],
            parent: None,
            place: "Scene 3: Road".into(),
            link: String::new(),
        };
        let (subject, body) = compose_mention("Night", &c, "Sam", "https://x/join/t");
        assert_eq!(subject, "Night: Dana mentioned you on Scene 3: Road");
        assert!(body.contains("> @Sam can we get the blue van?\n> Thanks"));
        assert!(body.contains("https://x/join/t"));
    }

    #[test]
    fn writes_a_plain_note() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "The Long Night").unwrap();
        ws.import_script("INT. KITCHEN - NIGHT\n\nHi.\n", "x")
            .unwrap();
        let day = ws.add_shoot_day("2027-01-04").unwrap().days[0].id;
        let sid = ws.board().unscheduled[0].sid.clone();
        ws.move_strip(&sid, Some(day), 0).unwrap();
        let (subject, body) = compose(&ws, "Ana", &["Jo".into()], "https://x/join/abc");
        assert_eq!(subject, "The Long Night: the schedule changed");
        assert!(body.contains("(by Jo)"), "{body}");
        assert!(
            body.contains("Day 1 · Monday, January 4 · scenes 1"),
            "{body}"
        );
        assert!(body.contains("https://x/join/abc"));
    }

    #[test]
    fn writes_a_published_call_sheet_note() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "The Long Night").unwrap();
        ws.import_script("INT. KITCHEN - NIGHT\n\nHi.\n", "x")
            .unwrap();
        let day = ws.add_shoot_day("2027-01-04").unwrap().days[0].id;
        let sid = ws.board().unscheduled[0].sid.clone();
        ws.move_strip(&sid, Some(day), 0).unwrap();
        ws.add_crew(&prepro_core::CrewPatch {
            name: Some("Ana".into()),
            role: Some("Gaffer".into()),
            ..Default::default()
        })
        .unwrap();
        ws.update_call_times(
            day,
            &prepro_core::CallTimesPatch {
                crew_call: Some("7am".into()),
                ..Default::default()
            },
        )
        .unwrap();
        ws.publish_call_sheet(day, "Jo").unwrap();
        ws.publish_call_sheet(day, "Jo").unwrap();
        let p = ws.published_call_sheet(day, 2).unwrap();
        let (subject, body) = compose_published(&p, "Ana", "https://x/join/abc");
        assert_eq!(
            subject,
            "The Long Night: call sheet for Day 1, Monday, January 4 (updated, version 2)"
        );
        assert!(body.contains("This is version 2"), "{body}");
        assert!(body.contains("Your call (Gaffer): 7am"), "{body}");
        assert!(body.contains("Scenes: 1"), "{body}");
        assert!(body.contains("https://x/join/abc"));
    }
}
