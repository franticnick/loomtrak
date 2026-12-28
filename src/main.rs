// Run release builds as a native Windows GUI app so launching from Explorer,
// the Start Menu, or a shortcut does not open a background Command Prompt.
// CLI subcommands re-attach to the caller's terminal via `AttachConsole`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use loomtrak::demo::build_demo_song;
use loomtrak::engine::Engine;
use loomtrak::model::{describe_module, Module};
use loomtrak::wav::WavStreamWriter;
use loomtrak::{load_module, load_module_with_notes, save_module};

const HELP: &str = "\
LoomTrak — a dual-engine retro tracker in Rust (XM + ProTracker MOD)
Opens XM, MOD, S3M (Scream Tracker 3), IT (Impulse Tracker), C64 SID (PSID) and
.loomtrak files; S3M/IT/SID are converted to the XM engine on load and save as XM.

USAGE:
    loomtrak [OPTIONS] [FILE.xm|FILE.mod|FILE.s3m|FILE.it|FILE.sid|FILE.loomtrak]
                                               Open the tracker GUI (optionally loading a module/project)
    loomtrak render <FILE> [-o OUT.wav] [--rate HZ] [--duration SECS]
                                          Render a module to a 16-bit stereo WAV
    loomtrak info <FILE>                       Print module / instrument information
                                               (plus S3M/IT/SID import notes)
    loomtrak export-mod <FILE> [-o OUT.mod]    Export a module as 4-channel ProTracker MOD
    loomtrak demo [OUT.xm]                     Write the built-in demo song as XM
    loomtrak samplepack [DIR]                  Export Starter Kit WAV samples + starter.xm
    loomtrak mcp [--live | --file PATH | --new] Run stdio MCP server (live GUI or headless)
    loomtrak help | --help                     Show this help
    loomtrak version | --version               Show version

GUI OPTIONS:
    --screenshot FILE.ppm                 Render the initial screen to a binary PPM and exit
    --screen pattern|instrument|sample|orders|arranger|grid|jam|help|tutorial|vis
                                          Initial editor screen (for --screenshot)
    --dialog open|save|project|export|import|message|confirm|prompt|fxassist|tools|soundlab|lanepicker|info|songlist|audio|notes|slice|sidkit|help
                                          Open a dialog/help overlay immediately (handy with --screenshot)
    --theme NAME                          Palette preset for this launch: classic-vga, green-phosphor,
                                          amber-phosphor, cobalt, royal-blue, graphite-orange,
                                          steel-teal, lagoon, high-contrast
                                          (interactive theme changes are remembered)
    --mute-audio                          Do not open an audio device (useful for testing)
    --no-midi                             Do not connect MIDI input ports
    --scale 1|2                           Initial window scale (default 2; default 1 on ARM64 Linux; freely resizable)
    --integer-scale                       Snap framebuffer scaling to whole integers with themed borders
    --reduced-motion                      Disable title marquee and smooth decorative motion

