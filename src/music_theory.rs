//! Music-theory helpers for agent tools: scale queries, roman numerals,
//! diatonic harmony, chord voicings, deterministic PRNG and small utilities
//! shared by the melodic generators.

use crate::model::{mask_from_intervals, note_to_string, Module, JAM_ROOT_NAMES, JAM_SCALES};

/// Resolved scale context used by all theory-aware agent tools.
#[derive(Clone, Debug)]
pub struct ScaleInfo {
    pub root: u8,
    pub idx: usize,
    pub name: String,
    pub intervals: Vec<i32>,
    pub mask: u16,
    pub custom: bool,
}

impl ScaleInfo {
    pub fn scale_len(&self) -> i32 {
        self.intervals.len().max(1) as i32
    }

    /// Note byte (1..=96) for a 1-based scale degree at `octave`.
    pub fn note_for_degree(&self, degree: i32, octave: i32) -> Result<u8, String> {
        note_from_degree(self.root, &self.intervals, degree, octave)
    }

    /// Semitone offset from the scale root for a 1-based degree, with octave
    /// wraparound (degree 8 = root + octave).
    pub fn degree_semitone(&self, degree: i32) -> i32 {
        let n = self.scale_len();
        let d = degree - 1;
        let oct = d.div_euclid(n);
        let idx = d.rem_euclid(n) as usize;
        oct * 12 + self.intervals[idx]
    }

    /// Diatonic chord stacked in scale thirds starting at `degree`.
    pub fn stack_degrees(&self, degree: i32, notes: usize) -> Vec<i32> {
        let base = self.degree_semitone(degree);
        (0..notes)
            .map(|k| self.degree_semitone(degree + 2 * k as i32) - base)
            .collect()
    }

    /// Diatonic triad quality on a 1-based scale degree.
    pub fn diatonic_triad(&self, degree: i32) -> ChordQuality {
        classify_triad(&self.stack_degrees(degree, 3))
    }

    /// Diatonic seventh-chord quality on a 1-based scale degree.
    pub fn diatonic_seventh(&self, degree: i32) -> ChordQuality {
        classify_seventh(&self.stack_degrees(degree, 4))
    }
}

pub fn normalize_scale_key(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_uppercase()
}

/// Find a built-in or custom scale by readable name (case/space/short-name
/// tolerant). Also accepts a few common aliases.
pub fn find_scale_index(module: &Module, name: &str) -> Option<usize> {
    let want = normalize_scale_key(name);
    if want.is_empty() {
        return None;
    }
    let aliases: &[(&str, &str)] = &[
        ("MIN", "MINOR"),
        ("MAJ", "MAJOR"),
        ("HARMONICMINOR", "HARM MIN"),
        ("MELODICMINOR", "MEL MIN"),
        ("PENTATONICMINOR", "PENTA MIN"),
        ("PENTATONICMAJOR", "PENTA MAJ"),
        ("PENTAMINOR", "PENTA MIN"),
        ("PENTAMAJOR", "PENTA MAJ"),
        ("WHOLE", "WHOLE TONE"),
    ];
    let target = aliases
        .iter()
        .find(|(a, _)| *a == want)
        .map(|(_, full)| normalize_scale_key(full))
        .unwrap_or_else(|| want.clone());
    for i in 0..module.scale_count() {
        if normalize_scale_key(&module.scale_name_at(i)) == target {
            return Some(i);
        }
        if i < JAM_SCALES.len() {
            let short = normalize_scale_key(crate::model::JAM_SCALE_SHORT[i]);
            if short == target {
                return Some(i);
            }
        } else if let Some(c) = module.custom_scales.get(i - JAM_SCALES.len()) {
            if normalize_scale_key(&c.short_name()) == target {
                return Some(i);
            }
        }
    }
    // Fallback to the built-in table (works even for a module whose custom
    // list was not populated yet).
    JAM_SCALES
        .iter()
        .position(|(n, _)| normalize_scale_key(n) == target)
}

pub fn parse_root_arg(s: &str) -> Option<u8> {
    crate::agent_api::parse_root_pc(s)
}

/// Resolve `key`/`root`/`scale_root` and `scale`/`scale_name`/`scale_index`
/// from a JSON argument object, defaulting to the module's current scale.
pub fn resolve_scale_from_args(
    module: &Module,
    args: &crate::json::Json,
) -> Result<ScaleInfo, String> {
    let root_arg = args
        .get("key")
        .or_else(|| args.get("root"))
        .or_else(|| args.get("scale_root"));
    let root = match root_arg {
        Some(v) => {
            if let Some(s) = v.as_str() {
                parse_root_arg(s).ok_or_else(|| format!("invalid root/key '{s}'"))?
            } else if let Some(n) = v.as_u64() {
                (n % 12) as u8
            } else {
                return Err("'key'/'root' must be a note name like C, F# or 0..11".into());
            }
        }
        None => module.scale_root_pc(),
    };
    let idx = if let Some(v) = args.get("scale_name") {
        let s = v.as_str().ok_or("'scale_name' must be a string")?;
        find_scale_index(module, s).ok_or_else(|| format!("unknown scale '{s}'"))?
    } else if let Some(v) = args.get("scale") {
        if let Some(s) = v.as_str() {
            find_scale_index(module, s).ok_or_else(|| format!("unknown scale '{s}'"))?
        } else if let Some(n) = v.as_u64() {
            let n = n as usize;
            if n >= module.scale_count() {
                return Err(format!(
                    "scale index {n} out of range (0..{})",
                    module.scale_count().saturating_sub(1)
                ));
            }
            n
        } else {
            return Err("'scale' must be a scale name or index".into());
        }
    } else if let Some(v) = args.get("scale_index") {
        let n = v
            .as_usize()
            .ok_or("'scale_index' must be a non-negative integer")?;
        if n >= module.scale_count() {
            return Err(format!(
                "scale_index {n} out of range (0..{})",
                module.scale_count().saturating_sub(1)
            ));
        }
        n
    } else {
        module.scale_idx()
    };
    let name = module.scale_name_at(idx);
    let custom = module.is_custom_scale(idx);
    let mask = if idx < module.scale_count() {
        module.scale_mask_at(idx)
    } else {
        let fallback = &JAM_SCALES[idx % JAM_SCALES.len()];
        mask_from_intervals(fallback.1)
    };
    let intervals = if idx < module.scale_count() {
        module.scale_intervals_at(idx)
    } else if idx < JAM_SCALES.len() {
        JAM_SCALES[idx].1.to_vec()
    } else {
        crate::model::mask_to_intervals(mask)
    };
    Ok(ScaleInfo {
        root,
        idx,
        name,
        intervals,
        mask,
        custom,
    })
}

