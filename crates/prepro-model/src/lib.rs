//! The optional tagging model: a small language model, run on this computer
//! with llama.cpp, that picks a breakdown category for phrases the writer
//! wrote ("the glock" → props, "heavy rain" → special effects), and
//! double-checks the word list's suggestions in their scene ("fire" in
//! "you're fired" is nothing to supply).
//!
//! It never writes text. A grammar limits every answer to one line per
//! phrase of the form `3: props`, where the category must be one of the
//! production's own categories or `none`. The phrases themselves come from
//! the script, so the model can only label what's there, and everything it
//! picks lands as a suggestion a person accepts or rejects.
//!
//! The model file is an optional download (IBM Granite 4.1 3B, Apache 2.0);
//! see [`MODEL`].

use std::num::NonZeroU32;
use std::path::Path;
use std::sync::OnceLock;

use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::{LlamaChatMessage, LlamaModel};
use llama_cpp_2::sampling::LlamaSampler;
use serde::{Deserialize, Serialize};

/// The model people can download, pinned by checksum so a changed or
/// damaged file is never loaded.
pub struct ModelFile {
    pub name: &'static str,
    pub file: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub bytes: u64,
    pub license: &'static str,
}

pub const MODEL: ModelFile = ModelFile {
    name: "IBM Granite 4.1 3B",
    file: "granite-4.1-3b-Q4_K_M.gguf",
    url: "https://huggingface.co/unsloth/granite-4.1-3b-GGUF/resolve/main/granite-4.1-3b-Q4_K_M.gguf",
    sha256: "ac08a622126e1feec0e3ae6b08505c8ecdd90d9d4002f07ac8820fd6169eb979",
    bytes: 2_100_000_000,
    license: "Apache License 2.0",
};

/// Most phrases asked about in one scene; the rest wait for the next run.
pub const MAX_PHRASES: usize = 16;
/// Scene text beyond this many characters is cut, to keep each run quick.
const MAX_SCENE_CHARS: usize = 6000;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the tagging model couldn't be loaded: {0}")]
    Load(String),
    #[error("the tagging model stopped: {0}")]
    Run(String),
}

pub type Result<T> = std::result::Result<T, Error>;

/// A category the model may answer with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    /// The palette id, such as `props`.
    pub id: String,
    /// What belongs in it, in plain words, for the model.
    pub hint: String,
}

/// What each built-in category covers. Custom categories use their label.
pub fn hint_for(id: &str, label: &str) -> String {
    match id {
        "stunts" => "a dangerous action performed by a stunt person (falls, fights, crashes)",
        "extras_silent" => "a non-speaking person with something specific to do",
        "extras_atmosphere" => "background people filling a space (crowds, diners, passers-by)",
        "special_effects" => {
            "a practical effect made on set (rain, smoke, fire, breaking glass, blood squibs)"
        }
        "visual_effects" => {
            "an effect added after the shoot on a computer (CG creatures, screen replacements, sky changes)"
        }
        "props" => "an object an actor handles or uses",
        "vehicles_animals" => "a vehicle or an animal that appears",
        "sound_music" => "a sound or music that must be recorded or played on set",
        "wardrobe" => "clothing, shoes or accessories someone wears",
        "makeup_hair" => "makeup, hair, wounds, scars, tattoos or aging on a person",
        "special_equipment" => {
            "camera or rigging gear the shot needs (crane, drone, underwater housing)"
        }
        _ => label,
    }
    .to_owned()
}

fn backend() -> Result<&'static LlamaBackend> {
    static BACKEND: OnceLock<std::result::Result<LlamaBackend, String>> = OnceLock::new();
    BACKEND
        .get_or_init(|| {
            let mut b = LlamaBackend::init().map_err(|e| e.to_string())?;
            b.void_logs();
            Ok(b)
        })
        .as_ref()
        .map_err(|e| Error::Load(e.clone()))
}

/// A loaded model, kept for the whole app run.
pub struct Tagger {
    model: LlamaModel,
}

impl Tagger {
    pub fn load(path: &Path) -> Result<Self> {
        let model = LlamaModel::load_from_file(backend()?, path, &LlamaModelParams::default())
            .map_err(|e| Error::Load(e.to_string()))?;
        Ok(Self { model })
    }

