//! Model bake-off: runs the app's whole tagging pass (word list, then the
//! model's check, label, and find steps, scene by scene) on a test set of
//! scripts and scores it against hand-checked answer keys.
//!
//! `cargo run --release -p prepro-model --example bakeoff -- <model.gguf> <testset dir> [name]`
//!
//! The test set holds `<script>.fountain` files and `<script>.gold` keys:
//!
//! ```text
//! == INT. KITCHEN - NIGHT
//! revolver: props
//! rain: special_effects/sound_music   (either category counts)
//! sink: ok                            (set dressing or unclear: not scored)
//! ```
//!
//! Only tags in action lines are scored. Set `BAKEOFF_FIND=native` to ask
//! for the find step with NuExtract's own JSON template instead of the
//! app's prompt.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;

use prepro_core::fountain::ElementKind;
use prepro_core::model_tags::{ModelLabel, ModelPhrase};
use prepro_core::workspace::Workspace;
use prepro_model::{Choice, MAX_PHRASES, Tagger};

struct Gold {
    heading: String,
    items: Vec<(String, Vec<String>)>,
}

fn read_gold(path: &Path) -> Vec<Gold> {
    let mut out: Vec<Gold> = Vec::new();
    for line in std::fs::read_to_string(path).unwrap().lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(h) = line.strip_prefix("== ") {
            out.push(Gold {
                heading: h.trim().to_owned(),
                items: Vec::new(),
            });
            continue;
        }
        let (name, cats) = line.rsplit_once(':').expect("phrase: category");
        out.last_mut().expect("== heading first").items.push((
            norm(name),
            cats.trim()
                .split('/')
                .map(|c| c.trim().to_owned())
                .collect(),
        ));
    }
    out
}