/// Note byte (1..=96) for a 1-based scale degree (`1` = root) at `octave`.
pub fn note_from_degree(
    root: u8,
    intervals: &[i32],
    degree: i32,
    octave: i32,
) -> Result<u8, String> {
    if intervals.is_empty() {
        return Err("scale has no notes".into());
    }
    if degree == 0 {
        return Err("scale degrees are 1-based (1 = root); degree 0 is invalid".into());
    }
    if !(0..=7).contains(&octave) {
        return Err(format!("octave {octave} out of range 0..7"));
    }
    let n = intervals.len() as i32;
    let d = degree - 1;
    let oct = d.div_euclid(n);
    let idx = d.rem_euclid(n) as usize;
    let semi = octave * 12 + root as i32 + intervals[idx] + oct * 12;
    let note = 1 + semi;
    if (1..=96).contains(&note) {
        Ok(note as u8)
    } else {
        Err(format!(
            "degree {degree} at octave {octave} resolves outside C-0..B-7"
        ))
    }
}

/// Diatonic degree-index of a note byte relative to the scale root (0 = degree
/// 1 in the octave containing the root; may be negative or > scale length).
pub fn note_degree_index(note: u8, root: u8, intervals: &[i32]) -> Option<i32> {
    if !(1..=96).contains(&note) || intervals.is_empty() {
        return None;
    }
    let n = intervals.len() as i32;
    let rel = (note as i32 - 1) - root as i32;
    let pc = rel.rem_euclid(12);
    let idx = intervals.iter().position(|&iv| iv.rem_euclid(12) == pc)?;
    let oct = (rel - intervals[idx]).div_euclid(12);
    Some(oct * n + idx as i32)
}

/// Convert a linear scale-step index (inverse of [`note_degree_index`]) back
/// to a note byte.
pub fn note_from_degree_index(
    index: i32,
    root: u8,
    intervals: &[i32],
    min_note: u8,
    max_note: u8,
) -> Option<u8> {
    if intervals.is_empty() {
        return None;
    }
    let n = intervals.len() as i32;
    let oct = index.div_euclid(n);
    let idx = index.rem_euclid(n) as usize;
    let semi = root as i32 + intervals[idx] + oct * 12;
    let note = 1 + semi;
    if note < min_note as i32 || note > max_note as i32 || !(1..=96).contains(&note) {
        return None;
    }
    Some(note as u8)
}

/// Scale notes within an inclusive note-byte range.
pub fn scale_notes_in_range(root: u8, intervals: &[i32], low: u8, high: u8) -> Vec<u8> {
    if intervals.is_empty() || high < low {
        return Vec::new();
    }
    (low..=high)
        .filter(|&note| {
            crate::model::note_in_scale_mask(note, root, mask_from_intervals(intervals))
        })
        .collect()
}

/// Parse a scale degree expression like `3`, `"3"`, `"b3"`, `"#4"`, `"1"` into
/// `(1-based degree, accidental semitones)`.
pub fn parse_degree_text(s: &str) -> Result<(i32, i32), String> {
    let t = s.trim();
    if t.is_empty() {
        return Err("empty degree".into());
    }
    let mut acc = 0i32;
    let mut rest = t;
    while let Some(&c) = rest.as_bytes().first() {
        match c {
            b'b' | b'B' => {
                acc -= 1;
                rest = &rest[1..];
            }
            b'#' => {
                acc += 1;
                rest = &rest[1..];
            }
            _ => break,
        }
    }
    let degree: i32 = rest
        .parse()
        .map_err(|_| format!("invalid degree '{t}' (use 1..N with optional b/# accidentals)"))?;
    if degree == 0 {
        return Err("scale degrees are 1-based (use 1 for the root, 8 for the next octave)".into());
    }
    Ok((degree, acc))
}

pub fn parse_degree_json(v: &crate::json::Json) -> Result<(i32, i32), String> {
    if let Some(n) = v.as_i64() {
        if n == 0 {
            return Err("scale degrees are 1-based (use 1 for the root)".into());
        }
        Ok((n as i32, 0))
    } else if let Some(s) = v.as_str() {
        parse_degree_text(s)
    } else {
        Err("degree must be an integer or a string like '3' or 'b7'".into())
    }
}

