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
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use llama_cpp_2::context::LlamaContext;
use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::{LlamaChatMessage, LlamaModel};
use llama_cpp_2::sampling::LlamaSampler;
use llama_cpp_2::token::LlamaToken;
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
        "stunts" => "a dangerous action done by a stunt person (falls, fights, crashes, an axe swung at someone)",
        "extras_silent" => "a non-speaking person with something specific to do (a footman, a porter)",
        "extras_atmosphere" => "background people filling a space (crowds, diners, pilgrims, passers-by)",
        "special_effects" => {
            "a practical effect made on set (rain, wind, thunder and lightning, smoke, real flames, gunshots, breaking glass, blood squibs)"
        }
        "visual_effects" => {
            "an effect the script says is added later on a computer (CG creatures, screen inserts, sky replacement)"
        }
        "props" => "an object an actor handles or uses, including food, drink, letters, and weapons",
        "vehicles_animals" => "a vehicle or an animal that appears",
        "sound_music" => "a sound or music heard in the scene that must be played or recorded (a bell, a song, a fire alarm)",
        "wardrobe" => "clothing, hats, shoes, or accessories someone wears",
        "makeup_hair" => "makeup, hair, wounds, scars, tattoos, or aging on a person",
        "special_equipment" => {
            "camera or rigging gear the script asks for by name (crane, drone, Steadicam, underwater housing)"
        }
        _ => label,
    }
    .to_owned()
}

/// Categories the whole-scene read never offers: they need the writer to
/// say so outright, and a small model reading for them mostly mistakes
/// rooms and doors for effects or gear. The other passes still use them.
pub const NOT_FOUND_BY_READING: [&str; 2] = ["visual_effects", "special_equipment"];

/// Where the installed app keeps llama.cpp's libraries, if not in a
/// standard place next to the program (see [`library_dirs`]).
static LIBRARY_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Tells the model where the app's installer put llama.cpp's compute
/// modules. Call before loading a model.
pub fn set_library_dir(dir: PathBuf) {
    let _ = LIBRARY_DIR.set(dir);
}

/// Folders that may hold llama.cpp's compute modules, best first.
#[cfg(all(not(target_os = "macos"), target_arch = "x86_64"))]
fn library_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = LIBRARY_DIR.get().cloned().into_iter().collect();
    if let Some(exe) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(Path::to_path_buf))
    {
        dirs.push(exe.join("llama-libs"));
        dirs.push(exe.join("../lib/Pre-Pro Suite/llama-libs"));
        dirs.push(exe.join("../llama-libs"));
        dirs.push(exe);
    }
    if let Some(built) = option_env!("PREPRO_LLAMA_LIBS") {
        dirs.push(PathBuf::from(built));
    }
    dirs
}

/// Loads the best CPU module for this computer, and the graphics module
/// when the computer can run it.
#[cfg(all(not(target_os = "macos"), target_arch = "x86_64"))]
fn load_modules() -> std::result::Result<(), String> {
    let has_cpu = |d: &Path| {
        std::fs::read_dir(d).is_ok_and(|mut r| {
            r.any(|e| e.is_ok_and(|e| e.file_name().to_string_lossy().contains("ggml-cpu")))
        })
    };
    let dir = library_dirs()
        .into_iter()
        .find(|d| has_cpu(d))
        .ok_or("its compute libraries are missing; reinstall the app")?;
    llama_cpp_2::llama_backend::load_backends_from_path(&dir);
    Ok(())
}

#[cfg(not(all(not(target_os = "macos"), target_arch = "x86_64")))]
fn load_modules() -> std::result::Result<(), String> {
    Ok(())
}

fn backend() -> Result<&'static LlamaBackend> {
    static BACKEND: OnceLock<std::result::Result<LlamaBackend, String>> = OnceLock::new();
    BACKEND
        .get_or_init(|| {
            load_modules()?;
            let mut b = LlamaBackend::init().map_err(|e| e.to_string())?;
            b.void_logs();
            Ok(b)
        })
        .as_ref()
        .map_err(|e| Error::Load(e.clone()))
}

/// The devices the model can run on, such as "CPU" or a graphics card's
/// name, for showing people what will do the work.
pub fn devices() -> Result<Vec<String>> {
    backend()?;
    Ok(llama_cpp_2::list_llama_ggml_backend_devices()
        .into_iter()
        .map(|d| {
            if d.description.is_empty() {
                d.name
            } else {
                format!("{} ({})", d.description, d.backend)
            }
        })
        .collect())
}