GUI CONTROLS (press F1 for contextual visual help on the current screen/dialog;
click MANUAL inside F1 for the full reference; every dialog also has a ? help button):
    F2 Pattern  F3 Inst/Layers  F4 GRID (Ctrl+Shift+B)  F12 Orders  ARRANGER  Ctrl+J Jam  Ctrl+K VIS
    F5 Play song   F6 Play pattern   F7 Play from cursor   F8 Stop   Shift+F8 Panic   P Pause/Resume
    F9 Open module   F10 Save XM   F11 Export WAV   Ctrl+M Export MOD
    Ctrl+Shift+W export current pattern WAV   Ctrl+Shift+R rescan MIDI inputs (top bar PAT WAV / RESCAN)
    Ctrl+Shift+T cycles colour themes (or click THEME in the top bar; saved for next launch)
    Ctrl+Shift+L toggles integer scaling (crisp pixels / FIT)   Ctrl+F toggles playback follow
    Ctrl+PgUp/PgDn previous / next song in the current folder
    Click the song title: song actions + folder picker (Open/New/Save/Save As/Project/Export)   I: Song Info
    Orders: double-click while playing to jump (Song), loop (Pattern) or launch (Jam)
    Window: resizable 16:9; persistent sidebar has instruments (+/- add/remove), mixer (M/S/MSTR) and inspector.
    Pattern: channel bar below rows scrolls channels (drag/click/arrows, Shift+Tab prev).
    WAV export runs in the background with a progress dialog and Cancel (Esc).
    Pattern: Enter opens FX Assist (named effects, sliders, presets), Space=play/pause,
             Shift+Space=restart current pattern from start, Ctrl+Space=edit mode,
             Shift+Arrows or mouse drag=select block (drag edges auto-scroll; click CH header=track),
             Ctrl+C/X/V=copy/cut/paste, Ctrl+A=select all, Ctrl+E=interpolate,
             Ctrl+Shift+Up/Down=transpose (scale steps when LOCK on), Ctrl+Shift+U=clone/make unique pattern,
             Ctrl+Enter=jump to cursor instrument, piano keys enter notes, arrows move the cursor.
             PLAY SEL button or right-click in the grid loop-previews the selected rows/channels.
             Selection frame: Loop?+F5 loops; ^/v transpose (Shift+click octave; LOCK=scale step).
    F3:      instrument bar + ENVELOPE/MAP tabs (PgUp/PgDn) + 16-layer rack;
             click=preview 2x=edit; adaptive inspector; New=Synth/Drum/FX/SID/LOOM3/Record;
             MAP tab: click=cycle, drag=paint, MAP ALL;
             Sound Lab (Ctrl+Shift+D) edits generators/SID patches (mixed layers).
    Global:  I Song Info (name, author/tracker, format, counts, duration).
             Ctrl+T opens the 10-lesson Guided Tutorial (LoomTrak Academy).
    Arranger: Ctrl+Shift+M opens the Song Arranger. Enter/click picks a lane's source
             pattern, Del=primary, O=OFF, U/To Pat=materialize new pattern,
             Ins=+slot, Ctrl+Del=-slot. Ctrl+Shift+S saves a .loomtrak project;
             saving XM/MOD flattens arranger lanes into standard patterns.
    GRID:    F4 (also Ctrl+Shift+B) opens the generic
             step grid. On setup choose the target start
             channel with < > or AUTO (Left/Right, Home) before picking an instrument
             group or built-in drum kit; occupied channels are overwritten. Columns map
             1:1 to grouped channels and rows run top-to-bottom like Pattern. Headers
             show CHxx-II; click steps, I picks the column instrument, Ins appends a
             last column, Del removes the last column, Ctrl+Del removes the selected
             column, Ctrl+Shift+Left/Right reorders the selected column. F5/PLAY (shows
             GRID) previews only the current GRID page/channels in a loop; F6/PTN (or
             PLAY PAT) plays the full current pattern with all channels including GRID;
             F8/STOP ends it. Normal playback from other screens remains unaffected.
    Instruments sidebar: click a row to preview, double-click to edit sound, right-click to rename;
             drag rows to reorder/regroup between
             groups (drop on a group header to append, ungrouped row to remove);
             + opens Add Instrument (new blank, import WAV as new instrument,
             Starter Kit, five drum kits into free slots), - removes/clears the
             selected instrument (confirm, undoable).
";

fn main() -> ExitCode {
    // Behave like a regular Unix filter when stdout is piped into e.g. `head`.
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    #[cfg(all(windows, not(debug_assertions)))]
    if is_cli_command(&args) {
        attach_parent_console();
    }
    match run(args) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("loomtrak: {e}");
            ExitCode::from(1)
        }
    }
}

#[cfg(all(windows, not(debug_assertions)))]
fn is_cli_command(args: &[String]) -> bool {
    matches!(
        args.first().map(String::as_str),
        Some(
            "help"
                | "--help"
                | "-h"
                | "version"
                | "--version"
                | "-V"
                | "render"
                | "info"
                | "export-mod"
                | "demo"
                | "samplepack"
                | "mcp"
        )
    )
}