/// Chord quality/extension used by progression/voicing and arpeggio tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChordQuality {
    Major,
    Minor,
    Dim,
    Aug,
    Sus2,
    Sus4,
    Dom7,
    Maj7,
    Min7,
    HalfDim7,
    Dim7,
    Aug7,
    Add9,
    MinAdd9,
    Maj9,
    Min9,
    Dom9,
    Six,
    Minor6,
}

impl ChordQuality {
    pub fn intervals(self) -> &'static [i32] {
        match self {
            ChordQuality::Major => &[0, 4, 7],
            ChordQuality::Minor => &[0, 3, 7],
            ChordQuality::Dim => &[0, 3, 6],
            ChordQuality::Aug => &[0, 4, 8],
            ChordQuality::Sus2 => &[0, 2, 7],
            ChordQuality::Sus4 => &[0, 5, 7],
            ChordQuality::Dom7 => &[0, 4, 7, 10],
            ChordQuality::Maj7 => &[0, 4, 7, 11],
            ChordQuality::Min7 => &[0, 3, 7, 10],
            ChordQuality::HalfDim7 => &[0, 3, 6, 10],
            ChordQuality::Dim7 => &[0, 3, 6, 9],
            ChordQuality::Aug7 => &[0, 4, 8, 10],
            ChordQuality::Add9 => &[0, 4, 7, 14],
            ChordQuality::MinAdd9 => &[0, 3, 7, 14],
            ChordQuality::Maj9 => &[0, 4, 7, 11, 14],
            ChordQuality::Min9 => &[0, 3, 7, 10, 14],
            ChordQuality::Dom9 => &[0, 4, 7, 10, 14],
            ChordQuality::Six => &[0, 4, 7, 9],
            ChordQuality::Minor6 => &[0, 3, 7, 9],
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            ChordQuality::Major => "major",
            ChordQuality::Minor => "minor",
            ChordQuality::Dim => "diminished",
            ChordQuality::Aug => "augmented",
            ChordQuality::Sus2 => "sus2",
            ChordQuality::Sus4 => "sus4",
            ChordQuality::Dom7 => "dominant7",
            ChordQuality::Maj7 => "major7",
            ChordQuality::Min7 => "minor7",
            ChordQuality::HalfDim7 => "half_diminished7",
            ChordQuality::Dim7 => "diminished7",
            ChordQuality::Aug7 => "augmented7",
            ChordQuality::Add9 => "add9",
            ChordQuality::MinAdd9 => "minor_add9",
            ChordQuality::Maj9 => "major9",
            ChordQuality::Min9 => "minor9",
            ChordQuality::Dom9 => "dominant9",
            ChordQuality::Six => "6",
            ChordQuality::Minor6 => "minor6",
        }
    }

    pub fn is_seventh(self) -> bool {
        matches!(
            self,
            ChordQuality::Dom7
                | ChordQuality::Maj7
                | ChordQuality::Min7
                | ChordQuality::HalfDim7
                | ChordQuality::Dim7
                | ChordQuality::Aug7
                | ChordQuality::Maj9
                | ChordQuality::Min9
                | ChordQuality::Dom9
        )
    }

    pub fn is_minorish(self) -> bool {
        matches!(
            self,
            ChordQuality::Minor
                | ChordQuality::Min7
                | ChordQuality::MinAdd9
                | ChordQuality::Min9
                | ChordQuality::Minor6
                | ChordQuality::Dim
                | ChordQuality::Dim7
                | ChordQuality::HalfDim7
        )
    }

    pub fn with_voicing(self, voicing: &str) -> ChordQuality {
        match voicing {
            "triad" | "auto" | "" => match self {
                ChordQuality::Dom7 => ChordQuality::Major,
                ChordQuality::Maj7 => ChordQuality::Major,
                ChordQuality::Min7 => ChordQuality::Minor,
                ChordQuality::HalfDim7 => ChordQuality::Dim,
                ChordQuality::Dim7 => ChordQuality::Dim,
                ChordQuality::Aug7 => ChordQuality::Aug,
                ChordQuality::Add9 => ChordQuality::Major,
                ChordQuality::MinAdd9 => ChordQuality::Minor,
                ChordQuality::Maj9 => ChordQuality::Major,
                ChordQuality::Min9 => ChordQuality::Minor,
                ChordQuality::Dom9 => ChordQuality::Major,
                other => other,
            },
            "7th" | "seventh" | "7" => match self {
                ChordQuality::Major => ChordQuality::Maj7,
                ChordQuality::Minor => ChordQuality::Min7,
                ChordQuality::Dim => ChordQuality::HalfDim7,
                ChordQuality::Aug => ChordQuality::Aug7,
                ChordQuality::Sus2 | ChordQuality::Sus4 => self,
                other => other,
            },
            "sus" | "sus4" => ChordQuality::Sus4,
            "sus2" => ChordQuality::Sus2,
            "add9" => match self {
                ChordQuality::Minor | ChordQuality::Min7 | ChordQuality::Min9 => {
                    ChordQuality::MinAdd9
                }
                _ => ChordQuality::Add9,
            },
            "9th" | "9" => match self {
                ChordQuality::Minor | ChordQuality::Min7 | ChordQuality::Min9 => ChordQuality::Min9,
                ChordQuality::Dom7 | ChordQuality::Dom9 => ChordQuality::Dom9,
                _ => ChordQuality::Maj9,
            },
            _ => self,
        }
    }
}

