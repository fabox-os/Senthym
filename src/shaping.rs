//! Arabic text, shaped and ordered for display.
//!
//! `egui` 0.28 / `epaint` 0.28 maps each character to a glyph on its own and always lays runs out
//! left to right: it does neither OpenType shaping (so Arabic letters are drawn as isolated
//! shapes instead of their cursive initial/medial/final forms) nor Unicode bidi reordering (so a
//! right-to-left run reads backwards). Shaping landed upstream in egui 0.35 (harfrust); bidi
//! reordering is still unmerged as of egui 0.38 (tracking: emilk/egui#2517).
//!
//! The fix here works within what 0.28 actually accepts — plain `char`s it can look up in a
//! font's `cmap`, laid out in the order given — rather than waiting on either upstream change:
//!
//! 1. **Reshape**: each Arabic letter is replaced with the correctly-joined presentation-form
//!    character for its position in the word (isolated / initial / medial / final), using the
//!    bundled font's own Arabic Presentation Forms-B glyphs (U+FE70–U+FEFC). The mapping and the
//!    joining rules both come straight from Unicode's own data files (`ArabicShaping.txt`,
//!    `UnicodeData.txt`), not a hand-picked subset.
//! 2. **Reorder**: the shaped text is then put into visual order with the `unicode-bidi` crate
//!    (a straight implementation of UAX #9, the same algorithm browsers use), so mixed Arabic and
//!    Latin content (a transliterated name, a bracketed year) reads correctly throughout, not
//!    only pure-Arabic strings.
//!
//! Both steps run **only at draw time**, on a copy made for painting: nothing stored (the title
//! in the library, a saved playlist name, a search query) is ever reshaped or reordered, so
//! copying, searching and re-saving a string always see the original, untouched text.
//! `widgets::text_trunc` and the lyrics/bio text paths call [`for_display`] right before layout;
//! callers that truncate or wrap must do it on the string this function returns, since the
//! source and display character sequences may no longer be the same text run (bytes read in
//! logical order, not the drawn order).

use std::borrow::Cow;

/// How a letter connects to its neighbours (Unicode's `Joining_Type`, restricted to the values
/// the core Arabic block actually uses).
#[derive(Clone, Copy, PartialEq)]
enum JoinType {
    /// Joins to a connectable letter on either side (most Arabic letters).
    Dual,
    /// Only ever receives a join from the letter before it (isolated / final forms only).
    Right,
    /// Never joins at all (just the hamza, U+0621, on its own).
    NonJoining,
}

