//! The script laid out as printed pages, the way screenplays are: Courier
//! 12 point, ten characters to the inch, 54 lines a page, each element at
//! its usual indent. Page numbers can be locked, so a revision never
//! renumbers pages: text that grows past a locked page goes on 12A, 12B.
//! Sides (a shoot day's pages) and lined scripts are built from these pages.

use serde::{Deserialize, Serialize};
use yrs::{Any, Doc, Map, Out, ReadTxn, Transact};

use crate::fountain::ElementKind;
use crate::script::Block;

/// Body lines on a page, after the header line and margins.
pub const LINES_PER_PAGE: usize = 54;

/// Indent from the left margin and width, both in characters.
fn shape(kind: ElementKind) -> (usize, usize) {
    match kind {
        ElementKind::SceneHeading | ElementKind::Action => (0, 60),
        ElementKind::Character => (22, 38),
        ElementKind::Parenthetical => (16, 25),
        ElementKind::Dialogue => (10, 35),
        ElementKind::Transition | ElementKind::Centered => (0, 60),
    }
}

/// One printed line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub kind: ElementKind,
    pub text: String,
    /// Characters from the left margin.
    pub indent: usize,
    /// "left", "right" (transitions), or "center".
    pub align: String,
    /// Index of the paragraph it comes from.
    pub block: usize,
    /// The scene it belongs to (its heading's id); None before the first scene.
    pub sid: Option<String>,
    /// The scene number, on heading lines only (printed in both margins).
    pub scene_number: Option<String>,
    /// Who speaks it, on character cues, parentheticals, and dialogue.
    pub speaker: Option<String>,
    /// The revision that changed it, for the asterisk in the margin.
    pub rev: Option<String>,
}

/// A printed page: its number and 54 slots, each a line or a blank.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page {
    pub number: String,
    pub lines: Vec<Option<Line>>,
}

impl Page {
    /// Scenes with at least one line on this page.
    pub fn scenes(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for l in self.lines.iter().flatten() {
            if let Some(s) = &l.sid
                && !out.contains(s)
            {
                out.push(s.clone());
            }
        }
        out
    }
}

/// Where a locked page starts: the paragraph, as the scene and how many
/// paragraphs into it, and how many of that paragraph's lines are on the
/// page before. Scene ids stay put through edits, so pages keep their place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Anchor {
    pub number: String,
    pub sid: Option<String>,
    pub nth: usize,
    pub line: usize,
}

/// Word-wraps `text` to `width` characters.
pub fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let mut word = word.to_owned();
            // A word longer than the line is cut.
            while word.chars().count() > width {
                if !line.is_empty() {
                    out.push(std::mem::take(&mut line));
                }
                let head: String = word.chars().take(width).collect();
                word = word.chars().skip(width).collect();
                out.push(head);
            }
            let need = line.chars().count() + usize::from(!line.is_empty()) + word.chars().count();
            if need > width && !line.is_empty() {
                out.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(&word);
        }
        out.push(line);
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

/// The speaker's name in a cue: "MARA (V.O.)" is MARA.
pub fn speaker_name(cue: &str) -> String {
    let c = cue.trim().trim_start_matches('@');
    let c = c.split('(').next().unwrap_or(c);
    c.trim().trim_end_matches('^').trim().to_uppercase()
}

/// A paragraph turned into lines, before it is placed on pages.
struct Laid {
    block: usize,
    kind: ElementKind,
    lines: Vec<Line>,
    /// Blank lines before it, when it isn't at the top of a page.
    space: usize,
    /// Its place for anchors: scene and paragraphs into the scene.
    sid: Option<String>,
    nth: usize,
}