pub fn classify_triad(intervals: &[i32]) -> ChordQuality {
    let norm: Vec<i32> = intervals.iter().map(|v| v.rem_euclid(12)).collect();
    match norm.as_slice() {
        [0, 4, 7] => ChordQuality::Major,
        [0, 3, 7] => ChordQuality::Minor,
        [0, 3, 6] => ChordQuality::Dim,
        [0, 4, 8] => ChordQuality::Aug,
        [0, 2, 7] => ChordQuality::Sus2,
        [0, 5, 7] => ChordQuality::Sus4,
        [0, 4, 7, _] => ChordQuality::Major,
        [0, 3, 7, _] => ChordQuality::Minor,
        _ => {
            if intervals.len() >= 2 && intervals[1].rem_euclid(12) == 3 {
                ChordQuality::Minor
            } else {
                ChordQuality::Major
            }
        }
    }
}

pub fn classify_seventh(intervals: &[i32]) -> ChordQuality {
    let norm: Vec<i32> = intervals.iter().map(|v| v.rem_euclid(12)).collect();
    match norm.as_slice() {
        [0, 4, 7, 11] => ChordQuality::Maj7,
        [0, 4, 7, 10] => ChordQuality::Dom7,
        [0, 3, 7, 10] => ChordQuality::Min7,
        [0, 3, 6, 10] => ChordQuality::HalfDim7,
        [0, 3, 6, 9] => ChordQuality::Dim7,
        [0, 4, 8, 10] => ChordQuality::Aug7,
        [0, 4, 8, 11] => ChordQuality::Aug7,
        _ => classify_triad(intervals),
    }
}

/// One parsed roman-numeral chord symbol (`I`, `vi`, `V7`, `bVII`, `ii°`, ...).
#[derive(Clone, Debug)]
pub struct RomanChord {
    pub degree: i32,
    pub accidental: i32,
    pub quality: Option<ChordQuality>,
    pub minor_case: bool,
    pub raw: String,
}

fn roman_numeral_value(roman_upper: &str) -> Option<i32> {
    match roman_upper {
        "I" => Some(1),
        "II" => Some(2),
        "III" => Some(3),
        "IV" => Some(4),
        "V" => Some(5),
        "VI" => Some(6),
        "VII" => Some(7),
        _ => None,
    }
}

fn parse_quality_suffix(s: &str, minor_case: bool) -> Result<Option<ChordQuality>, String> {
    let t = s.trim().to_ascii_lowercase().replace(' ', "");
    if t.is_empty() {
        return Ok(None);
    }
    let q = match t.as_str() {
        "m" | "min" | "minor" | "-" => ChordQuality::Minor,
        "dim" | "o" | "°" => ChordQuality::Dim,
        "aug" | "+" => ChordQuality::Aug,
        "sus" | "sus4" => ChordQuality::Sus4,
        "sus2" => ChordQuality::Sus2,
        "7" => {
            if minor_case {
                ChordQuality::Min7
            } else {
                ChordQuality::Dom7
            }
        }
        "maj7" | "ma7" | "m7" => {
            if t == "maj7" || t == "ma7" {
                ChordQuality::Maj7
            } else {
                ChordQuality::Min7
            }
        }
        "min7" => ChordQuality::Min7,
        "m7b5" | "min7b5" | "m7-5" | "ø" | "halfdim" | "hdim" => ChordQuality::HalfDim7,
        "dim7" | "o7" | "°7" => ChordQuality::Dim7,
        "add9" | "+9" => ChordQuality::Add9,
        "madd9" | "minadd9" | "m(add9)" => ChordQuality::MinAdd9,
        "6" | "maj6" => ChordQuality::Six,
        "m6" | "min6" => ChordQuality::Minor6,
        "9" => ChordQuality::Dom9,
        "maj9" | "ma9" => ChordQuality::Maj9,
        "m9" | "min9" => ChordQuality::Min9,
        other => {
            // A leading m followed by a known extension (m7, m9, m6, ...).
            if let Some(rest) = other.strip_prefix('m') {
                match rest {
                    "7" => return Ok(Some(ChordQuality::Min7)),
                    "9" => return Ok(Some(ChordQuality::Min9)),
                    "6" => return Ok(Some(ChordQuality::Minor6)),
                    "add9" => return Ok(Some(ChordQuality::MinAdd9)),
                    _ => {}
                }
            }
            return Err(format!("unknown chord quality suffix '{s}'"));
        }
    };
    Ok(Some(q))
}