// (base codepoint, joining type, [isolated, initial, medial, final] presentation forms — 0 where
// that form does not exist, e.g. a Right-joining letter has no initial/medial). Generated from
// Unicode's ArabicShaping.txt (Joining_Type) and UnicodeData.txt (the <isolated>/<initial>/
// <medial>/<final> decompositions in the FE70–FEFC range), not typed by hand.
const SHAPING_TABLE: &[(u32, JoinType, [u32; 4])] = &[
    (0x0621, JoinType::NonJoining, [0xFE80, 0x0000, 0x0000, 0x0000]),
    (0x0622, JoinType::Right, [0xFE81, 0x0000, 0x0000, 0xFE82]),
    (0x0623, JoinType::Right, [0xFE83, 0x0000, 0x0000, 0xFE84]),
    (0x0624, JoinType::Right, [0xFE85, 0x0000, 0x0000, 0xFE86]),
    (0x0625, JoinType::Right, [0xFE87, 0x0000, 0x0000, 0xFE88]),
    (0x0626, JoinType::Dual, [0xFE89, 0xFE8B, 0xFE8C, 0xFE8A]),
    (0x0627, JoinType::Right, [0xFE8D, 0x0000, 0x0000, 0xFE8E]),
    (0x0628, JoinType::Dual, [0xFE8F, 0xFE91, 0xFE92, 0xFE90]),
    (0x0629, JoinType::Right, [0xFE93, 0x0000, 0x0000, 0xFE94]),
    (0x062A, JoinType::Dual, [0xFE95, 0xFE97, 0xFE98, 0xFE96]),
    (0x062B, JoinType::Dual, [0xFE99, 0xFE9B, 0xFE9C, 0xFE9A]),
    (0x062C, JoinType::Dual, [0xFE9D, 0xFE9F, 0xFEA0, 0xFE9E]),
    (0x062D, JoinType::Dual, [0xFEA1, 0xFEA3, 0xFEA4, 0xFEA2]),
    (0x062E, JoinType::Dual, [0xFEA5, 0xFEA7, 0xFEA8, 0xFEA6]),
    (0x062F, JoinType::Right, [0xFEA9, 0x0000, 0x0000, 0xFEAA]),
    (0x0630, JoinType::Right, [0xFEAB, 0x0000, 0x0000, 0xFEAC]),
    (0x0631, JoinType::Right, [0xFEAD, 0x0000, 0x0000, 0xFEAE]),
    (0x0632, JoinType::Right, [0xFEAF, 0x0000, 0x0000, 0xFEB0]),
    (0x0633, JoinType::Dual, [0xFEB1, 0xFEB3, 0xFEB4, 0xFEB2]),
    (0x0634, JoinType::Dual, [0xFEB5, 0xFEB7, 0xFEB8, 0xFEB6]),
    (0x0635, JoinType::Dual, [0xFEB9, 0xFEBB, 0xFEBC, 0xFEBA]),
    (0x0636, JoinType::Dual, [0xFEBD, 0xFEBF, 0xFEC0, 0xFEBE]),
    (0x0637, JoinType::Dual, [0xFEC1, 0xFEC3, 0xFEC4, 0xFEC2]),
    (0x0638, JoinType::Dual, [0xFEC5, 0xFEC7, 0xFEC8, 0xFEC6]),
    (0x0639, JoinType::Dual, [0xFEC9, 0xFECB, 0xFECC, 0xFECA]),
    (0x063A, JoinType::Dual, [0xFECD, 0xFECF, 0xFED0, 0xFECE]),
    (0x0641, JoinType::Dual, [0xFED1, 0xFED3, 0xFED4, 0xFED2]),
    (0x0642, JoinType::Dual, [0xFED5, 0xFED7, 0xFED8, 0xFED6]),
    (0x0643, JoinType::Dual, [0xFED9, 0xFEDB, 0xFEDC, 0xFEDA]),
    (0x0644, JoinType::Dual, [0xFEDD, 0xFEDF, 0xFEE0, 0xFEDE]),
    (0x0645, JoinType::Dual, [0xFEE1, 0xFEE3, 0xFEE4, 0xFEE2]),
    (0x0646, JoinType::Dual, [0xFEE5, 0xFEE7, 0xFEE8, 0xFEE6]),
    (0x0647, JoinType::Dual, [0xFEE9, 0xFEEB, 0xFEEC, 0xFEEA]),
    (0x0648, JoinType::Right, [0xFEED, 0x0000, 0x0000, 0xFEEE]),
    // Alef Maksura: Unicode gives it Joining_Type Dual (it does receive a join from the left,
    // mid-word), but — unlike every other dual-joining letter — the Presentation Forms-B block
    // never defined separate initial/medial glyphs for it, only isolated and final. A dual-joining
    // letter whose desired slot is empty falls back to the nearest one that exists (see
    // `pick_form`), so this row needs no special case of its own.
    (0x0649, JoinType::Dual, [0xFEEF, 0x0000, 0x0000, 0xFEF0]),
    (0x064A, JoinType::Dual, [0xFEF1, 0xFEF3, 0xFEF4, 0xFEF2]),
];

/// The two mandatory Lam-Alef ligatures (every font's Arabic rendering is expected to form
/// these; an unjoined lam followed by one of these alefs is not how Arabic is normally set).
/// (lam ligature partner codepoint, [isolated, final]).
const LAM_ALEF: &[(u32, [u32; 2])] = &[
    (0x0622, [0xFEF5, 0xFEF6]), // + Alef with Madda Above
    (0x0623, [0xFEF7, 0xFEF8]), // + Alef with Hamza Above
    (0x0625, [0xFEF9, 0xFEFA]), // + Alef with Hamza Below
    (0x0627, [0xFEFB, 0xFEFC]), // + plain Alef
];
const LAM: u32 = 0x0644;

/// Combining marks (harakat, Quranic annotations, the tatweel elongation): invisible to the
/// joining chain on both sides (a letter either side of one still joins straight through it),
/// and copied to the output unchanged — they have no presentation forms of their own.
fn is_transparent(c: char) -> bool {
    matches!(c as u32,
        0x0610..=0x061A | 0x064B..=0x065F | 0x0670 | 0x06D6..=0x06DC | 0x06DF..=0x06E4
        | 0x06E7..=0x06E8 | 0x06EA..=0x06ED | 0x0640 // tatweel
    )
}

fn shaping_row(c: char) -> Option<(JoinType, [u32; 4])> {
    SHAPING_TABLE.binary_search_by_key(&(c as u32), |(cp, ..)| *cp).ok().map(|i| (SHAPING_TABLE[i].1, SHAPING_TABLE[i].2))
}

/// Whether `c` is a letter that takes part in joining at all (so a neighbour can connect to it).
fn is_arabic_letter(c: char) -> bool {
    shaping_row(c).is_some()
}

