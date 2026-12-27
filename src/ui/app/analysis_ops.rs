//! UI workflows for MIDI export (song / pattern / selection) and the
//! in-app deterministic mix & arrangement analysis report.

use super::*;

use minifb::Key;

use crate::json::Json;
use crate::midi_export::{export_midi, MidiExportOptions, MidiExportScope};
use crate::mix_analysis::{self, AnalysisOpts, BANDS};

pub const MIX_ANALYSIS_TABS: [&str; 6] =
    ["MIX", "SPECTRUM", "MASKING", "CLIPPING", "STEMS", "ARRANGE"];
const MIX_ANALYSIS_TITLES: [&str; 6] = [
    "levels, loudness, stereo, clipping & feedback",
    "10 bands, third-octave bands & peaks",
    "channel stems & pairwise masking",
    "clip events, limiter hits & raw overload",
    "master vs stem sum vs pre-master",
    "per-order energy, activity & structure",
];
const MIX_ANALYSIS_SECONDS: [f64; 6] = [6.0, 4.0, 1.5, 4.0, 1.5, 15.0];
const REPORT_WIDTH: usize = 84;

impl App {
    // ---- MIDI export -----------------------------------------------------

    pub fn open_midi_export(&mut self) {
        let mut state = self.midi_export.clone();
        state.message.clear();
        self.dialog = Some(Dialog::MidiExport(state));
        self.set_status("Export MIDI: choose Song, Pattern or Selection, then Enter");
    }

    pub fn midi_export_set_scope(&mut self, idx: usize) {
        if let Some(Dialog::MidiExport(st)) = self.dialog.as_mut() {
            st.scope = MidiExportScopeUi::from_index(idx);
            st.message.clear();
        }
    }

    pub fn midi_export_toggle_channel(&mut self) {
        if let Some(Dialog::MidiExport(st)) = self.dialog.as_mut() {
            if st.scope == MidiExportScopeUi::Selection {
                return;
            }
            st.current_channel_only = !st.current_channel_only;
            st.message.clear();
        }
    }

    pub fn midi_export_confirm(&mut self) {
        if let Some(problem) = self.midi_export_problem() {
            if let Some(Dialog::MidiExport(st)) = self.dialog.as_mut() {
                st.message = problem;
            }
            return;
        }
        let Some(Dialog::MidiExport(st)) = self.dialog.as_ref() else {
            return;
        };
        let mut stored = st.clone();
        stored.message.clear();
        self.midi_export = stored;
        self.dialog = None;
        self.open_file_browser(FileMode::ExportMidi);
    }

    pub fn midi_export_cancel(&mut self) {
        self.dialog = None;
        self.set_status("MIDI export cancelled");
    }

    /// Explain why the chosen MIDI scope cannot export right now.
    fn midi_export_problem(&self) -> Option<String> {
        let state = match self.dialog.as_ref() {
            Some(Dialog::MidiExport(st)) => st.clone(),
            _ => self.midi_export.clone(),
        };
        if state.scope == MidiExportScopeUi::Selection {
            let eng = self.lock();
            let pat_idx = self.current_pattern_index(&eng.module);
            let rows = eng.module.pattern_at(pat_idx).map(|p| p.rows).unwrap_or(0);
            let Some(sel) = self.pattern_sel else {
                return Some(
                    "No Pattern block selection - close this dialog, select rows/channels with Shift+Arrows in Pattern, then reopen Export MIDI.".into(),
                );
            };
            let (r0, r1, c0, c1) = sel.bounds();
            if r0 >= rows || r1 >= rows || c0 >= eng.module.channels || c1 >= eng.module.channels {
                return Some("The Pattern selection is outside the current pattern".into());
            }
        }
        None
    }

    pub(super) fn default_midi_export_name(&self) -> String {
        let name = self.module_display_name();
        let full = Self::sanitize_filename(&name, "song", ".mid");
        let stem = full.strip_suffix(".mid").unwrap_or("song");
        match self.midi_export.scope {
            MidiExportScopeUi::Song => full,
            MidiExportScopeUi::Pattern => {
                let pat = {
                    let eng = self.lock();
                    self.current_pattern_index(&eng.module)
                };
                format!("{stem}_P{pat:02X}.mid")
            }
            MidiExportScopeUi::Selection => format!("{stem}_SEL.mid"),
        }
    }

