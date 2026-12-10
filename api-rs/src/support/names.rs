use rand::seq::IndexedRandom;

const ADJECTIVES: &[&str] = &[
    "able", "adorable", "agile", "amused", "angry", "brave", "bright", "busy", "calm", "careful", "clever",
    "cold", "cosmic", "crazy", "curious", "daring", "eager", "elegant", "fancy", "fast", "fierce", "fluffy",
    "friendly", "funny", "gentle", "giant", "glad", "grumpy", "happy", "hidden", "honest", "hungry", "icy",
    "jolly", "kind", "lazy", "lucky", "magic", "mighty", "noisy", "polite", "proud", "quick", "quiet",
    "rapid", "sharp", "shy", "silent", "sleepy", "sneaky", "swift", "tiny", "wild", "wise", "zany",
];

const COLORS: &[&str] = &[
    "amaranth", "amber", "aqua", "azure", "beige", "black", "blue", "bronze", "brown", "coffee", "copper",
    "coral", "crimson", "cyan", "emerald", "fuchsia", "gold", "gray", "green", "harlequin", "indigo",
    "ivory", "jade", "lavender", "lime", "magenta", "maroon", "moccasin", "olive", "orange", "peach", "pink",
    "plum", "purple", "red", "rose", "salmon", "sapphire", "scarlet", "silver", "tan", "teal", "tomato",
    "turquoise", "violet", "white", "yellow",
];

const ANIMALS: &[&str] = &[
    "albatross", "alligator", "ant", "badger", "bat", "bear", "beaver", "bee", "bison", "buffalo", "camel",
    "cat", "cheetah", "cobra", "crab", "crow", "deer", "dog", "dolphin", "donkey", "eagle", "eel", "elephant",
    "falcon", "ferret", "flamingo", "fox", "frog", "gecko", "giraffe", "goat", "gorilla", "hamster", "hawk",
    "hedgehog", "hippo", "horse", "hyena", "jaguar", "kangaroo", "koala", "lemur", "leopard", "lion",
    "lizard", "llama", "lobster", "mole", "monkey", "moose", "mouse", "octopus", "otter", "owl", "panda",
    "panther", "parrot", "penguin", "pigeon", "rabbit", "raccoon", "rhino", "salmon", "shark", "sheep",
    "sloth", "snail", "snake", "spider", "squid", "squirrel", "swan", "tiger", "toad", "turtle", "walrus",
    "weasel", "whale", "wolf", "wombat", "zebra",
];

/// A random `adjective-color-animal` name, like the `unique-names-generator` package builds.
pub fn random_name() -> String {
    let mut rng = rand::rng();

    [ADJECTIVES, COLORS, ANIMALS]
        .iter()
        .map(|words| *words.choose(&mut rng).expect("word lists are not empty"))
        .collect::<Vec<_>>()
        .join("-")
}