    /// Picks a category (or none) for each phrase, in order.
    pub fn label(
        &self,
        scene: &str,
        phrases: &[String],
        choices: &[Choice],
    ) -> Result<Vec<Option<String>>> {
        if phrases.is_empty() || choices.is_empty() {
            return Ok(vec![None; phrases.len()]);
        }
        let phrases = &phrases[..phrases.len().min(MAX_PHRASES)];
        let (system, user) = prompt(scene, phrases, choices);
        self.ask(system, user, phrases.len(), choices)
    }

    /// Double-checks word-list suggestions, given as (phrase, suggested
    /// category): for each, the category it belongs in here, or none.
    pub fn check(
        &self,
        scene: &str,
        flagged: &[(String, String)],
        choices: &[Choice],
    ) -> Result<Vec<Option<String>>> {
        if flagged.is_empty() || choices.is_empty() {
            return Ok(vec![None; flagged.len()]);
        }
        let flagged = &flagged[..flagged.len().min(MAX_PHRASES)];
        let (system, user) = check_prompt(scene, flagged, choices);
        self.ask(system, user, flagged.len(), choices)
    }

    /// Reads the whole scene and quotes what departments must supply that
    /// the other passes missed, as (quote, category). Quotes are 1 to 5 of
    /// the scene's own words (the grammar allows nothing else); the caller
    /// keeps only those that appear word for word. `known` lists phrases
    /// already tagged or asked about, so the model skips them.
    pub fn find(
        &self,
        scene: &str,
        known: &[String],
        choices: &[Choice],
    ) -> Result<Vec<(String, String)>> {
        let words = scene_words(scene);
        if words.is_empty() || choices.is_empty() {
            return Ok(Vec::new());
        }
        let (system, user) = find_prompt(scene, known, choices);
        let out = self.chat(
            system,
            user,
            &find_grammar(&words, choices),
            18 * MAX_FINDS + 8,
        )?;
        Ok(parse_finds(&out, choices))
    }

    fn chat(
        &self,
        system: String,
        user: String,
        grammar: &str,
        max_tokens: usize,
    ) -> Result<String> {
        let template = self
            .model
            .chat_template(None)
            .map_err(|e| Error::Load(e.to_string()))?;
        let chat = [
            LlamaChatMessage::new("system".into(), system)
                .map_err(|e| Error::Run(e.to_string()))?,
            LlamaChatMessage::new("user".into(), user).map_err(|e| Error::Run(e.to_string()))?,
        ];
        let text = self
            .model
            .apply_chat_template(&template, &chat, true)
            .map_err(|e| Error::Run(e.to_string()))?;
        self.generate(&text, grammar, max_tokens)
    }

    /// Runs one user message through the model's chat template with a
    /// grammar, for experiments such as the model bake-off.
    pub fn complete(&self, user: String, grammar: &str, max_tokens: usize) -> Result<String> {
        let template = self
            .model
            .chat_template(None)
            .map_err(|e| Error::Load(e.to_string()))?;
        let chat = [
            LlamaChatMessage::new("user".into(), user).map_err(|e| Error::Run(e.to_string()))?
        ];
        let text = self
            .model
            .apply_chat_template(&template, &chat, true)
            .map_err(|e| Error::Run(e.to_string()))?;
        self.generate(&text, grammar, max_tokens)
    }

    fn ask(
        &self,
        system: String,
        user: String,
        n: usize,
        choices: &[Choice],
    ) -> Result<Vec<Option<String>>> {
        let out = self.chat(system, user, &grammar(n, choices), 12 * n + 16)?;
        Ok(parse(&out, n, choices))
    }