/// Parse a roman-numeral chord symbol with optional accidentals and quality
/// suffix (`bVII`, `ii7`, `V7`, `ivsus4`, `viadd9`, ...).
pub fn parse_roman_chord(s: &str) -> Result<RomanChord, String> {
    let t = s.trim();
    if t.is_empty() {
        return Err("empty roman numeral".into());
    }
    let mut acc = 0i32;
    let mut rest = t;
    // Leading accidentals, allowing unicode flat/sharp.
    loop {
        let mut chars = rest.chars();
        let Some(c) = chars.next() else { break };
        match c {
            'b' | '♭' => {
                acc -= 1;
                rest = chars.as_str();
            }
            '#' | '♯' => {
                acc += 1;
                rest = chars.as_str();
            }
            _ => break,
        }
    }
    let mut roman = String::new();
    let mut suffix = String::new();
    let mut in_roman = true;
    let mut upper_count = 0usize;
    let mut lower_count = 0usize;
    for c in rest.chars() {
        if in_roman && matches!(c, 'I' | 'V' | 'i' | 'v') {
            roman.push(c);
            if c.is_ascii_uppercase() {
                upper_count += 1;
            } else {
                lower_count += 1;
            }
        } else {
            in_roman = false;
            suffix.push(c);
        }
    }
    if roman.is_empty() {
        return Err(format!("invalid roman numeral '{s}'"));
    }
    let degree = roman_numeral_value(&roman.to_ascii_uppercase())
        .ok_or_else(|| format!("invalid roman numeral '{s}' (use I..VII)"))?;
    let minor_case = lower_count > 0 && upper_count == 0;
    let quality = parse_quality_suffix(&suffix, minor_case)?;
    // Uppercase/lowercase suffix letters in output JSON.
    if !suffix.is_empty() && suffix.chars().any(|c| c.is_ascii_alphabetic()) {
        // Already handled by parse_quality_suffix (case-insensitive).
    }
    Ok(RomanChord {
        degree,
        accidental: acc,
        quality,
        minor_case,
        raw: t.to_string(),
    })
}

/// Parse either a roman numeral or numeric degree string.
pub fn parse_chord_symbol(s: &str) -> Result<RomanChord, String> {
    let t = s.trim();
    if t.is_empty() {
        return Err("empty chord symbol".into());
    }
    if let Ok((degree, acc)) = parse_degree_text(t) {
        return Ok(RomanChord {
            degree,
            accidental: acc,
            quality: None,
            minor_case: false,
            raw: t.to_string(),
        });
    }
    parse_roman_chord(t)
}

pub fn parse_chord_json(v: &crate::json::Json) -> Result<RomanChord, String> {
    if let Some(n) = v.as_i64() {
        if n == 0 {
            return Err("degree 0 is invalid (degrees are 1-based)".into());
        }
        return Ok(RomanChord {
            degree: n as i32,
            accidental: 0,
            quality: None,
            minor_case: false,
            raw: n.to_string(),
        });
    }
    if let Some(s) = v.as_str() {
        return parse_chord_symbol(s);
    }
    Err("chord must be a roman numeral string, degree integer, or object".into())
}

/// Resolve the concrete chord quality for a progression item.
pub fn resolve_chord_quality(
    scale: &ScaleInfo,
    roman: &RomanChord,
    voicing: Option<&str>,
) -> Result<ChordQuality, String> {
    if let Some(q) = roman.quality {
        if let Some(v) = voicing {
            // Explicit suffix controls extensions, but a requested voicing can
            // still strip e.g. 7th down to a triad.
            if matches!(v, "triad" | "auto" | "") {
                return Ok(q.with_voicing("triad"));
            }
        }
        return Ok(q);
    }
    let v = voicing.unwrap_or("triad");
    let diatonic_triad = scale.diatonic_triad(roman.degree);
    let diatonic_seventh = scale.diatonic_seventh(roman.degree);
    // Roman case carries chord quality: lowercase = minor-ish, uppercase =
    // major-ish. When it matches the scale's diatonic chord, extensions stay
    // diatonic; a mismatched case (e.g. 'i' in a major scale) borrows a
    // parallel-quality chord.
    let case_matches = if roman.minor_case {
        diatonic_triad.is_minorish()
    } else {
        !diatonic_triad.is_minorish()
    };
    let diatonic_ok = roman.accidental == 0 && case_matches;
    let base = if roman.accidental != 0 || !case_matches {
        if roman.minor_case {
            ChordQuality::Minor
        } else {
            ChordQuality::Major
        }
    } else {
        diatonic_triad
    };
    match v {
        "sus" | "sus4" => Ok(ChordQuality::Sus4),
        "sus2" => Ok(ChordQuality::Sus2),
        "7th" | "seventh" | "7" => {
            if diatonic_ok {
                Ok(diatonic_seventh)
            } else {
                Ok(base.with_voicing("7th"))
            }
        }
        "add9" => Ok(base.with_voicing("add9")),
        "9th" | "9" => {
            if diatonic_ok {
                Ok(diatonic_seventh.with_voicing("9th"))
            } else {
                Ok(base.with_voicing("9th"))
            }
        }
        _ => Ok(base),
    }
}

/// Roman numeral label for a diatonic chord on `degree` in `scale`.
pub fn diatonic_roman_label(scale: &ScaleInfo, degree: i32, seventh: bool) -> String {
    let base_deg = (degree - 1).rem_euclid(7) + 1;
    let label = ["I", "II", "III", "IV", "V", "VI", "VII"][(base_deg - 1) as usize];
    let q = if seventh {
        scale.diatonic_seventh(degree)
    } else {
        scale.diatonic_triad(degree)
    };
    let mut out = if q.is_minorish()
        || matches!(
            q,
            ChordQuality::Dim | ChordQuality::Dim7 | ChordQuality::HalfDim7
        ) {
        label.to_ascii_lowercase()
    } else {
        label.to_string()
    };
    match q {
        ChordQuality::Dim | ChordQuality::Dim7 => out.push('°'),
        ChordQuality::Aug | ChordQuality::Aug7 => out.push('+'),
        ChordQuality::Dom7 => out.push('7'),
        ChordQuality::Maj7 => out.push_str("maj7"),
        ChordQuality::Min7 => out.push('7'),
        ChordQuality::HalfDim7 => out.push('7'),
        _ => {}
    }
    out
}