#[cfg(all(windows, not(debug_assertions)))]
fn attach_parent_console() {
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    #[link(name = "kernel32")]
    extern "system" {
        fn AttachConsole(dw_process_id: u32) -> i32;
    }
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

fn run(args: Vec<String>) -> loomtrak::error::Result<ExitCode> {
    let Some(first) = args.first() else {
        return run_gui(Vec::new());
    };
    match first.as_str() {
        "help" | "--help" | "-h" => {
            println!("{HELP}");
            Ok(ExitCode::SUCCESS)
        }
        "version" | "--version" | "-V" => {
            println!(
                "loomtrak {} (dual-engine retro tracker)",
                env!("CARGO_PKG_VERSION")
            );
            Ok(ExitCode::SUCCESS)
        }
        "render" => cmd_render(&args[1..]),
        "info" => cmd_info(&args[1..]),
        "export-mod" => cmd_export_mod(&args[1..]),
        "demo" => cmd_demo(&args[1..]),
        "samplepack" => cmd_samplepack(&args[1..]),
        "mcp" => cmd_mcp(&args[1..]),
        _ => run_gui(args),
    }
}

fn run_gui(args: Vec<String>) -> loomtrak::error::Result<ExitCode> {
    match loomtrak::ui::run_gui(args) {
        Ok(()) => Ok(ExitCode::SUCCESS),
        Err(e) => Err(loomtrak::error::Ft2Error::Format(e)),
    }
}

fn cmd_mcp(args: &[String]) -> loomtrak::error::Result<ExitCode> {
    let mut file: Option<PathBuf> = None;
    let mut fresh = false;
    let mut live = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--live" => live = true,
            "--file" | "-f" => {
                i += 1;
                let p = args.get(i).ok_or_else(|| {
                    loomtrak::error::Ft2Error::Format("--file requires a path".into())
                })?;
                file = Some(PathBuf::from(p));
            }
            "--new" => fresh = true,
            other if !other.starts_with('-') && file.is_none() => {
                file = Some(PathBuf::from(other));
            }
            other => {
                return Err(loomtrak::error::Ft2Error::Format(format!(
                    "unknown mcp option '{other}'"
                )));
            }
        }
        i += 1;
    }
    if live {
        let client = loomtrak::mcp_bridge::LiveMcpClient::connect_default()
            .map_err(loomtrak::error::Ft2Error::Format)?;
        loomtrak::mcp::run_stdio_live(client).map_err(loomtrak::error::Ft2Error::Format)?;
        return Ok(ExitCode::SUCCESS);
    }
    let module = if let Some(path) = file {
        load_module(&path)?
    } else if fresh {
        Module::new(4)
    } else {
        build_demo_song()
    };
    let session = loomtrak::agent_api::AgentSession::new(module);
    loomtrak::mcp::run_stdio(session).map_err(loomtrak::error::Ft2Error::Format)?;
    Ok(ExitCode::SUCCESS)
}

fn cmd_demo(args: &[String]) -> loomtrak::error::Result<ExitCode> {
    let out = args
        .first()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("demo.xm"));
    let mut m = build_demo_song();
    save_module(&out, &m)?;
    m.modified = false;
    println!(
        "Wrote demo song '{}' to {} ({})",
        m.name,
        out.display(),
        describe_module(&m)
    );
    Ok(ExitCode::SUCCESS)
}

fn sample_slug(name: &str) -> String {
    let mut out = String::new();
    let mut last_sep = false;
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
            last_sep = false;
        } else if !last_sep && !out.is_empty() {
            out.push('_');
            last_sep = true;
        }
    }
    while out.ends_with('_') {
        out.pop();
    }
    if out.is_empty() {
        "sample".into()
    } else {
        out
    }
}

fn cmd_samplepack(args: &[String]) -> loomtrak::error::Result<ExitCode> {
    if args.len() > 1 {
        eprintln!("usage: loomtrak samplepack [DIR]");
        return Ok(ExitCode::from(2));
    }
    let dir = args
        .first()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("starter-kit"));
    if dir.exists() && !dir.is_dir() {
        return Err(loomtrak::error::Ft2Error::Format(format!(
            "{} exists and is not a directory",
            dir.display()
        )));
    }
    std::fs::create_dir_all(&dir)?;
    let kit = loomtrak::starter::build_starter_instruments();
    let mut total_frames = 0usize;
    for (i, ins) in kit.iter().enumerate() {
        if let Some(sample) = ins.samples.first() {
            let file_name = format!("{:02}_{}.wav", i + 1, sample_slug(&ins.name));
            let path = dir.join(file_name);
            loomtrak::wav::write_sample_wav(&path, 8363, &sample.data)?;
            total_frames += sample.frames();
            println!(
                "Wrote {} ({} frames, {}{})",
                path.display(),
                sample.frames(),
                if sample.is_stereo() { "stereo" } else { "mono" },
                if sample.has_valid_loop() {
                    format!(", loop {}f", sample.loop_length)
                } else {
                    String::new()
                }
            );
        }
    }
    let mut module = loomtrak::starter::build_starter_module();
    module.modified = false;
    let xm_path = dir.join("starter.xm");
    save_module(&xm_path, &module)?;
    println!(
        "Wrote {} ({} instruments, {} sample frames total, {})",
        xm_path.display(),
        kit.len(),
        total_frames,
        describe_module(&module)
    );
    Ok(ExitCode::SUCCESS)
}

