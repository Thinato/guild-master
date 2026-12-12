//! Content ids the code refers to directly. `ContentDb::validate` checks they all exist.

pub mod thought {
    pub const LEVELED_UP: &str = "leveled_up";
    pub const PLAYING_MY_CALLING: &str = "playing_my_calling";
    pub const FORCED_WRONG_SPEC: &str = "forced_wrong_spec";
    pub const RESENT_SPEC: &str = "resent_spec";
    pub const HATED_SPEC: &str = "hated_spec";
}

pub mod effect {
    pub const HALF_HEARTED: &str = "half_hearted";
}

pub const THOUGHTS: &[&str] = &[
    thought::LEVELED_UP,
    thought::PLAYING_MY_CALLING,
    thought::FORCED_WRONG_SPEC,
    thought::RESENT_SPEC,
    thought::HATED_SPEC,
];

pub const EFFECTS: &[&str] = &[effect::HALF_HEARTED];
