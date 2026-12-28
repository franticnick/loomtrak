//! Live mixing, preview voices, and cubic sample interpolation.

use super::*;

impl Engine {
    /// Mix the active channels and previews into un-limited stereo samples
    /// (already multiplied by the user master gain).
    pub(super) fn mix_frame(&mut self) -> (f32, f32) {
        let preview_grid_only = self.preview_grid_only;
        let preview_range = if preview_grid_only {
            self.preview_grid_channels
        } else {
            self.preview_channels
        };
        let linear = self.module.linear();
        let mix_rate = self.mix_rate;
        let vis_on = self.vis_active();
        let row_progress = self.row_progress();
        let auto_row = self.auto_base_row as f32 + self.row as f32 + row_progress;
        let (mut out_l, mut out_r) = {
            let Engine {
                channels,
                module,
                solo,
                mute,
                sid_voices,
                acid_voices,
                channel_volume,
                channel_pan,
                channel_width,
                vis,
                peak_l,
                peak_r,
                duck_env,
                duck_seen,
                duck_seen_src,
                chan_filter,
                bus_send_l,
                bus_send_r,
                ..
            } = self;
            let ch_count = module.channels.min(INTERNAL_CHANNELS);
            let mut out_l = 0.0f32;
            let mut out_r = 0.0f32;
            let any_solo = solo.iter().take(ch_count).any(|&s| s);

            // Sidechain ducking: note-on triggers on a source channel reset
            // the target's envelope to `1 - depth`, then it recovers
            // exponentially with the configured release time.
            let mut duck_mul = [1.0f32; MAX_CHANNELS];
            if module
                .channel_duck
                .iter()
                .take(ch_count)
                .any(|d| d.is_active())
            {
                let sr = mix_rate.max(8000) as f32;
                for i in 0..ch_count {
                    let cfg = module.channel_duck[i].sanitized();
                    if let Some(src) = cfg.source_channel(ch_count) {
                        if cfg.depth > 0 {
                            let serial = channels[src].note_serial;
                            if duck_seen_src[i] != src as u8 {
                                duck_seen_src[i] = src as u8;
                                duck_seen[i] = serial;
                                duck_env[i] = 1.0;
                            }
                            let release = cfg.release_ms.clamp(10, 2000) as f32 * 0.001;
                            let coeff = (-1.0 / (release * sr)).exp();
                            let mut env = 1.0 - (1.0 - duck_env[i]) * coeff;
                            if duck_seen[i] != serial {
                                duck_seen[i] = serial;
                                env = 1.0 - cfg.depth as f32 / 100.0;
                            }
                            env = env.clamp(0.0, 1.0);
                            duck_env[i] = env;
                            duck_mul[i] = env;
                        }
                    } else if duck_seen_src[i] != DUCK_OFF || duck_env[i] < 1.0 {
                        duck_seen_src[i] = DUCK_OFF;
                        let coeff = (-1.0 / (0.15 * sr)).exp();
                        let env = 1.0 - (1.0 - duck_env[i]) * coeff;
                        duck_env[i] = if env > 0.9999 { 1.0 } else { env };
                        duck_mul[i] = duck_env[i];
                    }
                }
            }

            // Song-timeline automation: interpolate each lane at the current
            // fractional song row and cache the values per channel/param.
            let mut auto_vals = [[None::<f32>; 4]; MAX_CHANNELS];
            if !module.automation.is_empty() {
                for lane in &module.automation {
                    let ch = lane.channel as usize;
                    if ch >= ch_count {
                        continue;
                    }
                    if let Some(v) = lane.value_at(auto_row) {
                        auto_vals[ch][lane.param.index()] = Some(v);
                    }
                }
            }
            let mut filter_cut = [None::<f32>; MAX_CHANNELS];
            for i in 0..ch_count {
                let base = module.channel_filter[i].min(100) as f32;
                let auto = auto_vals[i][2].unwrap_or(100.0);
                let cut = (base * auto.clamp(0.0, 100.0) / 100.0).clamp(0.0, 100.0);
                if cut < 99.5 {
                    filter_cut[i] = Some(cut);
                }
            }

            let mut chan_l = [0.0f32; INTERNAL_CHANNELS];
            let mut chan_r = [0.0f32; INTERNAL_CHANNELS];
            let mut chan_vis = [0.0f32; INTERNAL_CHANNELS];

            for i in 0..ch_count {
                let audible = if preview_grid_only || preview_range.is_some() {
                    preview_range.is_some_and(|(a, b)| i >= a && i < b) && !mute[i]
                } else {
                    !mute[i] && (!any_solo || solo[i])
                };
                let auto_vol = auto_vals[i][0]
                    .map(|v| (v / 100.0).clamp(0.0, 1.0))
                    .unwrap_or(1.0);
                let auto_pan =
                    auto_vals[i][1].map(|v| (v.clamp(0.0, 100.0) * 255.0 / 100.0).round() as i32);
                let ch = &mut channels[i];
                let ins_idx = ch.instrument.saturating_sub(1) as usize;
                let ins_opt = module.instruments.get(ins_idx);
                let sid_patch = ins_opt.and_then(|ins| {
                    if let Some(patch) = ins.sid {
                        Some(patch)
                    } else {
                        ins.samples.get(ch.sample_idx).and_then(sample_sid_patch)
                    }
                });
                let hidden_sid = ch.sid_freq.is_some()
                    || ch.sid_pulse.is_some()
                    || ch.sid_mod_freq.is_some()
                    || ch.sid_ad.is_some()
                    || ch.sid_sr.is_some()
                    || ch.sid_ctrl.is_some();
                if sid_patch.is_some() || hidden_sid {
                    let live = audible && ch.active && ch.final_vol > 0.0;
                    // Keep SID oscillators free-running even while the channel
                    // is silent, releasing or muted. Imported songs can also
                    // have hidden per-row register automation before a channel
                    // receives its first note (and ring/sync phase depends on
                    // that pre-run).
                    let retrig = ch.sid_retrig;
                    if sid_voices[i].is_none() {
                        if !live {
                            if !hidden_sid {
                                continue;
                            }
                            let fallback = module
                                .instruments
                                .iter()
                                .find_map(|ins| {
                                    ins.sid
                                        .or_else(|| ins.samples.iter().find_map(sample_sid_patch))
                                })
                                .unwrap_or_default();
                            sid_voices[i] = Some(ChannelSid {
                                voice: SidVoice::new_silent(fallback, ch.note.max(1), mix_rate),
                                retrig,
                                last_period: i32::MIN,
                                last_linear: linear,
                                last_sid_freq: None,
                            });
                        } else {
                            let patch = sid_patch.unwrap_or_else(|| {
                                module
                                    .instruments
                                    .iter()
                                    .find_map(|ins| {
                                        ins.sid.or_else(|| {
                                            ins.samples.iter().find_map(sample_sid_patch)
                                        })
                                    })
                                    .unwrap_or_default()
                            });
                            sid_voices[i] = Some(ChannelSid {
                                voice: SidVoice::new(patch, ch.note, mix_rate),
                                retrig,
                                last_period: i32::MIN,
                                last_linear: linear,
                                last_sid_freq: None,
                            });
                        }
                    } else if let Some(patch) = sid_patch {
                        if let Some(state) = sid_voices[i].as_mut() {
                            if state.retrig != retrig {
                                state.voice.retrigger(patch, ch.note, mix_rate);
                                state.retrig = retrig;
                                state.last_period = i32::MIN;
                                state.last_sid_freq = None;
                            }
                        }
                    }
                    if let Some(state) = sid_voices[i].as_mut() {
                        if ch.key_off && state.voice.gate_on() {
                            state.voice.note_off();
                        }
                        let pwm_override = auto_vals[i][3]
                            .map(|v| v.clamp(0.0, 100.0).round() as u8)
                            .or(ch.sid_pwm);
                        state.voice.set_pwm_override(pwm_override);
                        state.voice.set_pulse_reg_override(ch.sid_pulse);
                        state.voice.set_cutoff_override(ch.sid_cutoff);
                        if let Some(freq_reg) = ch.sid_freq {
                            if state.last_sid_freq != Some(freq_reg) {
                                state.voice.set_frequency_reg(freq_reg);
                                state.last_sid_freq = Some(freq_reg);
                                state.last_period = i32::MIN;
                            }
                        } else if ch.final_period > 0
                            && (state.last_sid_freq.is_some()
                                || state.last_period != ch.final_period
                                || state.last_linear != linear)
                        {
                            let hz = sid::period_to_hz(ch.final_period, linear);
                            state.voice.set_frequency_hz(hz);
                            state.last_period = ch.final_period;
                            state.last_linear = linear;
                            state.last_sid_freq = None;
                        }
                        state.voice.set_mod_frequency_override(ch.sid_mod_freq);
                        state.voice.set_control_override(ch.sid_ctrl);
                        state.voice.set_adsr_override(ch.sid_ad, ch.sid_sr);
                        let sample = state.voice.next_sample();
                        let finished = state.voice.finished();
                        if !live || finished {
                            if finished && ch.active {
                                ch.active = false;
                                ch.final_vol = 0.0;
                            }
                            // Keep the SidVoice alive so the next gate-on can
                            // reuse its oscillator phase/filter state.
                            continue;
                        }
                        let eff_pan = match auto_pan {
                            Some(p) => (ch.final_pan + p - 128).clamp(0, 255),
                            None => (ch.final_pan + channel_pan[i] as i32
                                - DEFAULT_CHANNEL_PAN as i32)
                                .clamp(0, 255),
                        };
                        let pan = eff_pan as f32 / 255.0;
                        let ang = pan * FRAC_PI_2;
                        let gain = ch.final_vol * channel_volume[i].min(MAX_CHANNEL_VOLUME) as f32
                            / 100.0
                            * auto_vol;
                        chan_l[i] = sample * gain * ang.cos();
                        chan_r[i] = sample * gain * ang.sin();
                        chan_vis[i] = sample * gain;
                    }
                    continue;
                }
                if !audible {
                    continue;
                }
                if !ch.active || ch.final_vol <= 0.0 {
                    continue;
                }
                let Some(ins) = ins_opt else {
                    ch.active = false;
                    continue;
                };
                sid_voices[i] = None;
                let acid_patch = ins_opt
                    .and_then(|ins| ins.samples.get(ch.sample_idx))
                    .and_then(sample_acid_patch);
                if let Some(patch) = acid_patch {
                    let live = audible && ch.active && ch.final_vol > 0.0;
                    if acid_voices[i].is_none() {
                        if !live {
                            continue;
                        }
                        acid_voices[i] = Some(ChannelAcid {
                            voice: AcidVoice::new(patch, ch.note.max(1), mix_rate, ch.acid_accent),
                            retrig: ch.acid_retrig,
                            last_period: ch.final_period,
                            last_linear: linear,
                        });
                    } else if let Some(state) = acid_voices[i].as_mut() {
                        if state.retrig != ch.acid_retrig {
                            state.voice.retrigger(
                                patch,
                                ch.note.max(1),
                                mix_rate,
                                ch.acid_accent,
                                ch.acid_slide,
                            );
                            state.retrig = ch.acid_retrig;
                            state.last_period = ch.final_period;
                            state.last_linear = linear;
                        }
                    }
                    if let Some(state) = acid_voices[i].as_mut() {
                        state.voice.set_patch_live(patch);
                        if ch.key_off && state.voice.gate_on() {
                            state.voice.note_off();
                        }
                        state.voice.set_cutoff_override(ch.acid_cutoff);
                        state.voice.set_resonance_override(ch.acid_res);
                        if ch.final_period > 0
                            && (state.last_period != ch.final_period || state.last_linear != linear)
                        {
                            let hz = sid::period_to_hz(ch.final_period, linear) as f32;
                            state.voice.set_frequency_hz(hz);
                            state.last_period = ch.final_period;
                            state.last_linear = linear;
                        }
                        let sample = state.voice.next_sample();
                        let finished = state.voice.finished();
                        if !live || finished {
                            if finished && ch.active {
                                ch.active = false;
                                ch.final_vol = 0.0;
                            }
                            continue;
                        }
                        let eff_pan = match auto_pan {
                            Some(p) => (ch.final_pan + p - 128).clamp(0, 255),
                            None => (ch.final_pan + channel_pan[i] as i32
                                - DEFAULT_CHANNEL_PAN as i32)
                                .clamp(0, 255),
                        };
                        let pan = eff_pan as f32 / 255.0;
                        let ang = pan * FRAC_PI_2;
                        let gain = ch.final_vol * channel_volume[i].min(MAX_CHANNEL_VOLUME) as f32
                            / 100.0
                            * auto_vol;
                        chan_l[i] = sample * gain * ang.cos();
                        chan_r[i] = sample * gain * ang.sin();
                        chan_vis[i] = sample * gain;
                    }
                    continue;
                }
                acid_voices[i] = None;
                let Some(smp) = ins.samples.get(ch.sample_idx) else {
                    ch.active = false;
                    continue;
                };
                if smp.data.is_empty() {
                    ch.active = false;
                    continue;
                }
                let len = smp.frames() as f64;
                let has_loop = smp.has_valid_loop();
                if !has_loop {
                    if ch.pos >= len {
                        ch.active = false;
                        continue;
                    }
                } else {
                    let ls = smp.loop_start as f64;
                    let ll = smp.loop_length as f64;
                    match smp.loop_type {
                        LoopType::Forward => {
                            if ch.pos >= ls + ll {
                                ch.pos = ls + (ch.pos - ls).rem_euclid(ll);
                            }
                        }
                        LoopType::PingPong => {
                            if ch.pos >= ls + 2.0 * ll {
                                ch.pos = ls + (ch.pos - ls).rem_euclid(2.0 * ll);
                            }
                        }
                        LoopType::None => {}
                    }
                }
                let gain = ch.final_vol * channel_volume[i].min(MAX_CHANNEL_VOLUME) as f32 / 100.0
                    * auto_vol;
                let eff_pan = match auto_pan {
                    Some(p) => (ch.final_pan + p - 128).clamp(0, MAX_CHANNEL_PAN as i32),
                    None => (ch.final_pan + channel_pan[i] as i32 - DEFAULT_CHANNEL_PAN as i32)
                        .clamp(0, MAX_CHANNEL_PAN as i32),
                };
                let (l, r, vis_mono) = if smp.data.is_stereo() {
                    let (sl, sr) = read_sample_cubic_stereo(smp, ch.pos);
                    let (sl, sr) = (sl.clamp(-4.0, 4.0), sr.clamp(-4.0, 4.0));
                    let width = channel_width[i].min(MAX_CHANNEL_WIDTH) as f32
                        / DEFAULT_CHANNEL_WIDTH as f32;
                    let (wl, wr) = width_pair(sl, sr, width);
                    let (bl, br) = balance_gains(eff_pan as f32);
                    (wl * gain * bl, wr * gain * br, (sl + sr) * 0.5 * gain)
                } else {
                    let v = read_sample_cubic(smp, ch.pos).clamp(-4.0, 4.0);
                    let pan = eff_pan as f32 / 255.0;
                    let ang = pan * FRAC_PI_2;
                    (v * gain * ang.cos(), v * gain * ang.sin(), v * gain)
                };
                chan_l[i] = l;
                chan_r[i] = r;
                chan_vis[i] = vis_mono;
                ch.pos += ch.step;
            }

            // Unified post-channel stage: sidechain duck -> channel filter ->
            // send taps -> stereo sum + meters.
            let sr = mix_rate.max(8000) as f32;
            let mut send_a_l = 0.0f32;
            let mut send_a_r = 0.0f32;
            let mut send_b_l = 0.0f32;
            let mut send_b_r = 0.0f32;
            for i in 0..ch_count {
                let mut l = chan_l[i];
                let mut r = chan_r[i];
                let mut vmono = chan_vis[i];
                let duck = duck_mul[i];
                if duck != 1.0 {
                    l *= duck;
                    r *= duck;
                    vmono *= duck;
                }
                if let Some(cut) = filter_cut[i] {
                    let (fl, fr) = channel_lowpass(&mut chan_filter[i], l, r, cut, sr);
                    l = fl;
                    r = fr;
                } else {
                    chan_filter[i] = ChannelFilterState::default();
                }
                let sa = module.channel_send_a[i].min(100) as f32 / 100.0;
                if sa > 0.0 {
                    send_a_l += l * sa;
                    send_a_r += r * sa;
                }
                let sb = module.channel_send_b[i].min(100) as f32 / 100.0;
                if sb > 0.0 {
                    send_b_l += l * sb;
                    send_b_r += r * sb;
                }
                out_l += l;
                out_r += r;
                if vis_on {
                    vis.set_channel(i, vmono);
                }
                let pl = l.abs();
                let pr = r.abs();
                if pl > peak_l[i] {
                    peak_l[i] = pl;
                }
                if pr > peak_r[i] {
                    peak_r[i] = pr;
                }
            }
            *bus_send_l = [send_a_l, send_b_l];
            *bus_send_r = [send_a_r, send_b_r];
            (out_l, out_r)
        };
        self.mix_preview(&mut out_l, &mut out_r);
        self.mix_raw_preview(&mut out_l, &mut out_r);
        self.mix_sid_preview(&mut out_l, &mut out_r);
        self.mix_acid_preview(&mut out_l, &mut out_r);
        let master = self.master_gain();
        (out_l * master, out_r * master)
    }