fn lay_out(blocks: &[Block]) -> Vec<Laid> {
    let mut out = Vec::new();
    let mut sid: Option<String> = None;
    let mut number: Option<String> = None;
    let mut nth = 0;
    let mut speaker: Option<String> = None;
    for (i, b) in blocks.iter().enumerate() {
        if b.kind == ElementKind::SceneHeading {
            sid = b.sid.clone().or_else(|| Some(format!("#{i}")));
            number = b.number.clone();
            nth = 0;
        } else {
            nth += 1;
        }
        match b.kind {
            ElementKind::Character => speaker = Some(speaker_name(&b.text)),
            ElementKind::Parenthetical | ElementKind::Dialogue => {}
            _ => speaker = None,
        }
        let (indent, width) = shape(b.kind);
        let text = match b.kind {
            ElementKind::SceneHeading | ElementKind::Character | ElementKind::Transition => {
                b.text.to_uppercase()
            }
            _ => b.text.clone(),
        };
        let align = match b.kind {
            ElementKind::Transition => "right",
            ElementKind::Centered => "center",
            _ => "left",
        };
        let lines = wrap(text.trim(), width)
            .into_iter()
            .enumerate()
            .map(|(k, t)| Line {
                kind: b.kind,
                text: t,
                indent,
                align: align.into(),
                block: i,
                sid: sid.clone(),
                scene_number: (b.kind == ElementKind::SceneHeading && k == 0)
                    .then(|| number.clone())
                    .flatten(),
                speaker: matches!(
                    b.kind,
                    ElementKind::Character | ElementKind::Parenthetical | ElementKind::Dialogue
                )
                .then(|| speaker.clone())
                .flatten(),
                rev: b.rev.clone(),
            })
            .collect();
        let space = match b.kind {
            ElementKind::Parenthetical | ElementKind::Dialogue => 0,
            _ => 1,
        };
        out.push(Laid {
            block: i,
            kind: b.kind,
            lines,
            space,
            sid: sid.clone(),
            nth,
        });
    }
    out
}

/// Where each locked page starts now: (paragraph index in the layout, line),
/// with its number. A page whose paragraph is gone starts after the rest of
/// its scene; a page whose whole scene was cut is dropped (its number is
/// skipped, as when pages are omitted in a revision).
fn resolve(locks: &[Anchor], laid: &[Laid]) -> Vec<(usize, usize, String)> {
    let mut out: Vec<(usize, usize, String)> = Vec::new();
    for a in locks {
        let at = match laid.iter().position(|x| x.sid == a.sid && x.nth == a.nth) {
            Some(i) => Some((i, a.line.min(laid[i].lines.len()))),
            None => laid
                .iter()
                .rposition(|x| x.sid == a.sid)
                .map(|i| (i + 1, 0))
                .filter(|(i, _)| *i < laid.len()),
        };
        if let Some((i, line)) = at
            && out.last().is_none_or(|(pi, pl, _)| (i, line) > (*pi, *pl))
        {
            out.push((i, line, a.number.clone()));
        }
    }
    out
}

/// Places lines on pages. `locks` (in page order) force page breaks where
/// locked pages start; without them pages are numbered 1, 2, 3.
pub fn paginate(blocks: &[Block], locks: &[Anchor]) -> Vec<Page> {
    let laid = lay_out(blocks);
    let starts = resolve(locks, &laid);
    let locked = !starts.is_empty();
    let mut pages: Vec<Page> = Vec::new();
    let mut cur: Vec<Option<Line>> = Vec::new();
    // The number in force, and how many overflow pages (A, B…) followed it.
    let mut base = "1".to_owned();
    let mut overflow = 0usize;
    let mut next_plain = 2usize;
    let mut next_lock = 0usize;

    fn push_page(pages: &mut Vec<Page>, cur: &mut Vec<Option<Line>>, number: String) {
        while cur.len() < LINES_PER_PAGE {
            cur.push(None);
        }
        pages.push(Page {
            number,
            lines: std::mem::take(cur),
        });
    }
    fn number_of(base: &str, overflow: usize) -> String {
        if overflow == 0 {
            base.to_owned()
        } else {
            format!("{base}{}", crate::shots::letters(overflow - 1))
        }
    }
    // The number for a page that fills up, and what the next one is called.
    let turn = |base: &mut String, overflow: &mut usize, next_plain: &mut usize| -> String {
        if locked {
            let n = number_of(base, *overflow);
            *overflow += 1;
            n
        } else {
            let n = std::mem::replace(base, next_plain.to_string());
            *next_plain += 1;
            n
        }
    };

    for (i, l) in laid.iter().enumerate() {
        let mut start = 0usize;
        while next_lock < starts.len() && starts[next_lock].0 == i {
            let (_, split, ref number) = starts[next_lock];
            if split > start {
                place(
                    &mut pages,
                    &mut cur,
                    &l.lines[start..split],
                    l.space,
                    &mut |p, c| {
                        let n = turn(&mut base, &mut overflow, &mut next_plain);
                        push_page(p, c, n);
                    },
                );
                start = split;
            }
            if !cur.is_empty() {
                let n = number_of(&base, overflow);
                push_page(&mut pages, &mut cur, n);
            }
            base = number.clone();
            overflow = 0;
            next_lock += 1;
        }
        let lines = &l.lines[start..];
        // Keep a heading or a character cue with what follows it.
        let follow = match l.kind {
            ElementKind::SceneHeading => 2,
            ElementKind::Character => laid
                .get(i + 1)
                .filter(|x| matches!(x.kind, ElementKind::Parenthetical | ElementKind::Dialogue))
                .map_or(0, |x| x.lines.len().min(2)),
            _ => 0,
        };
        let space = if cur.is_empty() || start > 0 {
            0
        } else {
            l.space
        };
        let need = space + lines.len() + follow;
        let short = follow > 0 || lines.len() <= 2;
        if !cur.is_empty() && cur.len() + need > LINES_PER_PAGE && need <= LINES_PER_PAGE && short {
            let n = turn(&mut base, &mut overflow, &mut next_plain);
            push_page(&mut pages, &mut cur, n);
        }
        place(
            &mut pages,
            &mut cur,
            lines,
            if start > 0 { 0 } else { l.space },
            &mut |p, c| {
                let n = turn(&mut base, &mut overflow, &mut next_plain);
                push_page(p, c, n);
            },
        );
    }
    if !cur.is_empty() || pages.is_empty() {
        let n = number_of(&base, overflow);
        push_page(&mut pages, &mut cur, n);
    }
    pages
}