/// Tokens a session's context starts with; it grows when a prompt needs more.
const SESSION_TOKENS: usize = 4096;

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

    /// A working session. Use one for a whole run: the shared start of each
    /// prompt (the instructions, then the scene) is read once and reused by
    /// the next question about the same scene.
    pub fn session(&self) -> Result<Session<'_>> {
        Ok(Session {
            model: &self.model,
            ctx: new_context(&self.model, SESSION_TOKENS)?,
            size: SESSION_TOKENS,
            cached: Vec::new(),
        })
    }

    /// Picks a category (or none) for each phrase, in order.
    pub fn label(
        &self,
        scene: &str,
        phrases: &[String],
        choices: &[Choice],
    ) -> Result<Vec<Option<String>>> {
        self.session()?.label(scene, phrases, choices)
    }

    /// Double-checks word-list suggestions; see [`Session::check`].
    pub fn check(
        &self,
        scene: &str,
        flagged: &[(String, String)],
        choices: &[Choice],
    ) -> Result<Vec<Option<String>>> {
        self.session()?.check(scene, flagged, choices)
    }

    /// Reads the whole scene; see [`Session::find`].
    pub fn find(
        &self,
        scene: &str,
        known: &[String],
        choices: &[Choice],
    ) -> Result<Vec<(String, String)>> {
        self.session()?.find(scene, known, choices)
    }

    /// Runs one user message through the model's chat template with a
    /// grammar, for experiments such as the model bake-off.
    pub fn complete(&self, user: String, grammar: &str, max_tokens: usize) -> Result<String> {
        let mut s = self.session()?;
        let text = s.template(None, user)?;
        s.generate(&text, grammar, max_tokens)
    }
}

fn new_context(model: &LlamaModel, tokens: usize) -> Result<LlamaContext<'_>> {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8)) as i32;
    let params = LlamaContextParams::default()
        .with_n_ctx(NonZeroU32::new(tokens as u32))
        .with_n_batch(512)
        .with_n_threads(threads)
        .with_n_threads_batch(threads);
    model
        .new_context(backend()?, params)
        .map_err(|e| Error::Run(e.to_string()))
}

/// A model context kept between questions, remembering what it has read.
pub struct Session<'m> {
    model: &'m LlamaModel,
    ctx: LlamaContext<'m>,
    size: usize,
    /// Tokens in the context now, in order from position 0.
    cached: Vec<LlamaToken>,
}

impl Session<'_> {
    /// Picks a category (or none) for each phrase, in order.
    pub fn label(
        &mut self,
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
        &mut self,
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
        &mut self,
        scene: &str,
        known: &[String],
        choices: &[Choice],
    ) -> Result<Vec<(String, String)>> {
        let words = scene_words(scene);
        let read: Vec<Choice> = choices
            .iter()
            .filter(|c| !NOT_FOUND_BY_READING.contains(&c.id.as_str()))
            .cloned()
            .collect();
        if words.is_empty() || read.is_empty() {
            return Ok(Vec::new());
        }
        // The instructions list every department, so the start of the
        // prompt matches the other questions and is read only once.
        let (system, user) = find_prompt(scene, known, choices);
        let out = self.chat(
            system,
            user,
            &find_grammar(&words, &read),
            18 * MAX_FINDS + 8,
        )?;
        Ok(parse_finds(&out, &read))
    }

    fn ask(
        &mut self,
        system: String,
        user: String,
        n: usize,
        choices: &[Choice],
    ) -> Result<Vec<Option<String>>> {
        let out = self.chat(system, user, &grammar(n, choices), 12 * n + 16)?;
        Ok(parse(&out, n, choices))
    }

    fn template(&self, system: Option<String>, user: String) -> Result<String> {
        let err = |e: &dyn std::fmt::Display| Error::Run(e.to_string());
        let template = self
            .model
            .chat_template(None)
            .map_err(|e| Error::Load(e.to_string()))?;
        let mut chat = Vec::new();
        if let Some(system) = system {
            chat.push(LlamaChatMessage::new("system".into(), system).map_err(|e| err(&e))?);
        }
        chat.push(LlamaChatMessage::new("user".into(), user).map_err(|e| err(&e))?);
        self.model
            .apply_chat_template(&template, &chat, true)
            .map_err(|e| err(&e))
    }

    fn chat(
        &mut self,
        system: String,
        user: String,
        grammar: &str,
        max_tokens: usize,
    ) -> Result<String> {
        let text = self.template(Some(system), user)?;
        self.generate(&text, grammar, max_tokens)
    }

    fn generate(&mut self, prompt: &str, grammar: &str, max_tokens: usize) -> Result<String> {
        let run = |e: &dyn std::fmt::Display| Error::Run(e.to_string());
        let vocab = self.model.vocab();
        let tokens = vocab.tokenize(prompt.as_bytes(), false, true);
        if tokens.is_empty() {
            return Ok(String::new());
        }
        let need = tokens.len() + max_tokens + 64;
        if need > self.size {
            self.size = need.next_power_of_two();
            self.ctx = new_context(self.model, self.size)?;
            self.cached.clear();
        }

        // Keep what the context already read of this prompt (the same
        // instructions and scene as the last question); read the rest.
        let mut keep = self
            .cached
            .iter()
            .zip(&tokens)
            .take_while(|(a, b)| a == b)
            .count()
            .min(tokens.len() - 1);
        if keep < self.cached.len()
            && !matches!(
                self.ctx
                    .clear_kv_cache_seq(Some(0), Some(keep as u32), None),
                Ok(true)
            )
        {
            // Some models (with recurrent layers) can't forget part of what
            // they read: start over.
            self.ctx.clear_kv_cache();
            keep = 0;
        }
        self.cached.truncate(keep);

        let mut batch = LlamaBatch::new(512, 1);
        let last = tokens.len() - 1;
        for chunk_start in (keep..tokens.len()).step_by(512) {
            batch.clear();
            for (pos, t) in tokens
                .iter()
                .enumerate()
                .skip(chunk_start)
                .take(512.min(tokens.len() - chunk_start))
            {
                batch
                    .add(*t, pos as i32, &[0], pos == last)
                    .map_err(|e| run(&e))?;
            }
            self.ctx.decode(&mut batch).map_err(|e| run(&e))?;
        }
        self.cached = tokens.clone();

        let grammar = LlamaSampler::grammar(self.model, grammar, "root").map_err(|e| run(&e))?;
        let mut sampler = LlamaSampler::chain_simple([grammar, LlamaSampler::greedy()]);
        let mut out = Vec::new();
        for pos in (tokens.len() as i32..).take(max_tokens) {
            let token = sampler.sample(&self.ctx, batch.n_tokens() - 1);
            if vocab.is_eog(token) {
                break;
            }
            out.extend(vocab.token_to_piece(token, false, None));
            batch.clear();
            batch.add(token, pos, &[0], true).map_err(|e| run(&e))?;
            self.ctx.decode(&mut batch).map_err(|e| run(&e))?;
            self.cached.push(token);
        }
        Ok(String::from_utf8_lossy(&out).into_owned())
    }
}