/// The nearest earlier joining-relevant character's codepoint, skipping transparent marks.
fn prev_joining(chars: &[char], i: usize) -> Option<char> {
    let mut j = i;
    while j > 0 {
        j -= 1;
        if !is_transparent(chars[j]) {
            return Some(chars[j]);
        }
    }
    None
}

fn next_joining(chars: &[char], i: usize) -> Option<char> {
    let mut j = i + 1;
    while j < chars.len() {
        if !is_transparent(chars[j]) {
            return Some(chars[j]);
        }
        j += 1;
    }
    None
}

/// A neighbour on the left extends a join forward onto `c` when it is itself Dual (never
/// Right or NonJoining, which only ever receive — they don't pass a join on to what follows).
fn joins_forward(c: Option<char>) -> bool {
    c.and_then(shaping_row).map(|(jt, _)| jt == JoinType::Dual).unwrap_or(false)
}

/// A neighbour on the right accepts an incoming join when it is a letter at all (Dual or Right;
/// NonJoining, like hamza alone, never accepts one).
fn accepts_join(c: Option<char>) -> bool {
    c.and_then(shaping_row).map(|(jt, _)| jt != JoinType::NonJoining).unwrap_or(false)
}

/// `form` is 0=isolated, 1=initial, 2=medial, 3=final; falls back to the nearest shape that
/// actually exists when the ideal one is empty (Alef Maksura: initial/medial → isolated/final).
fn pick_form(forms: [u32; 4], form: usize) -> u32 {
    let order: [usize; 4] = match form {
        1 => [1, 0, 0, 0], // initial, else isolated
        2 => [2, 3, 0, 0], // medial, else final, else isolated
        3 => [3, 0, 0, 0], // final, else isolated
        _ => [0, 0, 0, 0],
    };
    order.into_iter().map(|i| forms[i]).find(|&cp| cp != 0).unwrap_or(forms[0])
}

/// Each Arabic letter replaced with its correctly-joined presentation form for where it sits in
/// its word; everything else (spaces, Latin, digits, punctuation, already-shaped text) passes
/// through unchanged. Still in logical (reading) order — `for_display` reorders it for screen.
fn reshape(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        // The mandatory Lam-Alef ligature: two letters become one glyph.
        if c as u32 == LAM {
            if let Some(&next) = chars.get(i + 1) {
                if let Some((_, pair)) = LAM_ALEF.iter().find(|(cp, _)| *cp == next as u32) {
                    let joins_prev = joins_forward(prev_joining(&chars, i));
                    let after = next_joining(&chars, i + 1);
                    out.push(char::from_u32(if joins_prev { pair[1] } else { pair[0] }).unwrap_or(c));
                    // The ligature's own trailing join (to whatever follows the alef) still needs
                    // the alef's ordinary final-or-isolated behaviour, so it is not re-emitted:
                    // Alef never joins forward (it is Right-joining), so nothing further to do.
                    let _ = after;
                    i += 2;
                    continue;
                }
            }
        }
        match shaping_row(c) {
            Some((jt, forms)) => {
                let joins_prev = joins_forward(prev_joining(&chars, i));
                let joins_next = jt != JoinType::Right && jt != JoinType::NonJoining && accepts_join(next_joining(&chars, i));
                let form = match (joins_prev, joins_next) {
                    (false, false) => 0,
                    (false, true) => 1,
                    (true, true) => 2,
                    (true, false) => 3,
                };
                out.push(char::from_u32(pick_form(forms, form)).unwrap_or(c));
            }
            None => out.push(c),
        }
        i += 1;
    }
    out
}

/// True once there is any Arabic-block letter to reshape (the common case — plain Latin text —
/// returns instantly, with nothing allocated).
fn has_arabic(s: &str) -> bool {
    s.chars().any(is_arabic_letter)
}