    pub(super) fn mix_sid_preview(&mut self, out_l: &mut f32, out_r: &mut f32) {
        let Some(mut preview) = self.sid_preview.take() else {
            return;
        };
        let sample = preview.voice.next_sample();
        let pan = (preview.pan / 255.0).clamp(0.0, 1.0);
        let ang = pan * FRAC_PI_2;
        *out_l += sample * preview.volume * ang.cos();
        *out_r += sample * preview.volume * ang.sin();
        if let Some(frames) = preview.frames_left.as_mut() {
            *frames -= 1.0;
            if *frames <= 0.0 {
                return;
            }
        }
        self.sid_preview = Some(preview);
    }

    pub(super) fn mix_acid_preview(&mut self, out_l: &mut f32, out_r: &mut f32) {
        let Some(mut preview) = self.acid_preview.take() else {
            return;
        };
        let sample = preview.voice.next_sample();
        let pan = (preview.pan / 255.0).clamp(0.0, 1.0);
        let ang = pan * FRAC_PI_2;
        *out_l += sample * preview.volume * ang.cos();
        *out_r += sample * preview.volume * ang.sin();
        if let Some(frames) = preview.frames_left.as_mut() {
            *frames -= 1.0;
            if *frames <= 0.0 {
                return;
            }
        }
        self.acid_preview = Some(preview);
    }