/// Lowercase words, without leading articles and possessives, lightly
/// singular, so "the Pistols" matches "pistol".
fn norm(s: &str) -> String {
    const SKIP: [&str; 9] = ["a", "an", "the", "his", "her", "their", "its", "some", "my"];
    let lower = s.to_lowercase().replace('’', "'");
    let words: Vec<String> = lower
        .split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '\''))
        .filter(|w| !w.is_empty())
        .map(|w| w.trim_end_matches("'s").to_owned())
        .collect();
    let start = words
        .iter()
        .take_while(|w| SKIP.contains(&w.as_str()))
        .count();
    words[start..]
        .iter()
        .map(|w| {
            if w.len() > 3 && w.ends_with('s') && !w.ends_with("ss") {
                w[..w.len() - 1].to_owned()
            } else {
                w.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whole-word containment either way.
fn same(a: &str, b: &str) -> bool {
    let has = |hay: &str, n: &str| format!(" {hay} ").contains(&format!(" {n} "));
    has(a, b) || has(b, a)
}

/// A tag found in an action line: (normalized name, category, shown name).
type Found = (String, String, String);
/// Tags per scene, by heading.
type SceneTags = Vec<(String, Vec<Found>)>;

/// Tags in action lines, per scene.
fn action_tags(ws: &Workspace, id: uuid::Uuid) -> SceneTags {
    let mut out: SceneTags = Vec::new();
    for b in ws.script_blocks(id).unwrap() {
        if b.kind == ElementKind::SceneHeading {
            out.push((b.text.trim().to_owned(), Vec::new()));
            continue;
        }
        let Some(scene) = out.last_mut() else {
            continue;
        };
        if b.kind != ElementKind::Action {
            continue;
        }
        let mut last: Option<(String, String)> = None;
        let mut text = String::new();
        let flush = |last: &Option<(String, String)>, text: &str, scene: &mut Vec<Found>| {
            if let Some((name, cat)) = last {
                let shown = if text.trim().is_empty() { name } else { text };
                let n = norm(shown);
                if !scene.iter().any(|(m, c, _)| *m == n && c == cat) {
                    scene.push((n, cat.clone(), shown.trim().to_owned()));
                }
            }
        };
        for s in &b.spans {
            let key = s
                .tag
                .as_ref()
                .filter(|t| !t.dropped() && t.category != "cast")
                .map(|t| (t.name.clone(), t.category.clone()));
            if key == last && key.is_some() {
                text.push_str(&s.text);
                continue;
            }
            flush(&last, &text, &mut scene.1);
            last = key;
            text = s.text.clone();
        }
        flush(&last, &text, &mut scene.1);
    }
    out
}

#[derive(Default, Clone, Copy)]
struct Score {
    gold: usize,
    found: usize,
    wrong_cat: usize,
    extra: usize,
    right: usize,
    ignored: usize,
}

impl Score {
    fn add(&mut self, o: Score) {
        self.gold += o.gold;
        self.found += o.found;
        self.wrong_cat += o.wrong_cat;
        self.extra += o.extra;
        self.right += o.right;
        self.ignored += o.ignored;
    }
    fn precision(&self) -> f64 {
        let shown = self.right + self.wrong_cat + self.extra;
        if shown == 0 {
            0.0
        } else {
            self.right as f64 / shown as f64
        }
    }
    fn recall(&self) -> f64 {
        if self.gold == 0 {
            0.0
        } else {
            self.found as f64 / self.gold as f64
        }
    }
}

fn score(gold: &Gold, tags: &[Found], log: bool) -> Score {
    let mut s = Score::default();
    let real: Vec<&(String, Vec<String>)> =
        gold.items.iter().filter(|(_, c)| c[0] != "ok").collect();
    s.gold = real.len();
    let mut hit = vec![false; real.len()];
    for (name, cat, shown) in tags {
        // Prefer an exact name, then containment.
        let g = real
            .iter()
            .position(|(n, _)| n == name)
            .or_else(|| real.iter().position(|(n, _)| same(n, name)));
        match g {
            Some(i) if real[i].1.contains(cat) => {
                if !hit[i] {
                    hit[i] = true;
                    s.found += 1;
                }
                s.right += 1;
                if log {
                    println!("      ok    {shown} => {cat}");
                }
            }
            Some(i) => {
                s.wrong_cat += 1;
                if log {
                    println!(
                        "      CAT   {shown} => {cat} (key: {})",
                        real[i].1.join("/")
                    );
                }
            }
            None if gold
                .items
                .iter()
                .any(|(n, c)| c[0] == "ok" && same(n, name)) =>
            {
                s.ignored += 1;
                if log {
                    println!("      ~     {shown} => {cat}");
                }
            }
            None => {
                s.extra += 1;
                if log {
                    println!("      EXTRA {shown} => {cat}");
                }
            }
        }
    }
    if log {
        for (i, (n, c)) in real.iter().enumerate() {
            if !hit[i] {
                println!("      MISS  {n} ({})", c.join("/"));
            }
        }
    }
    s
}

/// NuExtract's own way of asking: a JSON template of what to pull out.
fn native_find(t: &Tagger, scene: &str, choices: &[Choice]) -> Vec<(String, String)> {
    let words = prepro_model::scene_words(scene);
    if words.is_empty() {
        return Vec::new();
    }
    let mut template = String::from("{\n");
    for (i, c) in choices.iter().enumerate() {
        let comma = if i + 1 < choices.len() { "," } else { "" };
        template.push_str(&format!("    \"{}\": [\"verbatim-string\"]{comma}\n", c.id));
    }
    template.push('}');
    let user = format!("# Template:\n{template}\n# Context:\n{scene}");
    let wl: Vec<String> = words
        .iter()
        .map(|w| format!("\"{}\"", prepro_model::escape(&w.replace('"', ""))))
        .collect();
    let mut g = String::from("root ::= \"{\" ws ");
    let keys: Vec<String> = (0..choices.len()).map(|i| format!("k{i}")).collect();
    g.push_str(&keys.join(" \",\" ws "));
    g.push_str(" ws \"}\"\n");
    for (i, c) in choices.iter().enumerate() {
        g.push_str(&format!(
            "k{i} ::= \"\\\"{}\\\"\" ws \":\" ws arr\n",
            prepro_model::escape(&c.id)
        ));
    }
    g.push_str("arr ::= \"[\" ws \"]\" | \"[\" ws q (\",\" ws q){0,5} ws \"]\"\n");
    g.push_str("q ::= \"\\\"\" quote \"\\\"\"\nquote ::= word (\" \" word){0,4}\n");
    g.push_str(&format!(
        "word ::= {}\nws ::= [ \\t\\n]{{0,12}}\n",
        wl.join(" | ")
    ));
    let out = match t.complete(user, &g, 600) {
        Ok(o) => o,
        Err(e) => {
            println!("    native find failed: {e}");
            return Vec::new();
        }
    };
    let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(&out) else {
        println!("    native find gave no JSON: {out:?}");
        return Vec::new();
    };
    let mut found: Vec<(String, String)> = Vec::new();
    for (cat, v) in map {
        for q in v
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|q| q.as_str())
        {
            if !found.iter().any(|(f, _)| f.eq_ignore_ascii_case(q)) {
                found.push((q.to_owned(), cat.clone()));
            }
        }
    }
    found
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (model, set) = (Path::new(&args[1]), Path::new(&args[2]));
    let name = args.get(3).cloned().unwrap_or_else(|| "model".into());
    let native = std::env::var("BAKEOFF_FIND").is_ok_and(|v| v == "native");
    let verbose = std::env::var("BAKEOFF_QUIET").is_err();

    let t0 = Instant::now();
    // "none" scores the word list alone, to check the test set.
    let tagger =
        (model.as_os_str() != "none").then(|| Tagger::load(model).expect("load the model"));
    let load_secs = t0.elapsed().as_secs_f64();
    println!(
        "# {name}: loaded in {load_secs:.1} s (find step: {})",
        if native { "native JSON" } else { "app prompt" }
    );
    if tagger.is_some() {
        eprintln!("Devices: {:?}", prepro_model::devices().unwrap_or_default());
    }

    let mut scripts: Vec<_> = std::fs::read_dir(set)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "fountain"))
        .collect();
    scripts.sort();

    let (mut base_all, mut model_all) = (Score::default(), Score::default());
    let mut per_cat: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let (mut secs_all, mut words_all, mut scenes_all) = (0.0, 0usize, 0usize);
    let mut rows = Vec::new();
    for path in &scripts {
        let stem = path.file_stem().unwrap().to_string_lossy().to_string();
        let gold = read_gold(&path.with_extension("gold"));
        let text = std::fs::read_to_string(path).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "Bake-off").unwrap();
        let id = ws.import_script(&text, &stem).unwrap().document.id;
        ws.suggest_tags(id).unwrap();
        let before = action_tags(&ws, id);

        let work = ws.model_work(id).unwrap();
        let choices: Vec<Choice> = ws
            .model_categories()
            .iter()
            .map(|c| Choice {
                id: c.id.clone(),
                hint: prepro_model::hint_for(&c.id, &c.label),
            })
            .collect();
        let start = Instant::now();
        let mut session = tagger.as_ref().map(|t| t.session().expect("a session"));
        let mut labels: Vec<ModelLabel> = Vec::new();
        for scene in work.iter().filter(|_| tagger.is_some()) {
            let tagger = tagger.as_ref().unwrap();
            let session = session.as_mut().unwrap();
            let s0 = Instant::now();
            let (checks, fresh): (Vec<_>, Vec<_>) =
                scene.phrases.iter().partition(|p| p.current.is_some());
            let checks: Vec<ModelPhrase> = checks.into_iter().take(MAX_PHRASES).cloned().collect();
            let fresh: Vec<ModelPhrase> = fresh.into_iter().take(MAX_PHRASES).cloned().collect();
            let flagged: Vec<(String, String)> = checks
                .iter()
                .map(|p| (p.name.clone(), p.current.clone().unwrap_or_default()))
                .collect();
            let names: Vec<String> = fresh.iter().map(|p| p.name.clone()).collect();
            let mut known = scene.known.clone();
            known.extend(scene.phrases.iter().map(|p| p.name.clone()));
            let checked = session.check(&scene.text, &flagged, &choices).unwrap();
            let picked = session.label(&scene.text, &names, &choices).unwrap();
            let finds = if scene.blocks.is_empty() {
                Vec::new()
            } else if native {
                native_find(tagger, &scene.text, &choices)
            } else {
                session.find(&scene.text, &known, &choices).unwrap()
            };
            let found = ws.locate_finds(id, scene, &finds).unwrap();
            if verbose {
                println!(
                    "  {stem} {}: {:.0} s, checked {}, labelled {}, found {:?}",
                    scene.sid,
                    s0.elapsed().as_secs_f64(),
                    flagged.len(),
                    names.len(),
                    finds
                );
            }
            for (phrase, category) in checks.into_iter().zip(checked) {
                labels.push(ModelLabel { phrase, category });
            }
            for (phrase, pick) in fresh.into_iter().zip(picked) {
                if pick.is_some() {
                    labels.push(ModelLabel {
                        phrase,
                        category: pick,
                    });
                }
            }
            labels.extend(found);
        }
        let secs = start.elapsed().as_secs_f64();
        ws.apply_model_labels(id, &labels).unwrap();
        let after = action_tags(&ws, id);

        let words = text.split_whitespace().count();
        let (mut b, mut m) = (Score::default(), Score::default());
        for g in &gold {
            let pick = |tags: &SceneTags| {
                tags.iter()
                    .find(|(h, _)| h.eq_ignore_ascii_case(&g.heading))
                    .map(|(_, t)| t.clone())
                    .unwrap_or_else(|| panic!("{stem}: no scene {}", g.heading))
            };
            if verbose {
                println!("    {stem} / {}", g.heading);
            }
            b.add(score(g, &pick(&before), false));
            let tags = pick(&after);
            m.add(score(g, &tags, verbose));
            for (n, cats) in g.items.iter().filter(|(_, c)| c[0] != "ok") {
                let e = per_cat.entry(cats[0].clone()).or_default();
                e.0 += 1;
                if tags.iter().any(|(t, c, _)| same(n, t) && cats.contains(c)) {
                    e.1 += 1;
                }
            }
        }
        rows.push(format!(
            "| {stem} | {} | {words} | {:.1} | {:.0}% → {:.0}% | {:.0}% → {:.0}% | {} | {} |",
            work.len(),
            secs / 60.0,
            b.recall() * 100.0,
            m.recall() * 100.0,
            b.precision() * 100.0,
            m.precision() * 100.0,
            m.wrong_cat,
            m.extra
        ));
        base_all.add(b);
        model_all.add(m);
        secs_all += secs;
        words_all += words;
        scenes_all += work.len();
    }

    println!("\n## {name}\n");
    println!(
        "Model load: {load_secs:.1} s. Total tagging time: {:.1} min for {scenes_all} scenes ({words_all} words), {:.0} s per scene, {:.1} min per 1,000 words.\n",
        secs_all / 60.0,
        secs_all / scenes_all.max(1) as f64,
        secs_all / 60.0 / (words_all as f64 / 1000.0)
    );
    println!(
        "| Script | Scenes read | Words | Minutes | Found (word list → with model) | Right when shown (word list → with model) | Wrong category | Not in key |"
    );
    println!("|---|---|---|---|---|---|---|---|");
    for r in &rows {
        println!("{r}");
    }
    println!(
        "| **All** | {scenes_all} | {words_all} | {:.1} | {:.0}% → {:.0}% | {:.0}% → {:.0}% | {} | {} |",
        secs_all / 60.0,
        base_all.recall() * 100.0,
        model_all.recall() * 100.0,
        base_all.precision() * 100.0,
        model_all.precision() * 100.0,
        model_all.wrong_cat,
        model_all.extra
    );
    println!("\nFound per category (with model):");
    for (c, (g, f)) in &per_cat {
        println!("- {c}: {f} of {g}");
    }
    println!(
        "\nRESULT {name} found={} gold={} right={} wrong_cat={} extra={} ignored={} base_found={} base_right={} base_wrong_cat={} base_extra={} minutes={:.2} words={words_all} scenes={scenes_all} load_s={load_secs:.1}",
        model_all.found,
        model_all.gold,
        model_all.right,
        model_all.wrong_cat,
        model_all.extra,
        model_all.ignored,
        base_all.found,
        base_all.right,
        base_all.wrong_cat,
        base_all.extra,
        secs_all / 60.0
    );
}