    fn generate(&self, prompt: &str, grammar: &str, max_tokens: usize) -> Result<String> {
        let run = |e: &dyn std::fmt::Display| Error::Run(e.to_string());
        let vocab = self.model.vocab();
        let tokens = vocab.tokenize(prompt.as_bytes(), false, true);
        let n_ctx = (tokens.len() + max_tokens + 64)
            .next_power_of_two()
            .max(512) as u32;
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8)) as i32;
        let params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(n_ctx))
            .with_n_batch(512)
            .with_n_threads(threads)
            .with_n_threads_batch(threads);
        let mut ctx = self
            .model
            .new_context(backend()?, params)
            .map_err(|e| run(&e))?;

        // Read the prompt in chunks, asking for output only after the last token.
        let mut batch = LlamaBatch::new(512, 1);
        let last = tokens.len() as i32 - 1;
        for (chunk_start, chunk) in tokens.chunks(512).enumerate() {
            batch.clear();
            for (i, t) in chunk.iter().enumerate() {
                let pos = (chunk_start * 512 + i) as i32;
                batch.add(*t, pos, &[0], pos == last).map_err(|e| run(&e))?;
            }
            ctx.decode(&mut batch).map_err(|e| run(&e))?;
        }

        let grammar = LlamaSampler::grammar(&self.model, grammar, "root").map_err(|e| run(&e))?;
        let mut sampler = LlamaSampler::chain_simple([grammar, LlamaSampler::greedy()]);
        let mut out = Vec::new();
        for pos in (tokens.len() as i32..).take(max_tokens) {
            let token = sampler.sample(&ctx, batch.n_tokens() - 1);
            if vocab.is_eog(token) {
                break;
            }
            out.extend(vocab.token_to_piece(token, false, None));
            batch.clear();
            batch.add(token, pos, &[0], true).map_err(|e| run(&e))?;
            ctx.decode(&mut batch).map_err(|e| run(&e))?;
        }
        Ok(String::from_utf8_lossy(&out).into_owned())
    }
}

/// The instructions and the question for one scene.
pub fn prompt(scene: &str, phrases: &[String], choices: &[Choice]) -> (String, String) {
    let mut system = String::from(
        "You help a film crew break down a script. For each numbered phrase from the scene, \
         answer with the one department that must supply or arrange it, or none if it is \
         not something to supply (a body part, a feeling, a place, a time, an idea, or \
         something already covered by the set). Most phrases are none: descriptive writing \
         about how things move, look, or are arranged is none, and so is scenery that is \
         only described. Pick a department only when someone on the crew would have to \
         bring, build, rent, cast, or perform it on the day. When unsure, answer none.\nDepartments:\n",
    );
    for c in choices {
        system.push_str(&format!("- {}: {}\n", c.id, c.hint));
    }
    system.push_str("- none: nothing to supply\nAnswer one line per phrase, like `1: props`.");
    let scene: String = scene.chars().take(MAX_SCENE_CHARS).collect();
    let mut user = format!("Scene:\n{scene}\n\nPhrases:\n");
    for (i, p) in phrases.iter().enumerate() {
        user.push_str(&format!("{}. {p}\n", i + 1));
    }
    (system, user)
}

/// The sentence of `scene` that holds `phrase` (the first one, matching
/// case), so the model judges the words where they're used.
pub fn sentence_with(scene: &str, phrase: &str) -> String {
    let lower = scene.to_lowercase();
    let Some(at) = lower.find(&phrase.to_lowercase()) else {
        return String::new();
    };
    // Lowercasing can change byte lengths; fall back to the whole line then.
    if lower.len() != scene.len() {
        return scene
            .lines()
            .find(|l| l.to_lowercase().contains(&phrase.to_lowercase()))
            .unwrap_or("")
            .trim()
            .to_owned();
    }
    let ends = |c: char| matches!(c, '.' | '!' | '?' | '\n');
    let start = scene[..at].rfind(ends).map_or(0, |i| i + 1);
    let end = scene[at..].find(ends).map_or(scene.len(), |i| at + i + 1);
    scene[start..end].trim().to_owned()
}