    pub(super) fn mix_raw_preview(&mut self, out_l: &mut f32, out_r: &mut f32) {
        let Some(mut rp) = self.raw_preview.take() else {
            return;
        };
        let len = rp.sample.frames() as f64;
        if len <= 0.0 {
            return;
        }
        if rp.pos >= len && rp.sample.loop_type == LoopType::None {
            return;
        }
        if rp.sample.data.is_stereo() {
            let (sl, sr) = read_sample_cubic_stereo(&rp.sample, rp.pos);
            let (bl, br) = balance_gains(rp.pan);
            *out_l += sl.clamp(-4.0, 4.0) * rp.volume * bl;
            *out_r += sr.clamp(-4.0, 4.0) * rp.volume * br;
        } else {
            let v = read_sample_cubic(&rp.sample, rp.pos).clamp(-4.0, 4.0);
            let pan = (rp.pan / 255.0).clamp(0.0, 1.0);
            let ang = pan * FRAC_PI_2;
            *out_l += v * rp.volume * ang.cos();
            *out_r += v * rp.volume * ang.sin();
        }
        rp.pos += rp.step;
        if rp.sample.has_valid_loop() {
            let ls = rp.sample.loop_start as f64;
            let ll = rp.sample.loop_length as f64;
            if rp.sample.loop_type == LoopType::Forward && rp.pos >= ls + ll {
                rp.pos = ls + (rp.pos - ls).rem_euclid(ll);
            } else if rp.sample.loop_type == LoopType::PingPong && rp.pos >= ls + 2.0 * ll {
                rp.pos = ls + (rp.pos - ls).rem_euclid(2.0 * ll);
            }
            self.raw_preview = Some(rp);
        } else if rp.pos < len {
            self.raw_preview = Some(rp);
        }
    }

