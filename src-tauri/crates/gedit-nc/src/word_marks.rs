//! Two words of the Okuma machining centre that are no rate: a one-digit feed without a
//! point, which picks a feed stored on the machine, and an `S` written from `G297` to
//! `G296`, which is a position of the spindle. The commands that read a feed or a speed ask
//! here. A control with neither mark in its data has no such words.

use crate::code_entry::CodeEntries;
use crate::json::Json;
use crate::modal::py_str;

/// The number of the stored feed that the value `text`, written without a point, picks on a
/// control whose profile has `addresses.storedFeedMax`; `None` for every other value.
pub fn stored_feed(text: &str, max: i64) -> Option<i64> {
    let number: i64 = text.parse().ok()?;
    (1..=max).contains(&number).then_some(number)
}

/// `addresses.storedFeedMax` of a profile: 0 where there is no such thing as a stored feed.
pub fn stored_feed_max(profile: &Json) -> i64 {
    profile
        .get("addresses")
        .get("storedFeedMax")
        .as_int()
        .unwrap_or(0)
}

/// `(code, line)` while the plain spindle word is a position of the spindle and no speed.
pub type Angle = Option<(String, i64)>;

/// Applies the `sets.spindleWord` of the codes of one line: `angle` (Okuma `G297`) makes the
/// plain spindle word a position of the spindle from here on, `speed` (`G296`) ends that.
pub fn set_spindle_word<'j>(
    angle: &mut Angle,
    codes: &CodeEntries,
    entries: impl IntoIterator<Item = &'j Json>,
    line: i64,
) {
    for entry in entries {
        match codes.of(entry).sets.text("spindleWord") {
            Some("angle") => {
                *angle = Some((py_str(entry.get("code")), line));
            }
            Some("speed") => *angle = None,
            _ => {}
        }
    }
}