/// Common progressions using degree numbers (1-based) that are always valid
/// for any scale length.
pub fn common_progression_degrees(scale: &ScaleInfo) -> Vec<Vec<i32>> {
    let n = scale.intervals.len().max(1) as i32;
    let (major_like, minor_like) = if n >= 7 {
        let third = scale.intervals.get(2).copied().unwrap_or(3).rem_euclid(12);
        let sixth = scale.intervals.get(5).copied().unwrap_or(9).rem_euclid(12);
        (third == 4 && sixth == 9, third == 3)
    } else {
        (false, true)
    };
    if major_like {
        vec![
            vec![1, 4, 5, 1],
            vec![1, 6, 4, 5],
            vec![2, 5, 1, 1],
            vec![1, 5, 6, 4],
            vec![6, 4, 1, 5],
        ]
    } else if minor_like {
        vec![
            vec![1, 4, 5, 1],
            vec![1, 6, 3, 7],
            vec![1, 7, 6, 7],
            vec![1, 4, 7, 3],
            vec![2, 5, 1, 1],
        ]
    } else {
        vec![vec![1, 2, 3, 1], vec![1, 3, 2, 1], vec![1, 2, 1, 1]]
    }
}

pub fn common_progressions_roman(scale: &ScaleInfo) -> Vec<Vec<String>> {
    common_progression_degrees(scale)
        .into_iter()
        .map(|prog| {
            prog.into_iter()
                .map(|deg| diatonic_roman_label(scale, deg, false))
                .collect()
        })
        .collect()
}

pub fn note_name_of(note: u8) -> String {
    crate::model::note_to_string(note)
}

/// Build chord note bytes from a root note and quality, applying the requested
/// inversion. Returns notes in ascending pitch order.
pub fn build_chord_notes(root_note: u8, quality: ChordQuality) -> Result<Vec<u8>, String> {
    let mut notes = Vec::with_capacity(quality.intervals().len());
    for &iv in quality.intervals() {
        let n = root_note as i32 + iv;
        if !(1..=96).contains(&n) {
            return Err(format!(
                "chord notes exceed C-0..B-7 (root {} + {} semitones)",
                note_to_string(root_note),
                iv
            ));
        }
        notes.push(n as u8);
    }
    Ok(notes)
}

fn inversion_notes(base: &[u8], inversion: i32) -> Vec<i32> {
    if base.is_empty() {
        return Vec::new();
    }
    let n = base.len() as i32;
    let inv = inversion.rem_euclid(n);
    let mut out = Vec::with_capacity(base.len());
    for (i, &note) in base.iter().enumerate() {
        let up = if (i as i32) < inv { 12 } else { 0 };
        out.push(note as i32 + up);
    }
    out
}

/// Fit a voicing into `[low, high]` by shifting the whole voicing in octaves;
/// returns None when no octave shift works.
fn fit_voicing(mut notes: Vec<i32>, low: u8, high: u8) -> Option<Vec<u8>> {
    if notes.is_empty() {
        return None;
    }
    // Shift down while the top exceeds `high`, then up while the bottom is
    // below `low` (or the reverse when the chord starts out too low).
    while notes.iter().copied().max().unwrap_or(0) > high as i32 {
        for n in &mut notes {
            *n -= 12;
        }
    }
    while notes.iter().copied().min().unwrap_or(0) < low as i32 {
        for n in &mut notes {
            *n += 12;
        }
    }
    if notes.iter().all(|&n| n >= low as i32 && n <= high as i32) {
        Some(notes.into_iter().map(|n| n as u8).collect())
    } else {
        None
    }
}