    pub(super) fn mix_preview(&mut self, out_l: &mut f32, out_r: &mut f32) {
        let Some(mut pv) = self.preview else { return };
        let linear = self.module.linear();
        let mix_rate = self.mix_rate;
        let Some(ins) = self
            .module
            .instruments
            .get(pv.instrument.saturating_sub(1) as usize)
        else {
            self.preview = None;
            return;
        };
        let Some(smp) = ins.samples.get(pv.sample_idx) else {
            self.preview = None;
            return;
        };
        if smp.data.is_empty() {
            self.preview = None;
            return;
        }
        let len = smp.frames() as f64;
        if let Some(end) = pv.end_frame {
            if pv.pos >= end {
                self.preview = None;
                return;
            }
        } else if pv.pos >= len && smp.loop_type == LoopType::None {
            self.preview = None;
            return;
        }
        // Advance instrument envelopes and auto-vibrato at tracker tick rate.
        pv.env_acc += 1.0;
        if pv.tick_frames > 0.0 && pv.env_acc >= pv.tick_frames {
            pv.env_acc -= pv.tick_frames;
            if ins.vol_env.enabled() {
                let mut st = EnvEval {
                    tick: pv.vol_env_tick,
                    pos: pv.vol_env_pos,
                };
                let val = eval_envelope(&ins.vol_env, &mut st, false);
                pv.vol_env_tick = st.tick;
                pv.vol_env_pos = st.pos;
                pv.env_vol = val as f32 / 64.0;
                // A non-sustaining/non-looping volume envelope that has run
                // to zero means the preview is silent; end it so the sample
                // playhead stops together with the sound.
                let last = ins.vol_env.points.last().copied();
                let done = !ins.vol_env.sustain_enabled()
                    && !ins.vol_env.loop_enabled()
                    && last.map(|(tick, value)| value == 0 && pv.vol_env_tick >= tick as i32)
                        == Some(true);
                if done {
                    self.preview = None;
                    return;
                }
            } else {
                pv.env_vol = 1.0;
            }
            if ins.pan_env.enabled() {
                let mut st = EnvEval {
                    tick: pv.pan_env_tick,
                    pos: pv.pan_env_pos,
                };
                let val = eval_envelope(&ins.pan_env, &mut st, false);
                pv.pan_env_tick = st.tick;
                pv.pan_env_pos = st.pos;
                let pan_mul = (pv.pan - 128.0).abs() + 128.0;
                pv.env_pan = (pv.pan + (val as f32 - 32.0) * pan_mul / 32.0).clamp(0.0, 255.0);
            } else {
                pv.env_pan = pv.pan;
            }
            let depth = ins.vibrato.depth as u16;
            if depth > 0 {
                if pv.auto_vib_sweep > 0 {
                    let next = pv.auto_vib_amp.saturating_add(pv.auto_vib_sweep);
                    if next > (depth << 8) {
                        pv.auto_vib_amp = depth << 8;
                        pv.auto_vib_sweep = 0;
                    } else {
                        pv.auto_vib_amp = next;
                    }
                }
                pv.auto_vib_pos = pv.auto_vib_pos.wrapping_add(ins.vibrato.rate);
                let pos = pv.auto_vib_pos as usize;
                let val: i32 = match ins.vibrato.kind & 3 {
                    1 => {
                        if pv.auto_vib_pos > 127 {
                            64
                        } else {
                            -64
                        }
                    }
                    2 => ((((pv.auto_vib_pos >> 1) as i32) + 64) & 127) - 64,
                    3 => ((-((pv.auto_vib_pos >> 1) as i32) + 64) & 127) - 64,
                    _ => auto_vib_sine()[pos] as i32,
                };
                let delta = (val * pv.auto_vib_amp as i32) >> 14;
                let period = (pv.base_period + delta).clamp(1, 31999);
                pv.step = period_to_step(period, linear, mix_rate);
            } else {
                pv.step = period_to_step(pv.base_period, linear, mix_rate);
            }
        }
        let gain = pv.volume * pv.env_vol.clamp(0.0, 1.0);
        if smp.data.is_stereo() {
            let (sl, sr) = read_sample_cubic_stereo(smp, pv.pos);
            let (bl, br) = balance_gains(pv.env_pan);
            *out_l += sl.clamp(-4.0, 4.0) * gain * bl;
            *out_r += sr.clamp(-4.0, 4.0) * gain * br;
        } else {
            let v = read_sample_cubic(smp, pv.pos).clamp(-4.0, 4.0);
            let pan = (pv.env_pan / 255.0).clamp(0.0, 1.0);
            let ang = pan * FRAC_PI_2;
            *out_l += v * gain * ang.cos();
            *out_r += v * gain * ang.sin();
        }
        pv.pos += pv.step;
        if let Some(end) = pv.end_frame {
            if pv.pos >= end {
                self.preview = None;
                return;
            }
        } else if smp.has_valid_loop() {
            let ls = smp.loop_start as f64;
            let ll = smp.loop_length as f64;
            match smp.loop_type {
                LoopType::Forward if pv.pos >= ls + ll => {
                    pv.pos = ls + (pv.pos - ls).rem_euclid(ll);
                }
                LoopType::PingPong if pv.pos >= ls + 2.0 * ll => {
                    pv.pos = ls + (pv.pos - ls).rem_euclid(2.0 * ll);
                }
                _ => {}
            }
        }
        self.preview = Some(pv);
    }

