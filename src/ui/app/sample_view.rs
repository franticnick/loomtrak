//! Sample Editor view state: waveform zoom/scroll and inspector tab.

use super::*;

impl App {
    pub fn reset_sample_view(&mut self) {
        self.sample_zoom = 1;
        self.sample_view_start = 0;
    }

    fn sample_current_len(&self) -> usize {
        let ins_idx = (self.selected_instrument.max(1) - 1) as usize;
        let eng = self.lock();
        eng.module
            .instruments
            .get(ins_idx)
            .and_then(|ins| ins.samples.get(self.selected_sample))
            .map(|s| s.frames())
            .unwrap_or(0)
    }

    /// Visible absolute frame range `(start, end)` for the current zoom/scroll.
    pub fn sample_view_range(&self, len: usize) -> (usize, usize) {
        if len == 0 {
            return (0, 0);
        }
        let zoom = self.sample_zoom.max(1);
        let span = sample_zoom_span(len, zoom);
        let start = self.sample_view_start.min(len - span);
        (start, start + span)
    }

    pub fn sample_zoom_step(&mut self, delta: i32) {
        let len = self.sample_current_len();
        if len == 0 {
            self.reset_sample_view();
            return;
        }
        let (vs, ve) = self.sample_view_range(len);
        let center = if ve > vs { (vs + ve) / 2 } else { 0 };
        let cur_idx = SAMPLE_ZOOM_STEPS
            .iter()
            .position(|&z| z == self.sample_zoom.max(1))
            .unwrap_or(0);
        let next_idx =
            (cur_idx as i32 + delta).clamp(0, SAMPLE_ZOOM_STEPS.len() as i32 - 1) as usize;
        let zoom = SAMPLE_ZOOM_STEPS[next_idx];
        let span = sample_zoom_span(len, zoom);
        let max_start = len.saturating_sub(span);
        self.sample_zoom = zoom;
        self.sample_view_start = center.saturating_sub(span / 2).min(max_start);
        let (s, e) = self.sample_view_range(len);
        self.set_status(format!(
            "Waveform zoom {}x - frames {}..{} ({} visible)",
            zoom,
            s,
            e,
            e - s
        ));
    }

    pub fn sample_zoom_fit(&mut self) {
        self.reset_sample_view();
        let len = self.sample_current_len();
        if len > 0 {
            self.set_status(format!("Waveform zoom: fit whole sample ({} frames)", len));
        } else {
            self.set_status("Waveform zoom: fit");
        }
    }

    pub fn sample_scroll_frames(&mut self, delta: i32) {
        let len = self.sample_current_len();
        if len == 0 {
            return;
        }
        let (vs, ve) = self.sample_view_range(len);
        let span = ve.saturating_sub(vs).max(1);
        let max_start = len.saturating_sub(span);
        if max_start == 0 {
            self.sample_view_start = 0;
            return;
        }
        let next = (vs as i64 + delta as i64).clamp(0, max_start as i64) as usize;
        if next != self.sample_view_start {
            self.sample_view_start = next;
            let (s, e) = self.sample_view_range(len);
            self.set_status(format!(
                "Waveform view: frames {}..{} (zoom {}x)",
                s,
                e,
                self.sample_zoom.max(1)
            ));
        }
    }

    pub fn sample_scroll_view(&mut self, steps: i32) {
        let len = self.sample_current_len();
        if len == 0 {
            return;
        }
        let (vs, ve) = self.sample_view_range(len);
        let span = ve.saturating_sub(vs).max(1);
        let step = ((span / 4) as i32).max(1);
        self.sample_scroll_frames(steps.saturating_mul(step));
    }

    pub fn sample_set_tab(&mut self, idx: usize) {
        self.sample_tab = SampleTab::from_index(idx);
        self.selected_field = None;
        self.num_edit = None;
    }
}