/// The instructions and the question for double-checking the word list's
/// suggestions in one scene. Each phrase comes with the sentence it's in,
/// since that's where a word list goes wrong.
pub fn check_prompt(
    scene: &str,
    flagged: &[(String, String)],
    choices: &[Choice],
) -> (String, String) {
    let mut system = String::from(
        "You check a film crew's script breakdown. A word list flagged each numbered phrase \
         as something a department must supply. A word list can't read, so it is often \
         wrong. Read the sentence each phrase is in and ask: does the scene really show \
         this thing (an object, a costume, an effect, an animal, a vehicle, a sound) so \
         that someone on the crew has to bring, build, rent, or perform it on the day? \
         If yes, answer the department that supplies it (the flagged one, or a better one). \
         If the words are a figure of speech, part of a name, an action or verb, a feeling, \
         a description of how something looks or moves, a body part, a place, or a time, \
         answer none.\n\
         Examples: \"fire\" in \"rage burns like fire in his eyes\" is none. \"coat\" in \
         \"a fresh coat of paint\" is none. \"glass\" in \"she drinks a glass of wine\" is \
         an object she handles. \"dog\" in \"a dog barks outside\" is an animal that appears.\n\
         Departments:\n",
    );
    for c in choices {
        system.push_str(&format!("- {}: {}\n", c.id, c.hint));
    }
    system.push_str(
        "- none: not something to supply here\nAnswer one line per phrase, like `1: props`.",
    );
    let scene: String = scene.chars().take(MAX_SCENE_CHARS).collect();
    let mut user = format!("Scene:\n{scene}\n\nFlagged phrases:\n");
    for (i, (p, cat)) in flagged.iter().enumerate() {
        let sentence = sentence_with(&scene, p);
        if sentence.is_empty() {
            user.push_str(&format!("{}. \"{p}\" (flagged as {cat})\n", i + 1));
        } else {
            user.push_str(&format!(
                "{}. \"{p}\" in \"{sentence}\" (flagged as {cat})\n",
                i + 1
            ));
        }
    }
    (system, user)
}

/// The most quotes one scene's read can add.
pub const MAX_FINDS: usize = 12;
/// The most distinct words a scene's grammar offers (long scenes are cut).
const MAX_WORDS: usize = 1500;

/// The distinct words of a scene, as written, for the find grammar.
pub fn scene_words(scene: &str) -> Vec<String> {
    let scene: String = scene.chars().take(MAX_SCENE_CHARS).collect();
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for w in scene.split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '’' || c == '-')) {
        let w = w.trim_matches(|c: char| c == '\'' || c == '’' || c == '-');
        if w.is_empty() || !seen.insert(w.to_owned()) {
            continue;
        }
        out.push(w.to_owned());
        if out.len() == MAX_WORDS {
            break;
        }
    }
    out
}

/// The instructions and the question for reading a whole scene.
pub fn find_prompt(scene: &str, known: &[String], choices: &[Choice]) -> (String, String) {
    let mut system = String::from(
        "You help a film crew break down a script. Read the scene and list the things a \
         department must supply, build, rent, or perform on the day: objects actors handle, \
         costumes, effects, animals and vehicles, makeup, sounds, set dressing, and so on. \
         Quote the exact words from the scene, 1 to 5 words, like `- trench coat => wardrobe`. \
         Only list things the scene really shows. Skip figures of speech, feelings, body parts, \
         places, times, and descriptions of how things look or move. Skip anything in the \
         already-listed phrases. List nothing if nothing is missing. End with `end`.\nDepartments:\n",
    );
    for c in choices {
        system.push_str(&format!("- {}: {}\n", c.id, c.hint));
    }
    let scene: String = scene.chars().take(MAX_SCENE_CHARS).collect();
    let mut user = format!("Scene:\n{scene}\n\nAlready listed:\n");
    if known.is_empty() {
        user.push_str("(nothing yet)\n");
    }
    for k in known.iter().take(60) {
        user.push_str(&format!("- {k}\n"));
    }
    (system, user)
}

/// A GBNF grammar for a scene's finds: up to `MAX_FINDS` lines of
/// `- <quote> => <category>`, then `end`. Quotes can only use the scene's words.
pub fn find_grammar(words: &[String], choices: &[Choice]) -> String {
    let cats: Vec<String> = choices
        .iter()
        .map(|c| format!("\"{}\"", escape(&c.id)))
        .collect();
    let ws: Vec<String> = words.iter().map(|w| format!("\"{}\"", escape(w))).collect();
    format!(
        "root ::= item{{0,{MAX_FINDS}}} \"end\"\nitem ::= \"- \" quote \" => \" cat \"\\n\"\nquote ::= word (\" \" word){{0,4}}\nword ::= {}\ncat ::= {}\n",
        ws.join(" | "),
        cats.join(" | ")
    )
}

