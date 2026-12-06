#!/usr/bin/env python3
"""Builds crates/prepro-core/src/abstract_nouns.txt from WordNet 3.0.

One lowercase word per line: nouns whose common meanings are not things a
crew can supply ("formation", "moment", "maneuver"). The tagging model is not
asked about phrases ending in these words, so descriptive writing like "their
original formation" doesn't come back as a suggestion. Sounds, fights,
explosions, groups of people, and injuries are kept, since breakdowns list
them. Same license and notice as lexicon.tsv.

Run with nltk and the WordNet corpus:
    python3 scripts/build-abstract-nouns.py > crates/prepro-core/src/abstract_nouns.txt
"""

import re

from nltk.corpus import wordnet as wn

# Kinds of meaning a crew can supply, by WordNet's lexicographer file.
CONCRETE = {
    "noun.artifact", "noun.animal", "noun.food", "noun.object", "noun.person", "noun.plant",
    "noun.possession", "noun.substance", "noun.phenomenon", "noun.body", "noun.communication",
}
# Events and groups a breakdown still lists.
KEEP_UNDER = {
    wn.synset(s)
    for s in [
        "noise.n.01", "sound.n.04", "sound.n.01", "fight.n.02", "conflict.n.01", "explosion.n.01",
        "social_group.n.01", "gathering.n.01", "injury.n.01", "wound.n.01", "blemish.n.01",
        "attack.n.01", "shooting.n.01", "crash.n.02", "fall.n.01",
    ]
}
SENSES = 3  # the most common meanings decide


def kept(synset):
    if synset.lexname() in CONCRETE:
        return True
    return any(h in KEEP_UNDER for path in synset.hypernym_paths() for h in path)


words = set()
for lemma in wn.all_lemma_names(pos="n"):
    if not re.fullmatch(r"[a-z]{3,}", lemma):
        continue
    senses = wn.synsets(lemma, "n")[:SENSES]
    if senses and not any(kept(s) for s in senses):
        words.add(lemma)

for w in sorted(words):
    print(w)
