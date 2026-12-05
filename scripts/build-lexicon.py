#!/usr/bin/env python3
"""Builds crates/prepro-core/src/lexicon.tsv from WordNet 3.0.

Each line is "phrase<TAB>category": a common noun and the breakdown category
its most common meaning belongs to. The suggester uses it to spot lowercase
mentions ("she grabs the revolver"). WordNet 3.0's license allows any use,
commercial included, as long as its notice ships with it (see
crates/prepro-core/src/LEXICON-NOTICE.txt).

Run with nltk installed and the WordNet corpus downloaded:
    python3 scripts/build-lexicon.py > crates/prepro-core/src/lexicon.tsv
It is not run during builds; the generated file is checked in.
"""

import re
import sys

from nltk.corpus import wordnet as wn

# First matching rule wins, so specific branches come before broad ones.
RULES = [
    ("makeup_hair", ["hairpiece.n.01", "injury.n.01", "cosmetic.n.01", "body_substance.n.01"]),
    ("wardrobe", ["clothing.n.01", "footwear.n.02", "headdress.n.01", "jewelry.n.01", "glove.n.02"]),
    ("vehicles_animals", ["conveyance.n.03", "animal.n.01"]),
    ("special_effects", ["precipitation.n.03", "fire.n.01", "explosion.n.01", "smoke.n.01", "fog.n.02"]),
    (
        "props",
        [
            "weapon.n.01",
            "container.n.01",
            "implement.n.01",
            "device.n.01",
            "equipment.n.01",
            "toiletry.n.01",
            "document.n.01",
            "book.n.01",
            "publication.n.01",
            "photograph.n.01",
            "food.n.02",
            "beverage.n.01",
            "tableware.n.01",
            "drinking_vessel.n.01",
            "toy.n.03",
            "money.n.01",
            "tobacco_product.n.01",
            "emblem.n.01",
        ],
    ),
]

# Branches that are sets or set dressing, not things a department supplies.
EXCLUDE = ["structure.n.01", "furniture.n.01", "way.n.06", "geological_formation.n.01", "body_part.n.01"]

# Common words the rules miss or get wrong, by hand.
EXTRA = {
    "props": "mug glass ring badge cigarette cigar sandwich flare candle lighter wallet purse "
    "briefcase backpack phone cellphone smartphone laptop tablet notebook envelope ticket map "
    "photo photograph syringe pill pills bandage handcuffs flashlight torch watch key keys pen "
    "newspaper letter umbrella rope coin coins flowers bouquet glasses sunglasses",
    "special_effects": "smoke fog mist sparks explosion fireball gunfire fire flames",
    "makeup_hair": "blood scar bruise tattoo wig beard mustache moustache sweat tears",
    "vehicles_animals": "van minivan pickup suv",
    "extras_atmosphere": "crowd crowds pedestrians passersby onlookers commuters diners shoppers",
}
# Too generic, or far more often something else in a script.
STOP = set(
    "thing object item stuff piece part set lot end top side edge corner front back point line "
    "unit device container vehicle animal food drink article material substance kind sort type "
    "form figure shape mass body head face hand foot arm leg eye eyes mouth hair heart "
    "light water air ground floor wall roof door window room house home place space spot area "
    "game play work job case hold catch draw fall run turn step stand break rest press cover "
    "pick pick-up hit shot strike blow kick round charge heat spring fall stick bar "
    "check change chance note cast crew party team match plant tie fan bear bat "
    "crane seal mole duck ram star bill bolt hook iron board switch tape pad plug lead toast "
    "chip chips cell can jar date cut slip bank stamp beat hat-trick gas oil power "
    "fly flies trip coach train buck cock tank harm injury damage trauma "
    "shelf shelves counter cabinet cupboard curb sidewalk railing".split()
)
DEPTH_MIN = 6  # shallower synsets are categories ("tool"), not things


def category(synset):
    paths = synset.hypernym_paths()
    names = {h.name() for p in paths for h in p}
    if any(x in names for x in EXCLUDE):
        return None
    for cat, roots in RULES:
        if any(r in names for r in roots):
            return cat
    return None


def main():
    out = {}
    for lemma_name in wn.all_lemma_names(pos=wn.NOUN):
        phrase = lemma_name.replace("_", " ")
        if not re.fullmatch(r"[a-z][a-z' -]*[a-z]", phrase) or phrase.count(" ") > 2 or phrase in STOP:
            continue
        synsets = wn.synsets(lemma_name, pos=wn.NOUN)
        first = synsets[0]
        # Only the most common meaning counts; skip words mostly used as verbs.
        verbs = sum(l.count() for s in wn.synsets(lemma_name, pos=wn.VERB) for l in s.lemmas() if l.name() == lemma_name)
        nouns = sum(l.count() for s in synsets for l in s.lemmas() if l.name() == lemma_name)
        if verbs > nouns * 2 and verbs > 3:
            continue
        if first.min_depth() < DEPTH_MIN:
            continue
        cat = category(first)
        # Thousands of species and models nobody writes in a script: keep
        # animals and vehicles that turn up in everyday text (SemCor counts).
        if cat == "vehicles_animals" and nouns == 0 and " " in phrase:
            continue
        if cat == "vehicles_animals" and nouns == 0 and first.min_depth() > 12:
            continue
        if cat:
            out[phrase] = cat
    for cat, words in EXTRA.items():
        for w in words.split():
            out[w] = cat
    # Two-word extras.
    for p, cat in [("muzzle flash", "special_effects"), ("car keys", "props"), ("fake blood", "makeup_hair")]:
        out[p] = cat
    sys.stdout.write("# Generated by scripts/build-lexicon.py from WordNet 3.0. See LEXICON-NOTICE.txt.\n")
    for phrase in sorted(out):
        sys.stdout.write(f"{phrase}\t{out[phrase]}\n")


if __name__ == "__main__":
    main()