/// Reads the find lines back, keeping known categories, each quote once.
pub fn parse_finds(out: &str, choices: &[Choice]) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    for line in out.lines() {
        let Some(rest) = line.trim().strip_prefix("- ") else {
            continue;
        };
        let Some((quote, cat)) = rest.rsplit_once(" => ") else {
            continue;
        };
        let (quote, cat) = (quote.trim(), cat.trim());
        if quote.is_empty() || !choices.iter().any(|c| c.id == cat) {
            continue;
        }
        if found.iter().any(|(q, _)| q.eq_ignore_ascii_case(quote)) {
            continue;
        }
        found.push((quote.to_owned(), cat.to_owned()));
    }
    found
}

/// A GBNF grammar allowing exactly `n` lines, `1: <category>` and so on.
pub fn grammar(n: usize, choices: &[Choice]) -> String {
    let lines: Vec<String> = (1..=n).map(|i| format!("\"{i}: \" cat \"\\n\"")).collect();
    let cats: Vec<String> = choices
        .iter()
        .map(|c| format!("\"{}\"", escape(&c.id)))
        .chain(std::iter::once("\"none\"".to_owned()))
        .collect();
    format!(
        "root ::= {}\ncat ::= {}\n",
        lines.join(" "),
        cats.join(" | ")
    )
}