    /// Write a MIDI file for the chosen scope. Returns a user-facing error on
    /// failure; on success updates the status bar (or shows warnings).
    pub fn perform_midi_export(&mut self, path: PathBuf) -> Result<(), String> {
        let (module, pat_idx, cursor_ch, sel_bounds) = {
            let eng = self.lock();
            let pat_idx = self.current_pattern_index(&eng.module);
            let ch_count = eng.module.channels.max(1);
            (
                eng.module.clone(),
                pat_idx,
                self.cursor_channel.min(ch_count - 1),
                self.pattern_sel.map(|s| s.bounds()),
            )
        };
        let settings = self.midi_export.clone();
        let scope = match settings.scope {
            MidiExportScopeUi::Song => MidiExportScope::Song,
            MidiExportScopeUi::Pattern => MidiExportScope::Pattern { pattern: pat_idx },
            MidiExportScopeUi::Selection => {
                let Some((r0, r1, c0, c1)) = sel_bounds else {
                    return Err("No Pattern block selection - select rows/channels first".into());
                };
                let rows = module.pattern_at(pat_idx).map(|p| p.rows).unwrap_or(0);
                if r0 >= rows || r1 >= rows {
                    return Err("The Pattern selection rows are outside the current pattern".into());
                }
                let channels: Vec<usize> = (c0..=c1)
                    .filter(|&c| c < module.channels.min(MAX_CHANNELS))
                    .collect();
                if channels.is_empty() {
                    return Err("The Pattern selection contains no valid channels".into());
                }
                MidiExportScope::Selection {
                    pattern: pat_idx,
                    row_start: r0,
                    row_end: r1 + 1,
                    channels,
                }
            }
        };
        let channels = match settings.scope {
            MidiExportScopeUi::Selection => None,
            _ if settings.current_channel_only => Some(vec![cursor_ch]),
            _ => None,
        };
        let res = export_midi(
            &module,
            &MidiExportOptions {
                channels,
                bpm: None,
                scope,
            },
        )?;
        crate::write_file_atomic(&path, &res.bytes)
            .map_err(|e| format!("Cannot write MIDI file: {e}"))?;
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                self.last_dir = parent.to_path_buf();
            }
        }
        let summary = format!(
            "Exported MIDI ({}): {} - {} track(s), {} note(s), {:.1} s",
            res.scope_label,
            path.display(),
            res.tracks.len(),
            res.notes,
            res.duration_s
        );
        if res.warnings.is_empty() {
            self.set_status(summary);
        } else {
            let mut lines = vec![summary, String::new()];
            for w in &res.warnings {
                lines.extend(wrap_text(&format!("- {w}"), 62));
            }
            self.dialog = Some(Dialog::Message {
                title: "MIDI exported with changes".into(),
                lines,
                error: false,
            });
        }
        Ok(())
    }

    pub(crate) fn handle_midi_export_key(&mut self, key: Key, _shift: bool, _ctrl: bool) {
        if !matches!(self.dialog, Some(Dialog::MidiExport(_))) {
            return;
        }
        match key {
            Key::Escape => self.midi_export_cancel(),
            Key::Enter | Key::Space => self.midi_export_confirm(),
            Key::Left | Key::Up => {
                let cur = match self.dialog.as_ref() {
                    Some(Dialog::MidiExport(st)) => st.scope.index(),
                    _ => return,
                };
                self.midi_export_set_scope((cur + 2) % 3);
            }
            Key::Right | Key::Down => {
                let cur = match self.dialog.as_ref() {
                    Some(Dialog::MidiExport(st)) => st.scope.index(),
                    _ => return,
                };
                self.midi_export_set_scope((cur + 1) % 3);
            }
            Key::S => self.midi_export_set_scope(0),
            Key::P => self.midi_export_set_scope(1),
            Key::L => self.midi_export_set_scope(2),
            Key::C => self.midi_export_toggle_channel(),
            _ => {}
        }
    }

    // ---- Mix / arrangement analysis report --------------------------------

    pub fn open_mix_analysis(&mut self) {
        self.dialog = Some(Dialog::MixAnalysis(MixAnalysisState {
            tab: 0,
            scroll: 0,
            title: String::new(),
            lines: Vec::new(),
        }));
        self.mix_analysis_compute(0);
        self.set_status(
            "Mix analysis: Left/Right or 1-6 tabs, Up/Down scroll, R refresh, Esc close",
        );
    }

    pub fn mix_analysis_select_tab(&mut self, idx: usize) {
        let tab = idx.min(MIX_ANALYSIS_TABS.len() - 1);
        if let Some(Dialog::MixAnalysis(st)) = self.dialog.as_mut() {
            st.tab = tab;
            st.scroll = 0;
        }
        self.mix_analysis_compute(tab);
    }

    pub fn mix_analysis_refresh(&mut self) {
        let tab = match self.dialog.as_ref() {
            Some(Dialog::MixAnalysis(st)) => st.tab.min(MIX_ANALYSIS_TABS.len() - 1),
            _ => return,
        };
        self.mix_analysis_compute(tab);
    }

    pub fn mix_analysis_close(&mut self) {
        self.dialog = None;
        self.set_status("Mix analysis closed");
    }

    fn mix_analysis_compute(&mut self, tab: usize) {
        let (module, mix, limiter_enabled, limiter_ceiling_db) = {
            let eng = self.lock();
            (
                eng.module.clone(),
                eng.mix_snapshot(),
                eng.limiter_enabled(),
                eng.limiter_ceiling_db() as f64,
            )
        };
        let opts = AnalysisOpts {
            rate: 44_100,
            seconds: MIX_ANALYSIS_SECONDS[tab.min(MIX_ANALYSIS_SECONDS.len() - 1)],
            start_order: 0,
            limiter_enabled,
            limiter_ceiling_db,
        };
        let result = match tab {
            0 => mix_analysis::analyze_mix(&module, &mix, opts),
            1 => mix_analysis::analyze_spectrum(&module, &mix, opts),
            2 => mix_analysis::analyze_masking(&module, &mix, opts),
            3 => mix_analysis::analyze_clipping(&module, &mix, opts),
            4 => mix_analysis::compare_stems(&module, &mix, opts),
            _ => mix_analysis::analyze_arrangement(&module, &mix, opts),
        };
        let (title, lines) = match result {
            Ok(report) => {
                let mut lines = format_analysis_report(tab, &report);
                if lines.is_empty() {
                    lines.push("No data".into());
                }
                (
                    format!("{} - {}", MIX_ANALYSIS_TABS[tab], MIX_ANALYSIS_TITLES[tab]),
                    lines,
                )
            }
            Err(e) => (
                format!("{} - analysis failed", MIX_ANALYSIS_TABS[tab]),
                vec![format!("Error: {e}")],
            ),
        };
        if let Some(Dialog::MixAnalysis(st)) = self.dialog.as_mut() {
            st.title = title;
            st.lines = lines;
            st.scroll = 0;
        }
    }

    pub(crate) fn handle_mix_analysis_key(&mut self, key: Key, _shift: bool, _ctrl: bool) {
        let Some(Dialog::MixAnalysis(st)) = self.dialog.as_ref() else {
            return;
        };
        let total = st.lines.len();
        let visible = analysis_visible_lines();
        let max_scroll = total.saturating_sub(visible);
        let cur_tab = st.tab;
        match key {
            Key::Escape | Key::Enter => self.mix_analysis_close(),
            Key::R => self.mix_analysis_refresh(),
            Key::Left => {
                self.mix_analysis_select_tab(
                    (cur_tab + MIX_ANALYSIS_TABS.len() - 1) % MIX_ANALYSIS_TABS.len(),
                );
            }
            Key::Right | Key::Tab => {
                self.mix_analysis_select_tab((cur_tab + 1) % MIX_ANALYSIS_TABS.len());
            }
            Key::Key1 => self.mix_analysis_select_tab(0),
            Key::Key2 => self.mix_analysis_select_tab(1),
            Key::Key3 => self.mix_analysis_select_tab(2),
            Key::Key4 => self.mix_analysis_select_tab(3),
            Key::Key5 => self.mix_analysis_select_tab(4),
            Key::Key6 => self.mix_analysis_select_tab(5),
            Key::Up => {
                if let Some(Dialog::MixAnalysis(st)) = self.dialog.as_mut() {
                    st.scroll = st.scroll.saturating_sub(1).min(max_scroll);
                }
            }
            Key::Down => {
                if let Some(Dialog::MixAnalysis(st)) = self.dialog.as_mut() {
                    st.scroll = (st.scroll + 1).min(max_scroll);
                }
            }
            Key::PageUp => {
                if let Some(Dialog::MixAnalysis(st)) = self.dialog.as_mut() {
                    st.scroll = st.scroll.saturating_sub(visible).min(max_scroll);
                }
            }
            Key::PageDown => {
                if let Some(Dialog::MixAnalysis(st)) = self.dialog.as_mut() {
                    st.scroll = (st.scroll + visible).min(max_scroll);
                }
            }
            Key::Home => {
                if let Some(Dialog::MixAnalysis(st)) = self.dialog.as_mut() {
                    st.scroll = 0;
                }
            }
            Key::End => {
                if let Some(Dialog::MixAnalysis(st)) = self.dialog.as_mut() {
                    st.scroll = max_scroll;
                }
            }
            _ => {}
        }
    }
}