/// Called when a page fills up: closes it and starts the next.
type NewPage<'a> = dyn FnMut(&mut Vec<Page>, &mut Vec<Option<Line>>) + 'a;

fn place(
    pages: &mut Vec<Page>,
    cur: &mut Vec<Option<Line>>,
    lines: &[Line],
    space: usize,
    new_page: &mut NewPage,
) {
    if !cur.is_empty() {
        for _ in 0..space {
            if cur.len() < LINES_PER_PAGE {
                cur.push(None);
            }
        }
    }
    for line in lines {
        if cur.len() >= LINES_PER_PAGE {
            new_page(pages, cur);
        }
        cur.push(Some(line.clone()));
    }
}

/// Anchors for the pages as they are now, to lock them.
pub fn anchors(blocks: &[Block], pages: &[Page]) -> Vec<Anchor> {
    let laid = lay_out(blocks);
    let mut out = Vec::new();
    let mut seen_lines: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    for p in pages {
        let first = p.lines.iter().flatten().next();
        match first {
            Some(line) => {
                let l = laid
                    .iter()
                    .find(|x| x.block == line.block)
                    .expect("line from a laid block");
                out.push(Anchor {
                    number: p.number.clone(),
                    sid: l.sid.clone(),
                    nth: l.nth,
                    line: *seen_lines.get(&line.block).unwrap_or(&0),
                });
            }
            None => out.push(Anchor {
                number: p.number.clone(),
                sid: None,
                nth: 0,
                line: 0,
            }),
        }
        for l in p.lines.iter().flatten() {
            *seen_lines.entry(l.block).or_default() += 1;
        }
    }
    out
}

// --- Locking, stored in the script document -----------------------------------

const PAGES_MAP: &str = "pages";

/// The locked page anchors and when they were locked, if pages are locked.
pub fn locked(doc: &Doc) -> Option<(Vec<Anchor>, String)> {
    let txn = doc.transact();
    let map = txn.get_map(PAGES_MAP)?;
    let Some(Out::Any(Any::String(json))) = map.get(&txn, "locked") else {
        return None;
    };
    let when = match map.get(&txn, "locked_at") {
        Some(Out::Any(Any::String(s))) => s.to_string(),
        _ => String::new(),
    };
    serde_json::from_str(&json).ok().map(|a| (a, when))
}