    /// Render interleaved stereo float samples. Advances the replayer in real
    /// time according to the current BPM and mix rate.
    pub fn render(&mut self, out: &mut [f32]) {
        let frames = out.len() / 2;
        if frames == 0 {
            return;
        }
        let vis_on = self.vis_active();
        if !self.playing
            && self.preview.is_none()
            && self.raw_preview.is_none()
            && self.sid_preview.is_none()
            && self.acid_preview.is_none()
            && !self.master_fx.has_tail()
            && !self.bus_has_tail()
        {
            if self.stop_tail.is_none() {
                self.limiter.reset();
            }
            let master = self.master_gain();
            for f in 0..frames {
                let (l, r) = self.stop_tail_sample();
                self.last_bus = (l * master, r * master);
                out[f * 2] = self.last_bus.0.clamp(-1.0, 1.0);
                out[f * 2 + 1] = self.last_bus.1.clamp(-1.0, 1.0);
            }
            self.decay_meters(frames);
            self.publish_telemetry();
            return;
        }
        if self.playing && self.paused {
            // Frozen transport: output silence (preview notes may still sound),
            // preserve every timing/sample/envelope state, and let meters decay.
            if self.preview.is_none()
                && self.raw_preview.is_none()
                && self.sid_preview.is_none()
                && self.acid_preview.is_none()
                && !self.master_fx.has_tail()
                && !self.bus_has_tail()
            {
                if self.stop_tail.is_none() {
                    self.limiter.reset();
                }
                let master = self.master_gain();
                for f in 0..frames {
                    let (l, r) = self.stop_tail_sample();
                    self.last_bus = (l * master, r * master);
                    out[f * 2] = self.last_bus.0.clamp(-1.0, 1.0);
                    out[f * 2 + 1] = self.last_bus.1.clamp(-1.0, 1.0);
                }
                self.decay_meters(frames);
                self.publish_telemetry();
                return;
            }
            let mut block_peak = 0.0f32;
            for f in 0..frames {
                let mut l = 0.0f32;
                let mut r = 0.0f32;
                self.mix_preview(&mut l, &mut r);
                self.mix_raw_preview(&mut l, &mut r);
                self.mix_sid_preview(&mut l, &mut r);
                self.mix_acid_preview(&mut l, &mut r);
                let master = self.master_gain();
                let (l, r) = self.process_output(l * master, r * master, &mut block_peak);
                out[f * 2] = l;
                out[f * 2 + 1] = r;
                if vis_on {
                    self.vis.push_output(l, r);
                }
            }
            self.decay_vu();
            self.finish_audio_block(block_peak, frames);
            self.publish_telemetry();
            return;
        }
        self.peak_l = [0.0; MAX_CHANNELS];
        self.peak_r = [0.0; MAX_CHANNELS];
        let mut block_peak = 0.0f32;
        for f in 0..frames {
            if self.playing && self.row_preview.is_some() {
                let expired = if let Some(rp) = self.row_preview.as_mut() {
                    rp.frames_left -= 1.0;
                    rp.frames_left <= 0.0
                } else {
                    false
                };
                if expired {
                    self.end_row_preview();
                }
            }
            if self.playing && !self.paused {
                if self.frames_left <= 0.0 {
                    self.advance_tick();
                    self.frames_left += self.tick_duration_frames();
                }
                if self.playing {
                    let (l, r) = self.mix_frame();
                    let (tl, tr) = self.stop_tail_sample();
                    let (l, r) = (l + tl, r + tr);
                    self.last_bus = (l, r);
                    let (l, r) = self.process_output(l, r, &mut block_peak);
                    out[f * 2] = l;
                    out[f * 2 + 1] = r;
                    self.scope[self.scope_pos] = (l + r) * 0.5;
                    self.scope_pos = (self.scope_pos + 1) % SCOPE_LEN;
                    if vis_on {
                        self.vis.push_output(l, r);
                    }
                    self.frames_left -= 1.0;
                    self.elapsed_seconds += 1.0 / self.mix_rate as f64;
                    continue;
                }
            }
            // Not playing: preview voices may still sound.
            let mut l = 0.0f32;
            let mut r = 0.0f32;
            self.mix_preview(&mut l, &mut r);
            self.mix_raw_preview(&mut l, &mut r);
            self.mix_sid_preview(&mut l, &mut r);
            self.mix_acid_preview(&mut l, &mut r);
            let (tl, tr) = self.stop_tail_sample();
            let master = self.master_gain();
            let (l, r) = (l * master + tl, r * master + tr);
            self.last_bus = (l, r);
            let (l, r) = self.process_output(l, r, &mut block_peak);
            out[f * 2] = l;
            out[f * 2 + 1] = r;
            if vis_on {
                self.vis.push_output(l, r);
            }
        }
        for i in 0..MAX_CHANNELS {
            self.vu_l[i] = self.vu_l[i] * 0.78 + self.peak_l[i] * 0.22;
            self.vu_r[i] = self.vu_r[i] * 0.78 + self.peak_r[i] * 0.22;
        }
        self.finish_audio_block(block_peak, frames);
        self.publish_telemetry();
    }