/// Number of report text lines visible in the Mix Analysis modal.
pub fn analysis_visible_lines() -> usize {
    32
}

// ---------------------------------------------------------------------------
// Report formatting
// ---------------------------------------------------------------------------

fn jf(j: &Json, key: &str) -> f64 {
    j.get(key).and_then(Json::as_f64).unwrap_or(0.0)
}

fn ji(j: &Json, key: &str) -> i64 {
    j.get(key).and_then(Json::as_i64).unwrap_or(0)
}

fn jb(j: &Json, key: &str) -> bool {
    j.get(key).and_then(Json::as_bool).unwrap_or(false)
}

fn js(j: &Json, key: &str) -> String {
    j.get(key).and_then(Json::as_str).unwrap_or("").to_string()
}

fn push_wrapped(lines: &mut Vec<String>, prefix: &str, body: &str, width: usize) {
    let pad = " ".repeat(prefix.chars().count());
    let wrap_w = width.saturating_sub(prefix.chars().count()).max(12);
    for (i, part) in wrap_text(body, wrap_w).into_iter().enumerate() {
        if i == 0 {
            lines.push(format!("{prefix}{part}"));
        } else {
            lines.push(format!("{pad}{part}"));
        }
    }
}

fn push_feedback(lines: &mut Vec<String>, report: &Json, width: usize) {
    let Some(items) = report.get("feedback").and_then(Json::as_array) else {
        return;
    };
    lines.push(String::new());
    lines.push(format!("FEEDBACK ({})", items.len()));
    for item in items {
        let sev = js(item, "severity");
        let code = js(item, "code");
        let msg = js(item, "message");
        let marker = match sev.as_str() {
            "critical" => "!!",
            "warn" => " !",
            _ => " >",
        };
        push_wrapped(lines, &format!("{marker} [{sev}] {code}: "), &msg, width);
        if let Some(sug) = item.get("suggestion").and_then(Json::as_str) {
            push_wrapped(lines, "     -> ", sug, width);
        }
    }
}