pub fn set_locked(doc: &Doc, anchors: Option<&[Anchor]>, when: &str) {
    let map = doc.get_or_insert_map(PAGES_MAP);
    let mut txn = doc.transact_mut();
    match anchors {
        Some(a) => {
            map.insert(
                &mut txn,
                "locked",
                serde_json::to_string(a).unwrap_or_default(),
            );
            map.insert(&mut txn, "locked_at", when);
        }
        None => {
            map.remove(&mut txn, "locked");
            map.remove(&mut txn, "locked_at");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(kind: ElementKind, text: &str) -> Block {
        Block {
            kind,
            text: text.into(),
            spans: vec![],
            sid: None,
            number: None,
            rev: None,
        }
    }

    fn heading(n: &str, text: &str) -> Block {
        Block {
            sid: Some(format!("s{n}")),
            number: Some(n.into()),
            ..b(ElementKind::SceneHeading, text)
        }
    }

    fn script(scenes: usize, action_lines: usize) -> Vec<Block> {
        let mut out = Vec::new();
        for n in 1..=scenes {
            out.push(heading(&n.to_string(), "INT. KITCHEN - NIGHT"));
            out.push(b(ElementKind::Action, &"word ".repeat(12 * action_lines)));
            out.push(b(ElementKind::Character, "MARA (V.O.)"));
            out.push(b(ElementKind::Dialogue, "Hello there."));
        }
        out
    }

    #[test]
    fn workspace_locks_pages_and_builds_sides() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = crate::Workspace::create(dir.path().join("p"), "Short").unwrap();
        let mut src = String::from("Title: Short\n\n");
        for n in 1..=10 {
            src.push_str(&format!(
                "INT. ROOM {n} - DAY\n\n{}\n\nMARA\nLine {n}.\n\n",
                "Rain falls on the roof. ".repeat(20)
            ));
        }
        let script = ws
            .import_script(&src, "short.fountain")
            .unwrap()
            .document
            .id;
        let before = ws.script_pages(script).unwrap();
        assert!(before.len() >= 2);
        let info = ws.lock_pages(script, true).unwrap();
        assert!(info.locked_at.is_some());
        assert!(info.added.is_empty());
        assert_eq!(ws.script_pages(script).unwrap(), before);

        // Sides for a day with scene 3: just the pages it's on.
        let b = ws.add_shoot_day("2027-01-04").unwrap();
        let day = b.days[0].id;
        let sid = b.unscheduled[2].sid.clone();
        ws.move_strip(&sid, Some(day), 0).unwrap();
        let sides = ws.sides(day).unwrap();
        assert_eq!(sides.len(), 1);
        assert!(!sides[0].pages.is_empty());
        assert!(sides[0].pages.iter().all(|p| p.scenes().contains(&sid)));
        assert_eq!(sides[0].keep.as_deref(), Some(&[sid][..]));

        let info = ws.lock_pages(script, false).unwrap();
        assert!(info.locked_at.is_none());
    }

    #[test]
    fn wraps_words() {
        assert_eq!(wrap("one two three", 7), ["one two", "three"]);
        assert_eq!(wrap("abcdefghij", 4), ["abcd", "efgh", "ij"]);
        assert_eq!(wrap("", 10), [""]);
        assert_eq!(speaker_name("Mara (V.O.)"), "MARA");
        assert_eq!(speaker_name("@McCLANE ^"), "MCCLANE");
    }

    #[test]
    fn pages_are_full_and_numbered() {
        // Each scene: heading, blank, 6 action lines, blank, cue, line = 11 lines + 1 blank between.
        let blocks = script(12, 6);
        let pages = paginate(&blocks, &[]);
        assert!(pages.len() >= 2);
        assert_eq!(
            pages
                .iter()
                .map(|p| p.number.as_str())
                .take(3)
                .collect::<Vec<_>>(),
            ["1", "2", "3"][..pages.len().min(3)]
        );
        for p in &pages {
            assert_eq!(p.lines.len(), LINES_PER_PAGE);
            // A heading or cue never sits on a page's last line.
            let last = p.lines.iter().rposition(Option::is_some).unwrap();
            let k = p.lines[last].as_ref().unwrap().kind;
            assert!(
                k != ElementKind::SceneHeading && k != ElementKind::Character,
                "{p:?}"
            );
        }
        // Dialogue carries its speaker.
        let d = pages
            .iter()
            .flat_map(|p| p.lines.iter().flatten())
            .find(|l| l.kind == ElementKind::Dialogue)
            .unwrap();
        assert_eq!(d.speaker.as_deref(), Some("MARA"));
        assert_eq!(d.indent, 10);
        // Every line of every block is placed once.
        let placed: usize = pages.iter().map(|p| p.lines.iter().flatten().count()).sum();
        assert_eq!(
            placed,
            lay_out(&blocks)
                .iter()
                .map(|l| l.lines.len())
                .sum::<usize>()
        );
    }

    #[test]
    fn locked_pages_keep_numbers() {
        let blocks = script(12, 6);
        let pages = paginate(&blocks, &[]);
        let locks = anchors(&blocks, &pages);
        // Unchanged: the same pages.
        assert_eq!(paginate(&blocks, &locks), pages);
        // Scene 1 grows by a page: page 1 overflows onto 1A, and page 2 is still 2.
        let mut grown = blocks.clone();
        grown[1].text = "word ".repeat(12 * 60);
        let after = paginate(&grown, &locks);
        let numbers: Vec<_> = after.iter().map(|p| p.number.clone()).collect();
        assert_eq!(&numbers[..2], ["1", "1A"]);
        assert!(numbers.contains(&"2".to_owned()));
        let two = after.iter().find(|p| p.number == "2").unwrap();
        assert_eq!(
            two.lines.iter().flatten().next(),
            pages[1].lines.iter().flatten().next()
        );
        grown[1].text = "word ".repeat(12 * 120);
        let numbers: Vec<_> = paginate(&grown, &locks)
            .iter()
            .map(|p| p.number.clone())
            .collect();
        assert_eq!(&numbers[..3], ["1", "1A", "1B"]);
        // Cutting every scene on page 2 drops that number; the rest keep theirs.
        let on_two = pages[1].scenes();
        let cut: Vec<Block> = {
            let mut keep = true;
            blocks
                .iter()
                .filter(|b| {
                    if b.kind == ElementKind::SceneHeading {
                        keep = !on_two.contains(b.sid.as_ref().unwrap())
                            || pages[0].scenes().contains(b.sid.as_ref().unwrap())
                            || pages[2].scenes().contains(b.sid.as_ref().unwrap());
                    }
                    keep
                })
                .cloned()
                .collect()
        };
        let after = paginate(&cut, &locks);
        assert!(after.iter().all(|p| p.lines.len() == LINES_PER_PAGE));
        assert!(after.iter().any(|p| p.number == "3"));
    }
}

// --- Workspace ----------------------------------------------------------------

/// What the Script page needs to know about its printed pages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PagesInfo {
    pub count: usize,
    /// `YYYY-MM-DD` when page numbers were locked; None when they aren't.
    pub locked_at: Option<String>,
    /// Pages added since locking (12A, 12B…).
    pub added: Vec<String>,
}