fn cmd_info(args: &[String]) -> loomtrak::error::Result<ExitCode> {
    let Some(path) = args.first() else {
        eprintln!("usage: loomtrak info <FILE>");
        return Ok(ExitCode::from(2));
    };
    let (m, notes) = load_module_with_notes(Path::new(path))?;
    print_info(&m);
    if !notes.is_empty() {
        println!("Import notes (conversion):");
        for n in &notes {
            println!("  - {n}");
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn print_info(m: &Module) {
    println!(
        "Name:       {}",
        if m.name.is_empty() {
            "(untitled)"
        } else {
            &m.name
        }
    );
    println!("Tracker:    {}", m.tracker);
    println!("Channels:   {}", m.channels);
    println!("Orders:     {} (restart {})", m.orders.len(), m.restart_pos);
    println!("Patterns:   {}", m.patterns.len());
    let mut pat_desc = Vec::new();
    for (i, p) in m.patterns.iter().enumerate() {
        let used = p.cells.iter().filter(|c| !c.is_empty()).count();
        pat_desc.push(format!("{:02}:{}r/{}ev", i, p.rows, used));
        if pat_desc.len() >= 8 {
            pat_desc.push("...".into());
            break;
        }
    }
    println!("Patterns:   {}", pat_desc.join(" "));
    println!("Speed/BPM:  {} ticks/row, {} BPM", m.speed, m.bpm);
    if m.has_arranger_overrides() {
        println!(
            "Arranger:   {} lane override(s) (non-destructive; XM/MOD export flattens)",
            m.arranger_override_count()
        );
    }
    println!(
        "Frequency:  {}",
        if m.linear() {
            "XM linear periods"
        } else {
            "ProTracker Amiga periods"
        }
    );
    println!(
        "Duration:   ~{:.1}s (initial tempo, ignoring jumps)",
        m.rough_duration_secs()
    );
    println!("Order list: {:?}", &m.orders[..m.orders.len().min(16)]);
    let mut count = 0;
    for (i, ins) in m.instruments.iter().enumerate() {
        if ins.is_empty() && ins.name.is_empty() {
            continue;
        }
        count += 1;
        let mut desc = format!(
            "  {:02} {:<22} samples={}",
            i + 1,
            ins.name,
            ins.samples.len()
        );
        for (j, s) in ins.samples.iter().enumerate() {
            desc.push_str(&format!(
                " [{} {} fr, {}bit, vol {}, fin {}, pan {}, loop {} {}+{}]",
                j + 1,
                s.frames(),
                s.bits,
                s.volume,
                s.finetune,
                s.panning,
                s.loop_type.label(),
                s.loop_start,
                s.loop_length
            ));
        }
        if ins.vol_env.enabled() {
            desc.push_str(&format!(
                " vol_env={}pts/f{:X}",
                ins.vol_env.points.len(),
                ins.vol_env.flags
            ));
        }
        if ins.pan_env.enabled() {
            desc.push_str(&format!(
                " pan_env={}pts/f{:X}",
                ins.pan_env.points.len(),
                ins.pan_env.flags
            ));
        }
        println!("{desc}");
        if count >= 16 && i + 1 < m.instruments.len() {
            println!("  ...");
            break;
        }
    }
    if count == 0 {
        println!("Instruments: none");
    }
}

fn cmd_export_mod(args: &[String]) -> loomtrak::error::Result<ExitCode> {
    let mut input: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-o" | "--output" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("loomtrak export-mod: missing value for -o");
                    return Ok(ExitCode::from(2));
                }
                output = Some(PathBuf::from(&args[i]));
            }
            "-h" | "--help" => {
                println!("usage: loomtrak export-mod <FILE> [-o OUT.mod]");
                return Ok(ExitCode::SUCCESS);
            }
            other if other.starts_with('-') => {
                eprintln!("loomtrak export-mod: unknown option {other}");
                return Ok(ExitCode::from(2));
            }
            other => {
                if input.is_some() {
                    eprintln!("loomtrak export-mod: multiple input files given");
                    return Ok(ExitCode::from(2));
                }
                input = Some(PathBuf::from(other));
            }
        }
        i += 1;
    }
    let Some(input) = input else {
        eprintln!("usage: loomtrak export-mod <FILE> [-o OUT.mod]");
        return Ok(ExitCode::from(2));
    };
    let output = output.unwrap_or_else(|| {
        let mut p = input.clone();
        p.set_extension("mod");
        p
    });
    let m = load_module(&input)?;
    let report = loomtrak::modfile::save_mod(&output, &m)?;
    println!(
        "Wrote {} ({} channels, {} patterns, {} sample slots, {} orders)",
        output.display(),
        report.channels_used,
        report.patterns_written,
        report.sample_slots,
        report.orders_written
    );
    for w in &report.warnings {
        eprintln!("note: {w}");
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_render(args: &[String]) -> loomtrak::error::Result<ExitCode> {
    let mut input: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut rate: u32 = 44100;
    let mut duration: f64 = 600.0;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-o" | "--output" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("loomtrak render: missing value for -o");
                    return Ok(ExitCode::from(2));
                }
                output = Some(PathBuf::from(&args[i]));
            }
            "--rate" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("loomtrak render: missing value for --rate");
                    return Ok(ExitCode::from(2));
                }
                rate = args[i].parse().unwrap_or(0);
                if !(8000..=192000).contains(&rate) {
                    eprintln!("loomtrak render: --rate must be between 8000 and 192000");
                    return Ok(ExitCode::from(2));
                }
            }
            "--duration" | "--seconds" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("loomtrak render: missing value for --duration");
                    return Ok(ExitCode::from(2));
                }
                duration = args[i].parse().unwrap_or(-1.0);
                if !(0.1..=7200.0).contains(&duration) {
                    eprintln!("loomtrak render: --duration must be between 0.1 and 7200 seconds");
                    return Ok(ExitCode::from(2));
                }
            }
            "-h" | "--help" => {
                println!(
                    "usage: loomtrak render <FILE> [-o OUT.wav] [--rate HZ] [--duration SECS]"
                );
                return Ok(ExitCode::SUCCESS);
            }
            other if other.starts_with('-') => {
                eprintln!("loomtrak render: unknown option {other}");
                return Ok(ExitCode::from(2));
            }
            other => {
                if input.is_some() {
                    eprintln!("loomtrak render: multiple input files given");
                    return Ok(ExitCode::from(2));
                }
                input = Some(PathBuf::from(other));
            }
        }
        i += 1;
    }
    let Some(input) = input else {
        eprintln!("usage: loomtrak render <FILE> [-o OUT.wav] [--rate HZ] [--duration SECS]");
        return Ok(ExitCode::from(2));
    };
    let output = output.unwrap_or_else(|| {
        let mut p = input.clone();
        p.set_extension("wav");
        p
    });
    let m = load_module(&input)?;
    eprintln!(
        "Rendering '{}' ({} channels, {} patterns, {} orders) at {} Hz...",
        m.name,
        m.channels,
        m.patterns.len(),
        m.orders.len(),
        rate
    );
    let mut eng = Engine::new(m, rate);
    eng.stop_at_end = true;
    eng.play_song(0, 0);
    let mut writer = WavStreamWriter::create(&output, rate)?;
    let max_frames = ((duration.max(0.1)) * rate as f64) as u64;
    let fade_frames = (rate as usize / 200).max(1);
    const CHUNK_FRAMES: usize = 1024;
    let mut pending: Vec<f32> = Vec::with_capacity((CHUNK_FRAMES + fade_frames) * 2);
    let mut buf = [0.0f32; CHUNK_FRAMES * 2];
    let mut frames: u64 = 0;
    let mut peak = 0.0f32;
    let mut sum_sq = 0.0f64;
    while eng.playing && frames < max_frames {
        let want = (max_frames - frames).min(CHUNK_FRAMES as u64) as usize;
        let slice = &mut buf[..want * 2];
        eng.render(slice);
        pending.extend_from_slice(slice);
        let pend_frames = pending.len() / 2;
        if pend_frames > fade_frames {
            let flush = (pend_frames - fade_frames) * 2;
            for &s in &pending[..flush] {
                peak = peak.max(s.abs());
                sum_sq += (s as f64) * (s as f64);
            }
            writer.write_interleaved(&pending[..flush])?;
            pending.drain(..flush);
        }
        frames += want as u64;
    }
    let pend_frames = pending.len() / 2;
    let fade = fade_frames.min(pend_frames);
    for i in 0..fade {
        let idx = pend_frames - 1 - i;
        let g = i as f32 / fade as f32;
        pending[idx * 2] *= g;
        pending[idx * 2 + 1] *= g;
    }
    if !pending.is_empty() {
        for &s in &pending {
            peak = peak.max(s.abs());
            sum_sq += (s as f64) * (s as f64);
        }
        writer.write_interleaved(&pending)?;
    }
    writer.finish()?;
    let samples_total = (frames.saturating_mul(2)).max(1) as f64;
    let rms = (sum_sq / samples_total).sqrt();
    println!(
        "Wrote {} ({:.2}s, {} frames, peak {:.2}, rms {:.3})",
        output.display(),
        frames as f64 / rate as f64,
        frames,
        peak,
        rms
    );
    Ok(ExitCode::SUCCESS)
}
