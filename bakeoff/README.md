# Tagging model bake-off

Compares candidate tagging models on the same job the app gives them:
the word list suggests tags, then the model double-checks those, labels
untagged phrases, and reads each scene for anything missed. The runner
(`crates/prepro-model/examples/bakeoff.rs`) does exactly the app's steps
and scores the result against hand-checked answer keys.

```
cargo run --release -p prepro-model --example bakeoff -- <model.gguf> bakeoff/testset <name>
cargo run --release -p prepro-model --example bakeoff -- none bakeoff/testset word-list
```

The GitHub workflow "Bake-off" runs every candidate on GitHub's machines
(4 CPU cores, no GPU, like a modest laptop).

## Test set

`testset/` holds six short scripts, 25 scenes and about 8,100 words:

- `sample.fountain`: the app's own sample production.
- Scenes cut from public-domain plays, with stage directions turned into
  action lines and speeches into dialogue: Riders to the Sea (Synge),
  Hedda Gabler (Ibsen, tr. William Archer), A Doll's House (Ibsen, tr.
  R. Farquharson Sharp), The Importance of Being Earnest (Wilde), and
  three Chekhov plays (tr. Julius West). Source texts came from public-
  domain editions via Project Gutenberg; set descriptions were shortened
  in places and stage words ("front of the stage") made into screen words.

## Answer keys

Each `.gold` file lists, per scene, what a breakdown would tag in the
action lines. `phrase: category` is an item to find; `a/b` means either
category is right; `ok` marks set dressing and unclear cases, which are
not scored either way. Only action lines are scored, because the model
only reads those for new finds. Cast is left out (the app takes cast from
character cues).

Scores:

- Found: answer-key items tagged with a right category.
- Right when shown: of the scored tags a person would see, how many are right.
- Wrong category: a key item tagged with a category the key doesn't allow.
- Not in key: tags on things the key doesn't list (and not marked `ok`).