/// The instructions every question shares: the job, the departments, and
/// what never counts. Identical for every scene, so it's read once a run.
pub fn system_prompt(choices: &[Choice]) -> String {
    let mut system = String::from(
        "You help a film crew break down a script: find what each department must bring, \
         build, rent, cast, or perform on the day of the shoot. Departments:\n",
    );
    for c in choices {
        system.push_str(&format!("- {}: {}\n", c.id, c.hint));
    }
    system.push_str(
        "- none: nothing to supply (the answer for most words)\n\
         Never count body parts, feelings, ideas, places, rooms, doors, windows, walls, \
         floors, buildings, gardens, times of day, people's names, figures of speech, or \
         words about how something looks, sounds, or moves. Count a thing only when the \
         scene really shows it. When unsure, leave it out.",
    );
    system
}

fn scene_block(scene: &str) -> String {
    let scene: String = scene.chars().take(MAX_SCENE_CHARS).collect();
    format!("Scene:\n{scene}\n\n")
}

/// The question for labeling phrases nothing tagged yet.
pub fn prompt(scene: &str, phrases: &[String], choices: &[Choice]) -> (String, String) {
    let mut user = scene_block(scene);
    user.push_str(
        "Task: for each numbered phrase from the scene, answer the one department that \
         must supply it, or none. Most phrases are none: descriptive writing and scenery \
         that is only described are none. Answer one line per phrase, like `1: props`.\n\
         Phrases:\n",
    );
    for (i, p) in phrases.iter().enumerate() {
        user.push_str(&format!("{}. {p}\n", i + 1));
    }
    (system_prompt(choices), user)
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

/// The question for double-checking the word list's suggestions in one
/// scene. Each phrase comes with the sentence it's in, since that's where a
/// word list goes wrong.
pub fn check_prompt(
    scene: &str,
    flagged: &[(String, String)],
    choices: &[Choice],
) -> (String, String) {
    // Its own instructions, not the shared ones: with the shared prompt the
    // model kept figures of speech ("on fire tonight") as effects.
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
    let mut user = scene_block(scene);
    user.push_str("Flagged phrases:\n");
    let scene: String = scene.chars().take(MAX_SCENE_CHARS).collect();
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

/// The question for reading a whole scene.
pub fn find_prompt(scene: &str, known: &[String], choices: &[Choice]) -> (String, String) {
    let read: Vec<&str> = choices
        .iter()
        .map(|c| c.id.as_str())
        .filter(|id| !NOT_FOUND_BY_READING.contains(id))
        .collect();
    let mut user = scene_block(scene);
    user.push_str(&format!(
        "Task: list the things in this scene that a department must supply and that are \
         not already listed below: objects someone handles, clothes, effects, sounds, \
         animals, vehicles, makeup, and extras. Quote the scene's exact words for the \
         thing itself, 1 to 5 words (\"trench coat\", not \"puts on her coat\"), one per \
         line, like `- trench coat => wardrobe`. Use only these departments: {}. Most \
         important first. List nothing if nothing is missing. End with `end`.\nAlready listed:\n",
        read.join(", ")
    ));
    if known.is_empty() {
        user.push_str("(nothing yet)\n");
    }
    for k in known.iter().take(60) {
        user.push_str(&format!("- {k}\n"));
    }
    (system_prompt(choices), user)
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

    #[test]
    fn compute_modules_load() {
        let devices = devices().unwrap();
        eprintln!("{devices:?}");
        assert!(devices.iter().any(|d| d.contains("CPU")), "{devices:?}");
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