pub fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Reads the model's lines back; anything unexpected counts as none.
pub fn parse(out: &str, n: usize, choices: &[Choice]) -> Vec<Option<String>> {
    let mut labels = vec![None; n];
    for line in out.lines() {
        let Some((num, cat)) = line.split_once(':') else {
            continue;
        };
        let (Ok(i), cat) = (num.trim().parse::<usize>(), cat.trim()) else {
            continue;
        };
        if (1..=n).contains(&i) && choices.iter().any(|c| c.id == cat) {
            labels[i - 1] = Some(cat.to_owned());
        }
    }
    labels
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choices() -> Vec<Choice> {
        ["props", "wardrobe"]
            .iter()
            .map(|id| Choice {
                id: (*id).into(),
                hint: hint_for(id, id),
            })
            .collect()
    }

    #[test]
    fn grammar_allows_only_numbered_category_lines() {
        let g = grammar(2, &choices());
        assert_eq!(
            g,
            "root ::= \"1: \" cat \"\\n\" \"2: \" cat \"\\n\"\ncat ::= \"props\" | \"wardrobe\" | \"none\"\n"
        );
    }

    #[test]
    fn answers_are_read_back_strictly() {
        let got = parse("1: props\n2: none\n3: wardrobe\nx: props\n", 3, &choices());
        assert_eq!(got, [Some("props".into()), None, Some("wardrobe".into())]);
        assert_eq!(
            parse("1: dialogue", 1, &choices()),
            [None],
            "unknown categories are dropped"
        );
    }

    #[test]
    fn prompt_lists_departments_and_phrases() {
        let (system, user) = prompt(
            "INT. BAR - NIGHT\nShe sets down the glock.",
            &["glock".into()],
            &choices(),
        );
        assert!(system.contains("- props: an object an actor handles"));
        assert!(user.ends_with("Phrases:\n1. glock\n"));
    }

    #[test]
    fn check_prompt_shows_the_flag() {
        let (system, user) = check_prompt(
            "INT. OFFICE - DAY\nYou're fired, says Hale.",
            &[("fired".into(), "special_effects".into())],
            &choices(),
        );
        assert!(system.contains("A word list can't read"));
        assert!(user.ends_with(
            "1. \"fired\" in \"You're fired, says Hale.\" (flagged as special_effects)\n"
        ));
        assert_eq!(
            sentence_with(
                "Mara sits. Hale looks at her with fire in his eyes. Rain.",
                "fire"
            ),
            "Hale looks at her with fire in his eyes."
        );
        assert_eq!(sentence_with("A dog barks", "dog"), "A dog barks");
    }

    #[test]
    fn find_grammar_offers_only_the_scene_words() {
        let words = scene_words("INT. BAR - NIGHT\nShe sets down the \"glock\". She's gone.");
        assert_eq!(
            words,
            [
                "INT", "BAR", "NIGHT", "She", "sets", "down", "the", "glock", "She's", "gone"
            ]
        );
        let g = find_grammar(&words, &choices());
        assert!(g.starts_with("root ::= item{0,12} \"end\"\n"));
        assert!(g.contains("word ::= \"INT\" | \"BAR\""));
        assert!(g.ends_with("cat ::= \"props\" | \"wardrobe\"\n"));
    }

    #[test]
    fn finds_are_read_back_strictly() {
        let got = parse_finds(
            "- trench coat => wardrobe\n- glock => props\n- Glock => props\n- rain => weather\nend",
            &choices(),
        );
        assert_eq!(
            got,
            [
                ("trench coat".into(), "wardrobe".into()),
                ("glock".into(), "props".into())
            ]
        );
    }

    /// Runs the real model when PREPRO_MODEL points at the file.
    #[test]
    fn labels_with_the_real_model() {
        let Ok(path) = std::env::var("PREPRO_MODEL") else {
            return;
        };
        let t = Tagger::load(Path::new(&path)).unwrap();
        let mut all: Vec<Choice> = [
            "props",
            "wardrobe",
            "special_effects",
            "vehicles_animals",
            "makeup_hair",
        ]
        .iter()
        .map(|id| Choice {
            id: (*id).into(),
            hint: hint_for(id, id),
        })
        .collect();
        all.sort_by(|a, b| a.id.cmp(&b.id));
        let scene = "EXT. ALLEY - NIGHT\nHeavy rain. Mara pulls her trench coat tight and checks the glock. A stray dog barks. Blood trickles from her lip.";
        let phrases: Vec<String> = ["trench coat", "glock", "stray dog", "lip", "heavy rain"]
            .iter()
            .map(|s| (*s).into())
            .collect();
        let got = t.label(scene, &phrases, &all).unwrap();
        eprintln!("{got:?}");
        assert_eq!(got[0].as_deref(), Some("wardrobe"));
        assert_eq!(got[1].as_deref(), Some("props"));
        assert_eq!(got[2].as_deref(), Some("vehicles_animals"));

        // Descriptive writing stays untagged. ("flight maneuvers" never gets
        // here: the word filter drops phrases with abstract heads first.)
        let scene = "EXT. PLANET - HIGH ATMOSPHERE - DAY\nThe gunships carve through the air in a nosedive. The ships' flight maneuvers appear to relax and regain composure. The sky is a bright, endless blue.";
        let phrases: Vec<String> = ["air", "endless blue"]
            .iter()
            .map(|s| (*s).into())
            .collect();
        let got = t.label(scene, &phrases, &all).unwrap();
        eprintln!("{got:?}");
        assert!(got.iter().all(Option::is_none), "{got:?}");

        // Double-checking the word list: real things stay, figures of speech go.
        let scene = "INT. BAR - NIGHT\nMara sets her revolver on the counter. Her dog sleeps by the door. She is on fire tonight, winning every game of pool.";
        let flagged: Vec<(String, String)> = [
            ("revolver", "props"),
            ("dog", "vehicles_animals"),
            ("fire", "special_effects"),
        ]
        .iter()
        .map(|(p, c)| ((*p).into(), (*c).into()))
        .collect();
        let got = t.check(scene, &flagged, &all).unwrap();
        eprintln!("{got:?}");
        assert_eq!(got[0].as_deref(), Some("props"));
        assert_eq!(got[1].as_deref(), Some("vehicles_animals"));
        assert_eq!(got[2], None, "on fire is a figure of speech");

        // Reading a whole scene finds what the other passes didn't ask about,
        // quoting the scene's own words.
        let scene = "INT. GARAGE - NIGHT\nMara wipes grease off a wrench and lights a road flare. Her leather jacket hangs on a hook.";
        let got = t.find(scene, &["Mara".into()], &all).unwrap();
        eprintln!("{got:?}");
        assert!(!got.is_empty(), "finds something");
        for (q, _) in &got {
            assert!(
                scene.contains(q.as_str()) || q.split(' ').all(|w| scene.contains(w)),
                "{q} uses the scene's words"
            );
        }
    }
}