    pub(super) fn decay_vu(&mut self) {
        for i in 0..MAX_CHANNELS {
            self.vu_l[i] *= 0.8;
            self.vu_r[i] *= 0.8;
        }
    }

    pub(super) fn decay_meters(&mut self, frames: usize) {
        self.decay_vu();
        self.meter_peak *= 0.8;
        self.advance_audio_display(frames);
    }

    /// Slow display decay for the UI silent-clock loop when no audio callback
    /// is running (60 Hz loop, roughly matching one-block decay per ~8 frames).
    pub fn idle_meter_tick(&mut self) {
        self.decay_vu();
        self.meter_peak *= 0.94;
        self.dsp_load *= 0.98;
        let tick_frames = (self.mix_rate / 60).max(1) as usize;
        self.advance_audio_display(tick_frames);
        self.publish_telemetry();
    }
}

pub(super) fn cubic(y0: f32, y1: f32, y2: f32, y3: f32, t: f32) -> f32 {
    let a0 = -0.5 * y0 + 1.5 * y1 - 1.5 * y2 + 0.5 * y3;
    let a1 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let a2 = -0.5 * y0 + 0.5 * y2;
    let a3 = y1;
    ((a0 * t + a1) * t + a2) * t + a3
}

/// Balance law for stereo samples: centre (128) passes both channels
/// unchanged; extremes fade the opposite channel to zero.
#[inline]
fn balance_gains(pan: f32) -> (f32, f32) {
    let d = (pan.clamp(0.0, 255.0) - 128.0) / 127.0;
    let l = if d > 0.0 { (1.0 - d).max(0.0) } else { 1.0 };
    let r = if d < 0.0 { (1.0 + d).max(0.0) } else { 1.0 };
    (l, r)
}