/// `s`, shaped and put in visual order for painting — or `s` itself, untouched, when it holds no
/// right-to-left text at all (the common case, at no extra cost). Call this right before handing
/// text to egui for layout, never before storing, searching or copying it: the string it returns
/// is for display only, and its characters are in screen order, not reading order, so truncate or
/// wrap *that* string, not the original.
pub fn for_display(s: &str) -> Cow<'_, str> {
    if !unicode_bidi::BidiInfo::new(s, None).has_rtl() {
        return Cow::Borrowed(s);
    }
    let logical = if has_arabic(s) { reshape(s) } else { s.to_string() };
    let bidi = unicode_bidi::BidiInfo::new(&logical, None);
    let mut visual = String::with_capacity(logical.len());
    for para in &bidi.paragraphs {
        let line = para.range.clone();
        visual.push_str(&bidi.reorder_line(para, line));
    }
    Cow::Owned(visual)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_latin_is_untouched_and_borrowed() {
        match for_display("Stole the Show") {
            Cow::Borrowed(s) => assert_eq!(s, "Stole the Show"),
            Cow::Owned(_) => panic!("Latin text should never be reshaped or copied"),
        }
    }

    #[test]
    fn matches_the_reported_example_exactly() {
        // From https://github.com/fabox-os/Senthym/issues/8: the logical string حسين نعمة
        // (HAH SEEN YEH NOON, space, NOON AIN MEEM TEH-MARBUTA) must become, in final visual
        // order, exactly the codepoint sequence the report gives (space included, at its
        // visually-reordered position): FE94 FEE4 FECC FEE7 ' ' FEE6 FEF4 FEB4 FEA3.
        let logical: String = [0x062D, 0x0633, 0x064A, 0x0646, 0x0020, 0x0646, 0x0639, 0x0645, 0x0629]
            .iter()
            .map(|&cp| char::from_u32(cp).unwrap())
            .collect();
        let want: String = [0xFE94, 0xFEE4, 0xFECC, 0xFEE7, 0x0020, 0xFEE6, 0xFEF4, 0xFEB4, 0xFEA3]
            .iter()
            .map(|&cp| char::from_u32(cp).unwrap())
            .collect();
        assert_eq!(for_display(&logical), want);
    }

    #[test]
    fn joining_depends_on_position_in_the_word() {
        // The four forms of HAH (0x062D) alone, at the start, middle and end of a word, and on
        // its own — checked straight out of `reshape`, before bidi visual-reorders the string.
        assert_eq!(reshape("\u{062D}"), "\u{FEA1}"); // isolated: no neighbours
        assert_eq!(reshape("\u{062D}\u{0628}"), "\u{FEA3}\u{FE90}"); // initial + final
        assert_eq!(reshape("\u{0628}\u{062D}\u{0628}"), "\u{FE91}\u{FEA4}\u{FE90}"); // initial, medial, final
    }

    #[test]
    fn a_non_letter_breaks_the_joining_chain() {
        // A space, a Latin letter or a digit between two Arabic letters ends the word on both
        // sides, same as it would between two words.
        assert_eq!(reshape("\u{0628} \u{0628}"), "\u{FE8F} \u{FE8F}"); // isolated, isolated
        assert_eq!(reshape("\u{0628}5\u{0628}"), "\u{FE8F}5\u{FE8F}");
    }

    #[test]
    fn harakat_are_transparent_to_joining() {
        // A diacritic over the middle letter must not stop the letters either side of it from
        // joining through it, and is itself copied through unchanged.
        let shaped = reshape("\u{0628}\u{064E}\u{062D}"); // beh + fatha + hah
        assert_eq!(shaped, "\u{FE91}\u{064E}\u{FEA2}"); // beh initial, fatha unchanged, hah final
    }

    #[test]
    fn right_joining_letter_breaks_the_chain_going_forward() {
        // Alef (R-type) only ever has isolated/final forms itself, and — unlike a Dual letter —
        // never passes a join on to what follows it, even though it does receive one from what
        // came before. "بابAB" (beh-alef-beh): the first beh joins INTO the alef (initial), the
        // alef takes its final form, and the second beh starts a new, unconnected segment
        // (isolated) because the alef never joins forward — exactly how "باب" (door) is set.
        let shaped = reshape("\u{0628}\u{0627}\u{0628}"); // beh + alef + beh
        assert_eq!(shaped, "\u{FE91}\u{FE8E}\u{FE8F}"); // beh initial, alef final, beh isolated
    }

    #[test]
    fn mandatory_lam_alef_ligature() {
        assert_eq!(reshape("\u{0644}\u{0627}"), "\u{FEFB}"); // lam+alef on their own: isolated ligature
        assert_eq!(reshape("\u{0628}\u{0644}\u{0627}"), "\u{FE91}\u{FEFC}"); // beh initial (joins the lam) + lam+alef final ligature
    }

    #[test]
    fn mixed_arabic_and_latin_reorders_only_the_rtl_run() {
        // "Kygo حسين" (a Latin name, then an Arabic word): the Latin part keeps reading
        // left-to-right and stays first; only the Arabic run is put in right-to-left visual order.
        let mixed = "Kygo \u{062D}\u{0633}\u{064A}\u{0646}";
        let shown = for_display(mixed);
        assert!(shown.starts_with("Kygo "), "Latin prefix should stay in place: {shown:?}");
        assert!(shown.contains('\u{FEA3}'), "the Arabic run should be shaped: {shown:?}");
    }
}