fn push_band_percent(lines: &mut Vec<String>, report: &Json, width: usize) {
    let Some(bp) = report.get("bands_pct") else {
        return;
    };
    let parts: Vec<String> = BANDS
        .iter()
        .map(|(name, _, _)| format!("{} {:.0}%", name, jf(bp, name)))
        .collect();
    push_wrapped(lines, "Bands %  ", &parts.join(" | "), width);
}

fn push_events(lines: &mut Vec<String>, title: &str, events: &[Json], width: usize) {
    if events.is_empty() {
        return;
    }
    lines.push(format!("{title} ({}):", events.len()));
    for (i, ev) in events.iter().take(12).enumerate() {
        let line = format!(
            "  #{:02} {}s +{:.1}ms peak {:.1} dBFS {} ({} samples)",
            i + 1,
            jf(ev, "start_s"),
            jf(ev, "duration_ms").max(jf(ev, "end_s") * 1000.0 - jf(ev, "start_s") * 1000.0),
            jf(ev, "peak_db"),
            js(ev, "channels"),
            ji(ev, "samples"),
        );
        let _ = width;
        lines.push(line);
    }
    if events.len() > 12 {
        lines.push(format!("  ... {} more event(s)", events.len() - 12));
    }
}

/// Convert an analysis JSON report into compact display lines.
pub fn format_analysis_report(tab: usize, report: &Json) -> Vec<String> {
    let width = REPORT_WIDTH;
    let mut lines = Vec::new();
    match tab {
        0 => {
            lines.push(format!(
                "Render: {} Hz  {:.2} s  {} frames{}",
                ji(report, "rate"),
                jf(report, "duration_s"),
                ji(report, "frames"),
                if jb(report, "truncated") {
                    "  (window truncated)"
                } else {
                    ""
                }
            ));
            lines.push(format!(
                "Loudness: {:.1} LUFS integrated  |  momentary max {:.1}  |  short-term max {:.1}",
                jf(report, "lufs_integrated"),
                jf(report, "lufs_momentary_max"),
                jf(report, "lufs_short_term_max")
            ));
            lines.push(format!(
                "Peak {:.2} dBFS  |  True peak {:.2} dBTP  |  RMS {:.2} dB  |  Crest {:.2} dB",
                jf(report, "peak_db"),
                jf(report, "true_peak_db"),
                jf(report, "rms_db"),
                jf(report, "crest_factor_db")
            ));
            lines.push(format!(
                "Stereo: corr {:+.2}  width {:.2}  balance {:+.1} dB  |  DC {:+.4}",
                jf(report, "stereo_correlation"),
                jf(report, "stereo_width"),
                jf(report, "lr_balance_db"),
                jf(report, "dc_offset")
            ));
            if let Some(clip) = report.get("clipping") {
                lines.push(format!(
                    "Clipping: output clips {}  |  limiter {} ceiling {:.2} dBFS  hits {} ({:.2}%)  |  raw over {} frames",
                    ji(clip, "output_clip_samples"),
                    if jb(clip, "limiter_enabled") { "ON" } else { "OFF" },
                    jf(clip, "limiter_ceiling_db"),
                    ji(clip, "limiter_hits"),
                    jf(clip, "limiter_active_pct"),
                    ji(clip, "raw_over_frames")
                ));
            }
            lines.push(format!(
                "Spectrum: dominant {}  centroid {:.0} Hz  rolloff85 {:.0} Hz  flatness {:.2}",
                js(report, "dominant_band"),
                jf(report, "spectral_centroid_hz"),
                jf(report, "spectral_rolloff85_hz"),
                jf(report, "spectral_flatness")
            ));
            push_band_percent(&mut lines, report, width);
            let active: Vec<String> = report
                .get("active_channels")
                .and_then(Json::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Json::as_i64)
                        .map(|c| format!("{:02X}", c + 1))
                        .collect()
                })
                .unwrap_or_default();
            lines.push(format!(
                "Active channels: {}",
                if active.is_empty() {
                    "(none)".to_string()
                } else {
                    active.join(", ")
                }
            ));
            push_feedback(&mut lines, report, width);
        }
        1 => {
            lines.push(format!(
                "Render: {} Hz  {:.2} s  {} FFT windows  dominant {}",
                ji(report, "rate"),
                jf(report, "duration_s"),
                ji(report, "windows"),
                js(report, "dominant_band")
            ));
            lines.push(format!(
                "Centroid {:.0} Hz  |  85% rolloff {:.0} Hz  |  flatness {:.3}",
                jf(report, "centroid_hz"),
                jf(report, "rolloff85_hz"),
                jf(report, "flatness")
            ));
            if let Some(db) = report.get("bands_db") {
                lines.push(String::new());
                lines.push("10 MIX BANDS (dBFS / % of energy)".into());
                for (name, lo, hi) in BANDS.iter() {
                    lines.push(format!(
                        "  {:10} {:5.0}-{:<5.0} Hz  {:7.1} dB  {:5.1}%",
                        name,
                        lo,
                        hi,
                        jf(db, name),
                        jf(report.get("bands_pct").unwrap_or(&Json::Null), name)
                    ));
                }
            }
            if let Some(thirds) = report.get("third_octave").and_then(Json::as_array) {
                lines.push(String::new());
                lines.push("THIRD-OCTAVE BANDS".into());
                for chunk in thirds.chunks(3) {
                    let parts: Vec<String> = chunk
                        .iter()
                        .map(|t| {
                            format!(
                                "{:>6.0}Hz {:6.1}dB {:5.1}%",
                                jf(t, "hz"),
                                jf(t, "db"),
                                jf(t, "pct")
                            )
                        })
                        .collect();
                    lines.push(format!("  {}", parts.join(" | ")));
                }
            }
            if let Some(peaks) = report.get("top_peaks").and_then(Json::as_array) {
                if !peaks.is_empty() {
                    lines.push(String::new());
                    lines.push("TOP PEAKS".into());
                    for (i, p) in peaks.iter().enumerate() {
                        lines.push(format!(
                            "  #{} {:8.1} Hz  {:7.1} dB  ({:+.1} dB rel)",
                            i + 1,
                            jf(p, "hz"),
                            jf(p, "db"),
                            jf(p, "relative_db")
                        ));
                    }
                }
            }
        }
        2 => {
            lines.push(format!(
                "Isolated pre-master channel stems (Master FX + limiter off), {:.2} s window",
                jf(report, "seconds")
            ));
            if let Some(chs) = report.get("channels").and_then(Json::as_array) {
                lines.push(String::new());
                lines.push(format!("ACTIVE CHANNEL STEMS ({})", chs.len()));
                for ch in chs {
                    let bands = ch.get("bands_pct");
                    let top = BANDS
                        .iter()
                        .filter_map(|(name, _, _)| {
                            let pct = bands.map(|b| jf(b, name)).unwrap_or(0.0);
                            (pct >= 10.0).then(|| format!("{name} {pct:.0}%"))
                        })
                        .collect::<Vec<_>>()
                        .join(" ");
                    push_wrapped(
                        &mut lines,
                        &format!("  CH{:02X}: ", ji(ch, "ch") + 1),
                        &format!(
                            "{:.1} LUFS  {:.1} dB RMS  {:.1} dB peak  centroid {:.0} Hz  {}",
                            jf(ch, "lufs_integrated"),
                            jf(ch, "rms_db"),
                            jf(ch, "peak_db"),
                            jf(ch, "centroid_hz"),
                            top
                        ),
                        width,
                    );
                }
            }
            if let Some(pairs) = report.get("pairs").and_then(Json::as_array) {
                lines.push(String::new());
                lines.push(format!("PAIRWISE MASKING ({})", pairs.len()));
                for pair in pairs {
                    let a = ji(pair, "a") + 1;
                    let b = ji(pair, "b") + 1;
                    let shared = pair
                        .get("shared_bands")
                        .and_then(Json::as_array)
                        .map(|arr| {
                            arr.iter()
                                .filter_map(Json::as_str)
                                .collect::<Vec<_>>()
                                .join("/")
                        })
                        .unwrap_or_default();
                    push_wrapped(
                        &mut lines,
                        &format!("  CH{a:02X} vs CH{b:02X} [{}]: ", js(pair, "severity")),
                        &format!(
                            "overlap {:.0}%  conflict {:.0}%  level gap {:.1} dB  shared {}",
                            jf(pair, "overlap_pct"),
                            jf(pair, "conflict_pct"),
                            jf(pair, "level_diff_db"),
                            if shared.is_empty() {
                                "-"
                            } else {
                                shared.as_str()
                            }
                        ),
                        width,
                    );
                }
            }
            push_feedback(&mut lines, report, width);
        }
        3 => {
            lines.push(format!(
                "Render: {} Hz  {:.2} s  {} frames  |  peak {:.2} dBFS  true peak {:.2} dBTP  RMS {:.1} dB  LUFS {:.1}",
                ji(report, "rate"),
                jf(report, "duration_s"),
                ji(report, "frames"),
                jf(report.get("level").unwrap_or(&Json::Null), "peak_db"),
                jf(report.get("level").unwrap_or(&Json::Null), "true_peak_db"),
                jf(report.get("level").unwrap_or(&Json::Null), "rms_db"),
                jf(report.get("level").unwrap_or(&Json::Null), "lufs_integrated"),
            ));
            if let Some(clip) = report.get("clipping") {
                lines.push(format!(
                    "Heard output: limiter {} ceiling {:.2} dBFS  hits {} ({:.2}%)  clip samples {}",
                    if jb(clip, "limiter_enabled") { "ON" } else { "OFF" },
                    jf(clip, "limiter_ceiling_db"),
                    ji(clip, "limiter_hits"),
                    jf(clip, "limiter_active_pct"),
                    ji(clip, "output_clip_samples")
                ));
                if let Some(evs) = clip.get("output_clip_events").and_then(Json::as_array) {
                    push_events(&mut lines, "  Output clip events", evs, width);
                }
                lines.push(format!(
                    "Raw (limiter bypassed): peak {:.2} dBFS  RMS {:.1} dB  hard-clip frames {}  clip samples {}",
                    jf(report.get("raw_limiter_bypassed").unwrap_or(&Json::Null), "peak_db"),
                    jf(report.get("raw_limiter_bypassed").unwrap_or(&Json::Null), "rms_db"),
                    ji(report.get("raw_limiter_bypassed").unwrap_or(&Json::Null), "hard_clip_frames"),
                    ji(report.get("raw_limiter_bypassed").unwrap_or(&Json::Null), "raw_clip_samples")
                ));
                if let Some(evs) = clip.get("raw_clip_events").and_then(Json::as_array) {
                    push_events(&mut lines, "  Raw clip events", evs, width);
                }
            }
            push_feedback(&mut lines, report, width);
        }
        4 => {
            let master = report.get("master").unwrap_or(&Json::Null);
            let premaster = report.get("premaster_direct").unwrap_or(&Json::Null);
            let sum = report.get("stems_sum_premaster").unwrap_or(&Json::Null);
            let cmp = report.get("sum_vs_premaster").unwrap_or(&Json::Null);
            let delta = report.get("master_vs_premaster").unwrap_or(&Json::Null);
            lines.push(format!(
                "Master FX {}  |  limiter {}  |  limiter hits {}",
                if jb(report, "master_fx_active") {
                    "ON"
                } else {
                    "OFF"
                },
                if jb(report, "limiter_enabled") {
                    "ON"
                } else {
                    "OFF"
                },
                ji(report, "limiter_hits")
            ));
            lines.push(String::new());
            lines.push("MASTER / PRE-MASTER / SUM OF STEMS".into());
            for (label, m) in [
                ("Master as heard ", master),
                ("Pre-master direct", premaster),
                ("Stems sum       ", sum),
            ] {
                lines.push(format!(
                    "  {label}: {:.1} LUFS  peak {:.2} dBFS  true peak {:.2} dBTP  RMS {:.1} dB",
                    jf(m, "lufs_integrated"),
                    jf(m, "peak_db"),
                    jf(m, "true_peak_db"),
                    jf(m, "rms_db")
                ));
            }
            lines.push(format!(
                "Stems sum vs pre-master: {}  |  LUFS {:+.2} LU  peak {:+.2} dB  RMS {:+.2} dB  max diff {:.1} dB",
                if jb(cmp, "matches") { "MATCH" } else { "MISMATCH" },
                jf(cmp, "lufs_delta"),
                jf(cmp, "peak_delta_db"),
                jf(cmp, "rms_delta_db"),
                jf(cmp, "max_sample_diff_db")
            ));
            lines.push(format!(
                "Master vs pre-master: LUFS {:+.2} LU  peak {:+.2} dB  true peak {:+.2} dB (Master FX + limiter)",
                jf(delta, "lufs_delta"),
                jf(delta, "peak_delta_db"),
                jf(delta, "true_peak_delta_db")
            ));
            if let Some(stems) = report.get("stems").and_then(Json::as_array) {
                lines.push(String::new());
                lines.push(format!("STEMS ({})", stems.len()));
                for s in stems {
                    let inst = js(s, "instrument");
                    let label = if inst.is_empty() {
                        format!("CH{:02X}", ji(s, "ch") + 1)
                    } else {
                        format!("CH{:02X} {}", ji(s, "ch") + 1, inst)
                    };
                    lines.push(format!(
                        "  {label}: {}  share {:.1}%  {:.1} LUFS  peak {:.2} dB  corr {:+.2}",
                        if jb(s, "active") { "active" } else { "silent" },
                        jf(s, "energy_share_pct"),
                        jf(s, "lufs_integrated"),
                        jf(s, "peak_db"),
                        jf(s, "stereo_correlation")
                    ));
                }
            }
            push_feedback(&mut lines, report, width);
        }
        _ => {
            lines.push(format!(
                "{} orders  |  {} patterns ({} used)  |  {} unique notes  |  {} BPM / speed {}",
                ji(report, "orders"),
                ji(report, "patterns"),
                ji(report, "used_patterns"),
                ji(report, "unique_notes"),
                ji(report, "bpm"),
                ji(report, "speed")
            ));
            lines.push(format!(
                "Nominal length {:.1} s  |  rendered {:.1} s{}",
                jf(report, "nominal_duration_s"),
                jf(report, "rendered_seconds"),
                if jb(report, "truncated") {
                    "  (window truncated)"
                } else {
                    ""
                }
            ));
            if let Some(detail) = report.get("order_detail").and_then(Json::as_array) {
                lines.push(String::new());
                lines.push(format!("ORDER ENERGY CURVE ({})", detail.len()));
                for o in detail {
                    let active = o
                        .get("active_channels")
                        .and_then(Json::as_array)
                        .map(|a| {
                            a.iter()
                                .filter_map(Json::as_i64)
                                .map(|c| format!("{:02X}", c + 1))
                                .collect::<Vec<_>>()
                                .join(",")
                        })
                        .unwrap_or_default();
                    lines.push(format!(
                        "  ORD {:02} P{:02} {:3}r {:5.1}s  {:7.1} dB  {:6.1} LUFS  peak {:.1}  notes {:3}  ch {}",
                        ji(o, "slot"),
                        ji(o, "pattern"),
                        ji(o, "rows"),
                        jf(o, "duration_s"),
                        jf(o, "energy_db"),
                        jf(o, "lufs_integrated"),
                        jf(o, "peak_db"),
                        ji(o, "notes"),
                        if active.is_empty() { "-" } else { active.as_str() }
                    ));
                }
            }
            if let Some(chs) = report.get("channels").and_then(Json::as_array) {
                let used: Vec<String> = chs
                    .iter()
                    .filter(|c| ji(c, "notes") > 0)
                    .map(|c| {
                        format!(
                            "CH{:02X} {}n {:.0}%",
                            ji(c, "ch") + 1,
                            ji(c, "notes"),
                            jf(c, "order_coverage_pct")
                        )
                    })
                    .collect();
                if !used.is_empty() {
                    push_wrapped(&mut lines, "Channel coverage: ", &used.join(" | "), width);
                }
            }
            let unused: Vec<String> = report
                .get("unused_patterns")
                .and_then(Json::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Json::as_i64)
                        .map(|p| format!("P{p:02X}"))
                        .collect()
                })
                .unwrap_or_default();
            if !unused.is_empty() {
                lines.push(format!("Unused patterns: {}", unused.join(", ")));
            }
            push_feedback(&mut lines, report, width);
        }
    }
    lines
}