/// Mid/side width matrix. `width` 1.0 is identity, 0.0 mono, 2.0 wide.
#[inline]
fn width_pair(l: f32, r: f32, width: f32) -> (f32, f32) {
    if (width - 1.0).abs() < 1e-6 {
        return (l, r);
    }
    let mid = (l + r) * 0.5;
    let side = (l - r) * 0.5 * width;
    (mid + side, mid - side)
}

/// Cubic mono sample read with forward / ping-pong loop support.
pub(super) fn read_sample_cubic(sample: &Sample, pos: f64) -> f32 {
    let Some(data) = sample.data.mono_slice() else {
        return 0.0;
    };
    let len = data.len();
    if len == 0 || pos < 0.0 {
        return 0.0;
    }
    let loop_valid = sample.has_valid_loop();
    match sample.loop_type {
        LoopType::PingPong if loop_valid => {
            let ls = sample.loop_start as i64;
            let l = sample.loop_length as i64;
            let period = 2 * l;
            let map = |q: i64| -> f32 {
                if q < 0 {
                    return 0.0;
                }
                let idx = if q < ls {
                    q
                } else {
                    let u = (q - ls).rem_euclid(period);
                    let off = if u < l { u } else { period - 1 - u };
                    ls + off
                };
                if idx >= 0 && (idx as usize) < len {
                    data[idx as usize]
                } else {
                    0.0
                }
            };
            let base = pos.floor();
            let frac = (pos - base) as f32;
            let b = base as i64;
            cubic(map(b - 1), map(b), map(b + 1), map(b + 2), frac)
        }
        LoopType::Forward if loop_valid => {
            let ls = sample.loop_start as i64;
            let le = ls + sample.loop_length as i64;
            let ll = sample.loop_length as i64;
            let get = |i: i64| -> f32 {
                if i < 0 {
                    return 0.0;
                }
                let idx = if i >= le {
                    ls + (i - ls).rem_euclid(ll)
                } else {
                    i
                };
                if idx >= 0 && (idx as usize) < len {
                    data[idx as usize]
                } else {
                    0.0
                }
            };
            let base = pos.floor();
            let frac = (pos - base) as f32;
            let b = base as i64;
            cubic(get(b - 1), get(b), get(b + 1), get(b + 2), frac)
        }
        _ => {
            let get = |i: i64| -> f32 {
                if i >= 0 && (i as usize) < len {
                    data[i as usize]
                } else {
                    0.0
                }
            };
            let base = pos.floor();
            let frac = (pos - base) as f32;
            let b = base as i64;
            cubic(get(b - 1), get(b), get(b + 1), get(b + 2), frac)
        }
    }
}