/// A printable set of pages and how to mark them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrintedScript {
    pub title: String,
    pub pages: Vec<Page>,
    /// Revision whose changes get an asterisk, and its name for the header.
    pub revision: Option<(String, String)>,
    /// Highlight this speaker's lines (an actor's highlighted script).
    pub highlight: Option<String>,
    /// Sides: only these scenes are shown; the rest of each page is crossed out.
    pub keep: Option<Vec<String>>,
    /// Lined script: a line per shot down the part of its scene it films.
    pub shots: Vec<LinedShot>,
}

/// One shot's line on a lined script.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinedShot {
    pub sid: String,
    pub number: String,
    /// First and last paragraph it films (indexes into the script's
    /// paragraphs); None for the whole scene.
    pub blocks: Option<(usize, usize)>,
    /// Speakers off camera in this shot, as cue names (MARA). Lines from
    /// cues marked O.S. or V.O. count as off camera too.
    pub off: Vec<String>,
}

impl crate::workspace::Workspace {
    /// A script laid out as printed pages, keeping locked page numbers.
    pub fn script_pages(&self, script: uuid::Uuid) -> crate::Result<Vec<Page>> {
        let doc = self.script_doc(script)?;
        let blocks = crate::script::blocks(doc);
        let locks = locked(doc).map(|(a, _)| a).unwrap_or_default();
        Ok(paginate(&blocks, &locks))
    }

    pub fn pages_info(&self, script: uuid::Uuid) -> crate::Result<PagesInfo> {
        let doc = self.script_doc(script)?;
        let pages = self.script_pages(script)?;
        let lock = locked(doc);
        let added = match &lock {
            Some((a, _)) => pages
                .iter()
                .map(|p| p.number.clone())
                .filter(|n| !a.iter().any(|x| &x.number == n))
                .collect(),
            None => Vec::new(),
        };
        Ok(PagesInfo {
            count: pages.len(),
            locked_at: lock.map(|(_, w)| w),
            added,
        })
    }

    /// Locks page numbers as the pages are now (or unlocks them), so later
    /// changes go on A and B pages instead of renumbering.
    pub fn lock_pages(&mut self, script: uuid::Uuid, lock: bool) -> crate::Result<PagesInfo> {
        self.require(crate::project::DocumentKind::Script)?;
        let pages = self.script_pages(script)?;
        let doc = self.script_doc(script)?;
        if lock {
            let blocks = crate::script::blocks(doc);
            let a = anchors(&blocks, &pages);
            set_locked(
                doc,
                Some(&a),
                &chrono::Utc::now().format("%Y-%m-%d").to_string(),
            );
        } else {
            set_locked(doc, None, "");
        }
        self.save_script_pub(script)?;
        self.pages_info(script)
    }