/// Voiced chord for a progression item, optionally smoothing voice leading
/// toward `previous` within `[low, high]`.
#[allow(clippy::too_many_arguments)]
pub fn voice_chord(
    scale: &ScaleInfo,
    roman: &RomanChord,
    quality: ChordQuality,
    base_octave: i32,
    inversion: i32,
    previous: &[u8],
    low: u8,
    high: u8,
    voice_leading: bool,
) -> Result<Vec<u8>, String> {
    let root_note = scale.note_for_degree(roman.degree, base_octave)? as i32 + roman.accidental;
    if !(1..=96).contains(&root_note) {
        return Err(format!(
            "chord root {} is outside the tracker note range",
            roman.raw
        ));
    }
    let base = build_chord_notes(root_note as u8, quality)?;
    if !voice_leading {
        let notes = inversion_notes(&base, inversion);
        if let Some(fitted) = fit_voicing(notes, low, high) {
            return Ok(fitted);
        }
        return Err(format!(
            "chord {} voicing does not fit in {}..{}",
            roman.raw,
            note_to_string(low),
            note_to_string(high)
        ));
    }
    // Voice-leading search: allow each chord tone to be placed in any octave
    // inside [low, high], then minimize total motion from the previous chord.
    // This covers close-position inversions and open/drop voicings that fixed
    // rigid inversion tables miss (e.g. C-E-G -> C-F-A).
    let intervals = quality.intervals();
    let n = intervals.len();
    if n == 0 {
        return Err(format!("chord {} has no notes", roman.raw));
    }
    let root_pc = root_note.rem_euclid(12);
    let mut options: Vec<Vec<i32>> = Vec::with_capacity(n);
    for &iv in intervals {
        let first_pc = (root_pc + iv).rem_euclid(12);
        let mut opts = Vec::new();
        let mut candidate = first_pc + 1; // note byte = 1 + semitone
                                          // Jump to the first note byte >= low with this pitch class.
        while candidate < low as i32 {
            candidate += 12;
        }
        while candidate <= high as i32 {
            if (1..=96).contains(&candidate) {
                opts.push(candidate);
            }
            candidate += 12;
        }
        if opts.is_empty() {
            return Err(format!(
                "chord {} note {} does not fit in {}..{}",
                roman.raw,
                iv,
                note_to_string(low),
                note_to_string(high)
            ));
        }
        options.push(opts);
    }
    let target_center = (low as i32 + high as i32) / 2;
    let mut sorted_prev = previous.to_vec();
    sorted_prev.sort_unstable();
    let mut best: Option<(i64, Vec<u8>)> = None;
    let mut current = vec![0i32; n];
    fn search_voicings(
        idx: usize,
        current: &mut [i32],
        options: &[Vec<i32>],
        root_note: i32,
        intervals: &[i32],
        target_center: i32,
        previous: &[u8],
        best: &mut Option<(i64, Vec<u8>)>,
    ) {
        if idx == options.len() {
            let mut notes: Vec<u8> = current.iter().map(|&v| v as u8).collect();
            notes.sort_unstable();
            notes.dedup();
            if notes.len() != options.len() {
                return; // two chord tones collapsed onto the same pitch
            }
            // Keep voicings reasonably compact (within three octaves).
            let span = *notes.last().unwrap() as i32 - *notes.first().unwrap() as i32;
            if span > 36 {
                return;
            }
            let mut cost: i64 = 0;
            let center: i32 = notes.iter().map(|&x| x as i32).sum::<i32>() / notes.len() as i32;
            if previous.is_empty() {
                cost += (center - target_center).abs() as i64 * 6;
                cost += span as i64 * 2;
                // Prefer close-position ordering (small gaps between voices).
                for pair in notes.windows(2) {
                    cost += (pair[1] as i64 - pair[0] as i64).max(0);
                }
            } else {
                let m = notes.len().min(previous.len());
                let mut motion = 0i64;
                for i in 0..m {
                    motion += (notes[i] as i64 - previous[i] as i64).abs();
                }
                cost += motion * 4;
                cost += (center - target_center).abs() as i64;
                cost += span as i64;
            }
            if best.as_ref().is_none_or(|(c, _)| cost < *c) {
                *best = Some((cost, notes));
            }
            return;
        }
        let _ = (root_note, intervals);
        for &pitch in &options[idx] {
            current[idx] = pitch;
            // Simple span pruning: a partial voicing already spread > 36 fails.
            let min = current[..=idx].iter().min().copied().unwrap_or(0);
            let max = current[..=idx].iter().max().copied().unwrap_or(0);
            if max - min > 36 {
                continue;
            }
            search_voicings(
                idx + 1,
                current,
                options,
                root_note,
                intervals,
                target_center,
                previous,
                best,
            );
        }
    }
    search_voicings(
        0,
        &mut current,
        &options,
        root_note,
        intervals,
        target_center,
        &sorted_prev,
        &mut best,
    );
    best.map(|(_, notes)| notes).ok_or_else(|| {
        format!(
            "chord {} does not fit in {}..{}",
            roman.raw,
            note_to_string(low),
            note_to_string(high)
        )
    })
}

/// Small deterministic PRNG (xorshift32) shared by generator tools.
#[derive(Clone, Copy, Debug)]
pub struct SeededRng {
    state: u32,
}

impl SeededRng {
    pub fn new(seed: u64) -> Self {
        let mut s = (seed as u32) ^ 0x9E37_79B9;
        if s == 0 {
            s = 0x1234_5678;
        }
        Self { state: s }
    }

    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        x
    }

    /// Uniform float in [0, 1).
    pub fn next_f32(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / 16_777_216.0
    }

    pub fn chance(&mut self, probability: f32) -> bool {
        probability > 0.0 && self.next_f32() < probability
    }

    pub fn range_i32(&mut self, lo: i32, hi: i32) -> i32 {
        if hi <= lo {
            lo
        } else {
            lo + (self.next_u32() % (hi - lo + 1) as u32) as i32
        }
    }

    pub fn index(&mut self, len: usize) -> usize {
        if len == 0 {
            0
        } else {
            (self.next_u32() as usize) % len
        }
    }
}

/// Invert a note diatonically around `pivot` (in scale-degree space).
pub fn invert_note_diatonic(
    note: u8,
    pivot: u8,
    scale: &ScaleInfo,
    low: u8,
    high: u8,
) -> Option<u8> {
    let n_idx = note_degree_index(note, scale.root, &scale.intervals)?;
    let p_idx = note_degree_index(pivot, scale.root, &scale.intervals)?;
    let target = 2 * p_idx - n_idx;
    note_from_degree_index(target, scale.root, &scale.intervals, low, high)
}

/// Clamp/move `note` so it is within `max_leap` semitones of `prev` while
/// staying on a scale tone inside `[low, high]`.
pub fn limit_leap(prev: u8, target: u8, scale: &ScaleInfo, low: u8, high: u8, max_leap: i32) -> u8 {
    if max_leap <= 0 || (target as i32 - prev as i32).abs() <= max_leap {
        return target;
    }
    let dir = if target > prev { 1 } else { -1 };
    let mut best = prev;
    let mut best_dist = (target as i32 - prev as i32).abs();
    for n in low..=high {
        if !crate::model::note_in_scale_mask(n, scale.root, scale.mask) {
            continue;
        }
        let d = n as i32 - prev as i32;
        if d * dir <= 0 || d.abs() > max_leap {
            continue;
        }
        let dist = (target as i32 - n as i32).abs();
        if dist < best_dist {
            best_dist = dist;
            best = n;
        }
    }
    best
}

