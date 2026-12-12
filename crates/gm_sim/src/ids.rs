//! Content ids the code refers to directly. `ContentDb::validate` checks they all exist.

macro_rules! ids {
    ($list:ident, $module:ident { $($name:ident = $val:literal),* $(,)? }) => {
    pub mod $module {
        $(pub const $name: &str = $val;)*
    }
    pub const $list: &[&str] = &[$($module::$name),*];
    };
}

ids!(THOUGHTS, thought {
    LEVELED_UP = "leveled_up",
    PLAYING_MY_CALLING = "playing_my_calling",
    FORCED_WRONG_SPEC = "forced_wrong_spec",
    RESENT_SPEC = "resent_spec",
    HATED_SPEC = "hated_spec",
    HAD_ARGUMENT = "had_argument",
    NICE_CHAT = "nice_chat",
    MOCKED = "mocked",
    FOUGHT_DUEL = "fought_duel",
    WON_DUEL = "won_duel",
    NEW_FRIEND = "new_friend",
    NEW_RIVAL = "new_rival",
    NEW_PARTNER = "new_partner",
    NEW_CHILD = "new_child",
    CAME_OF_AGE = "came_of_age",
    GROUPED_WITH_FAVORITE = "grouped_with_favorite",
    STUCK_WITH = "stuck_with",
    CHILD_DIED = "child_died",
    PARTNER_DIED = "partner_died",
    PARENT_DIED = "parent_died",
    SIBLING_DIED = "sibling_died",
    FRIEND_DIED = "friend_died",
    RIVAL_DIED = "rival_died",
    GUILDMATE_DIED = "guildmate_died",
    ATTENDED_FUNERAL = "attended_funeral",
    BLESSED = "blessed",
    CURSED = "cursed",
    CRISIS_OF_FAITH = "crisis_of_faith",
    CONVERTED = "converted",
    FAITH_CLASH = "faith_clash",
    VICTORY = "victory",
    DOWNED_BOSS = "downed_boss",
    WIPED = "wiped",
    NEARLY_DIED = "nearly_died",
    CHEATED_DEATH = "cheated_death",
    RAN_AWAY = "ran_away",
    LEFT_BEHIND = "left_behind",
    BLAMED_ME = "blamed_me",
    COVERED_FOR_ME = "covered_for_me",
    SEEKS_VENGEANCE = "seeks_vengeance",
    AVENGED = "avenged",
    INJURED = "injured",
    GOT_DROP = "got_drop",
    PASSED_OVER = "passed_over",
    LOST_ROLL = "lost_roll",
    RIVAL_GOT_DROP = "rival_got_drop",
    COUNCIL_RIGGED = "council_rigged",
    FAVORITISM = "favoritism",
    LOCKED_OUT = "locked_out",
    CARRIES_HEIRLOOM = "carries_heirloom",
    WEARING_FRIENDS_WORK = "wearing_friends_work",
    BROKEN_GEAR = "broken_gear",
    ENJOYING_WORK = "enjoying_work",
    LOVING_WORK = "loving_work",
    HATING_WORK = "hating_work",
    CRAFTED_MASTERPIECE = "crafted_masterpiece",
    BOTCHED_WORK = "botched_work",
    MASTERY = "mastery",
});

ids!(EFFECTS, effect {
    HALF_HEARTED = "half_hearted",
});