    fn printed(&self, script: uuid::Uuid) -> crate::Result<PrintedScript> {
        let revision = crate::revisions::revisions(self.script_doc(script)?)
            .pop()
            .map(|r| (r.id, format!("{} revision, {}", r.name, r.started)));
        let title = self
            .project
            .manifest()
            .documents
            .iter()
            .find(|d| d.id == script)
            .map(|d| d.title.clone())
            .unwrap_or_default();
        Ok(PrintedScript {
            title,
            pages: self.script_pages(script)?,
            revision,
            highlight: None,
            keep: None,
            shots: Vec::new(),
        })
    }

    /// The whole script as pages, optionally with one actor's lines
    /// highlighted (the character's name as the script writes it).
    pub fn printed_script(
        &self,
        script: uuid::Uuid,
        highlight: Option<&str>,
    ) -> crate::Result<PrintedScript> {
        let mut p = self.printed(script)?;
        p.highlight = highlight.map(speaker_name).filter(|h| !h.is_empty());
        Ok(p)
    }

    /// The script supervisor's lined script: a line for every shot down the
    /// part of its scene it films (the whole scene unless the shot says
    /// otherwise). With `filmed_only`, only shots ticked off as filmed.
    pub fn lined_script(
        &self,
        script: uuid::Uuid,
        filmed_only: bool,
    ) -> crate::Result<PrintedScript> {
        let mut p = self.printed(script)?;
        let blocks = crate::script::blocks(self.script_doc(script)?);
        // Where each scene's paragraphs start and end.
        let span = |sid: &str| -> Option<(usize, usize)> {
            let start = blocks.iter().position(|b| b.sid.as_deref() == Some(sid))?;
            let end = blocks[start + 1..]
                .iter()
                .position(|b| b.kind == ElementKind::SceneHeading)
                .map_or(blocks.len() - 1, |n| start + n);
            Some((start, end))
        };
        p.shots = self
            .shot_list()
            .into_iter()
            .filter(|s| s.scene.script == script)
            .flat_map(|s| {
                let scene = span(&s.scene.sid);
                s.shots
                    .into_iter()
                    .filter(|x| !filmed_only || x.done)
                    .map(move |x| LinedShot {
                        blocks: scene.and_then(|(a, b)| {
                            let (f, t) = crate::shots::covers_range(&x.covers)?;
                            Some(((a + f).min(b), (a + t).min(b)))
                        }),
                        off: x
                            .off_camera
                            .split(',')
                            .map(speaker_name)
                            .filter(|n| !n.is_empty())
                            .collect(),
                        sid: x.sid,
                        number: x.number,
                    })
            })
            .collect();
        Ok(p)
    }

    /// Sides: the pages of a shoot day's scenes, in shooting order, with
    /// everything else on those pages crossed out. One set per script.
    pub fn sides(&self, day: uuid::Uuid) -> crate::Result<Vec<PrintedScript>> {
        let board = self.board();
        let d = board
            .days
            .iter()
            .find(|d| d.id == day)
            .ok_or_else(|| crate::Error::Invalid(format!("no shoot day with id {day}")))?;
        let scenes: Vec<&crate::board::SceneStrip> = d
            .strips
            .iter()
            .filter_map(|s| match s {
                crate::board::BoardStrip::Scene { scene } => Some(scene),
                _ => None,
            })
            .collect();
        let mut scripts: Vec<uuid::Uuid> = Vec::new();
        for s in &scenes {
            if !scripts.contains(&s.script) {
                scripts.push(s.script);
            }
        }
        let mut out = Vec::new();
        for script in scripts {
            let mut p = self.printed(script)?;
            let keep: Vec<String> = scenes
                .iter()
                .filter(|s| s.script == script)
                .map(|s| s.sid.clone())
                .collect();
            let mut pages: Vec<Page> = Vec::new();
            for sid in &keep {
                for page in p.pages.iter().filter(|pg| pg.scenes().contains(sid)) {
                    if !pages.iter().any(|x| x.number == page.number) {
                        pages.push(page.clone());
                    }
                }
            }
            p.pages = pages;
            p.keep = Some(keep);
            out.push(p);
        }
        Ok(out)
    }
}
