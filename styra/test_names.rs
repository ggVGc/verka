//! Random Git fixture names shared by setup helpers and assertions.
//! Each role gets a fresh name per test binary, stable across worker threads.
use std::hash::{BuildHasher, RandomState};
use std::sync::LazyLock;

#[allow(dead_code)]
pub fn root() -> &'static str {
    static PATH: LazyLock<String> = LazyLock::new(|| format!("/{}", checkout()));
    &PATH
}

fn generate() -> String {
    let mut bits = RandomState::new().hash_one(());
    (0..8)
        .map(|_| {
            let letter = b'a' + (bits % 26) as u8;
            bits /= 26;
            char::from(letter)
        })
        .collect()
}

// The test crates use different subsets of the fixtures.
macro_rules! names {
    ($($role:ident),*) => {$(
        #[allow(dead_code)]
        pub fn $role() -> &'static str {
            static NAME: LazyLock<String> = LazyLock::new(generate);
            &NAME
        }
    )*};
}

names!(
    base, topic, other, previous, current, target, missing, saved, checkout, linked, shared,
    separate, external, source, child, sibling
);