/// Transpose a note by diatonic steps within `[low, high]`.
pub fn transpose_note_diatonic(
    note: u8,
    steps: i32,
    scale: &ScaleInfo,
    low: u8,
    high: u8,
) -> Option<u8> {
    if steps == 0 {
        return (note >= low && note <= high).then_some(note);
    }
    let idx = note_degree_index(note, scale.root, &scale.intervals)?;
    let target = idx + steps;
    if let Some(n) = note_from_degree_index(target, scale.root, &scale.intervals, low, high) {
        return Some(n);
    }
    // Clamp to the nearest in-range scale note in the requested direction.
    let dir = steps.signum();
    let mut best = None;
    for n in low..=high {
        if !crate::model::note_in_scale_mask(n, scale.root, scale.mask) {
            continue;
        }
        if let Some(i) = note_degree_index(n, scale.root, &scale.intervals) {
            if (dir > 0 && i >= target) || (dir < 0 && i <= target) {
                best = Some(n);
                break;
            }
        }
    }
    best.or_else(|| (note >= low && note <= high).then_some(note))
}

/// All scale notes in `[low, high]`, ascending.
pub fn register_notes(scale: &ScaleInfo, low: u8, high: u8) -> Vec<u8> {
    scale_notes_in_range(scale.root, &scale.intervals, low, high)
}

/// Note name with octave for a byte, using LoomTrak's `C-4` notation.
pub fn note_with_octave(note: u8) -> String {
    crate::model::note_to_string(note)
}

/// Pitch-class name (`C`, `C#`, ...).
pub fn pc_name(pc: u8) -> &'static str {
    JAM_ROOT_NAMES[(pc % 12) as usize]
}

/// Diatonic scale notes for the default two-octave display range.
pub fn scale_display_notes(scale: &ScaleInfo, start_octave: i32) -> Vec<(i32, i32, u8, String)> {
    let n = scale.intervals.len() as i32;
    let count = n * 2 + 1;
    let mut out = Vec::with_capacity(count.max(0) as usize);
    for degree in 1..=count {
        if let Ok(note) = scale.note_for_degree(degree, start_octave) {
            out.push((
                degree,
                scale.degree_semitone(degree),
                note,
                note_to_string(note),
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c_major() -> ScaleInfo {
        ScaleInfo {
            root: 0,
            idx: 2,
            name: "MAJOR".into(),
            intervals: vec![0, 2, 4, 5, 7, 9, 11],
            mask: mask_from_intervals(&[0, 2, 4, 5, 7, 9, 11]),
            custom: false,
        }
    }

    #[test]
    fn degrees_roundtrip_and_roman_chords() {
        let s = c_major();
        assert_eq!(note_to_string(s.note_for_degree(1, 4).unwrap()), "C-4");
        assert_eq!(note_to_string(s.note_for_degree(5, 4).unwrap()), "G-4");
        assert_eq!(note_to_string(s.note_for_degree(8, 4).unwrap()), "C-5");
        assert_eq!(
            note_degree_index(parse_note_b("G-4"), 0, &s.intervals),
            Some(32)
        );
        assert_eq!(
            note_from_degree_index(32, 0, &s.intervals, 1, 96),
            Some(parse_note_b("G-4"))
        );
        assert_eq!(s.diatonic_triad(1), ChordQuality::Major);
        assert_eq!(s.diatonic_triad(2), ChordQuality::Minor);
        assert_eq!(s.diatonic_triad(7), ChordQuality::Dim);
        assert_eq!(s.diatonic_seventh(5), ChordQuality::Dom7);
        assert_eq!(s.diatonic_seventh(2), ChordQuality::Min7);
        assert_eq!(parse_roman_chord("bVII").unwrap().accidental, -1);
        let v7 = parse_roman_chord("V7").unwrap();
        assert_eq!(v7.degree, 5);
        assert_eq!(v7.quality, Some(ChordQuality::Dom7));
        assert!(parse_roman_chord("ii").unwrap().minor_case);
        assert_eq!(parse_degree_text("b3").unwrap(), (3, -1));
    }

    fn parse_note_b(s: &str) -> u8 {
        crate::agent_api::parse_note_name(s).unwrap()
    }

    #[test]
    fn voice_leading_stays_in_range_and_moves_smoothly() {
        let s = c_major();
        let i = parse_roman_chord("I").unwrap();
        let iv = parse_roman_chord("IV").unwrap();
        let first = voice_chord(&s, &i, ChordQuality::Major, 4, 0, &[], 36, 84, false).unwrap();
        let second = voice_chord(&s, &iv, ChordQuality::Major, 4, 0, &first, 36, 84, true).unwrap();
        assert_eq!(first.len(), 3);
        assert_eq!(second.len(), 3);
        for &n in first.iter().chain(second.iter()) {
            assert!((36..=84).contains(&n));
        }
        let motion: i32 = first
            .iter()
            .zip(second.iter())
            .map(|(&a, &b)| (a as i32 - b as i32).abs())
            .sum();
        assert!(motion <= 12, "voice leading should stay close: {motion}");
    }
}