/// Cubic stereo sample read returning `(L, R)` with forward / ping-pong loops.
pub(super) fn read_sample_cubic_stereo(sample: &Sample, pos: f64) -> (f32, f32) {
    let Some(data) = sample.data.stereo_slice() else {
        return (0.0, 0.0);
    };
    let len = data.len() / 2;
    if len == 0 || pos < 0.0 {
        return (0.0, 0.0);
    }
    let frame = |i: usize| (data[i * 2], data[i * 2 + 1]);
    let cubic_lr = |a: (f32, f32), b: (f32, f32), c: (f32, f32), d: (f32, f32), t: f32| {
        (cubic(a.0, b.0, c.0, d.0, t), cubic(a.1, b.1, c.1, d.1, t))
    };
    let loop_valid = sample.has_valid_loop();
    match sample.loop_type {
        LoopType::PingPong if loop_valid => {
            let ls = sample.loop_start as i64;
            let l = sample.loop_length as i64;
            let period = 2 * l;
            let map = |q: i64| -> (f32, f32) {
                if q < 0 {
                    return (0.0, 0.0);
                }
                let idx = if q < ls {
                    q
                } else {
                    let u = (q - ls).rem_euclid(period);
                    let off = if u < l { u } else { period - 1 - u };
                    ls + off
                };
                if idx >= 0 && (idx as usize) < len {
                    frame(idx as usize)
                } else {
                    (0.0, 0.0)
                }
            };
            let base = pos.floor();
            let frac = (pos - base) as f32;
            let b = base as i64;
            cubic_lr(map(b - 1), map(b), map(b + 1), map(b + 2), frac)
        }
        LoopType::Forward if loop_valid => {
            let ls = sample.loop_start as i64;
            let le = ls + sample.loop_length as i64;
            let ll = sample.loop_length as i64;
            let get = |i: i64| -> (f32, f32) {
                if i < 0 {
                    return (0.0, 0.0);
                }
                let idx = if i >= le {
                    ls + (i - ls).rem_euclid(ll)
                } else {
                    i
                };
                if idx >= 0 && (idx as usize) < len {
                    frame(idx as usize)
                } else {
                    (0.0, 0.0)
                }
            };
            let base = pos.floor();
            let frac = (pos - base) as f32;
            let b = base as i64;
            cubic_lr(get(b - 1), get(b), get(b + 1), get(b + 2), frac)
        }
        _ => {
            let get = |i: i64| -> (f32, f32) {
                if i >= 0 && (i as usize) < len {
                    frame(i as usize)
                } else {
                    (0.0, 0.0)
                }
            };
            let base = pos.floor();
            let frac = (pos - base) as f32;
            let b = base as i64;
            cubic_lr(get(b - 1), get(b), get(b + 1), get(b + 2), frac)
        }
    }
}

/// Stereo TPT state-variable low-pass with Butterworth damping (Q = 0.707).
/// `cutoff_pct` is 0..=100 mapped exponentially over 30 Hz..20 kHz.
#[inline]
fn channel_lowpass(
    st: &mut ChannelFilterState,
    l: f32,
    r: f32,
    cutoff_pct: f32,
    sr: f32,
) -> (f32, f32) {
    let pct = cutoff_pct.clamp(0.0, 100.0);
    let fc = (30.0f32 * (20_000.0f32 / 30.0f32).powf(pct / 100.0)).min(sr * 0.45);
    let g = (std::f32::consts::PI * fc / sr).tan();
    let k = std::f32::consts::SQRT_2;
    let a1 = 1.0 / (1.0 + g * (g + k));
    let a2 = g * a1;
    let a3 = g * a2;
    let l = svf_lowpass(l, &mut st.ic1_l, &mut st.ic2_l, a1, a2, a3);
    let r = svf_lowpass(r, &mut st.ic1_r, &mut st.ic2_r, a1, a2, a3);
    (l, r)
}

#[inline]
fn svf_lowpass(x: f32, ic1: &mut f32, ic2: &mut f32, a1: f32, a2: f32, a3: f32) -> f32 {
    let v3 = x - *ic2;
    let v1 = a1 * *ic1 + a2 * v3;
    let v2 = *ic2 + a2 * *ic1 + a3 * v3;
    let n1 = 2.0 * v1 - *ic1;
    let n2 = 2.0 * v2 - *ic2;
    *ic1 = if n1.is_finite() { n1 } else { 0.0 };
    *ic2 = if n2.is_finite() { n2 } else { 0.0 };
    if v2.is_finite() {
        v2
    } else {
        0.0
    }
}
