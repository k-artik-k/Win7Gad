use std::collections::HashMap;
use serde_json::Value;

use crate::gadgets::canvas::{pt_in_rect, Align, Canvas, FontWeight};
use crate::gadgets::{Gadget, GadgetAction, MouseBtn, MousePoint};
use crate::services::ServiceSnapshot;
use crate::theme::rgba;
use crate::win32::dialogs::{GadgetCategory, SettingField, SettingKind};

pub struct PuzzleGadget {
    picture_idx: usize,
    // 16 positions holding 0..14 tile indices or 15 = empty slot
    board: [u8; 16],
    moves: u32,
    show_hint: bool,
    solved: bool,
}

impl PuzzleGadget {
    pub fn new() -> Self {
        let mut p = Self {
            picture_idx: 1,
            board: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
            moves: 0,
            show_hint: false,
            solved: false,
        };
        p.shuffle();
        p
    }

    fn shuffle(&mut self) {
        self.board = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
        // Perform deterministic guaranteed-solvable pseudo-random legal slides from solved state
        let mut empty = 15usize;
        let mut seed: u64 = 0x9E37_79B9_7F4A_7C15 ^ (self.moves as u64 + self.picture_idx as u64 * 17);
        let mut prev = 99usize;
        for _ in 0..85 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let r = empty / 4;
            let col = empty % 4;
            let mut nbs = Vec::with_capacity(4);
            if r > 0 { nbs.push(empty - 4); }
            if r < 3 { nbs.push(empty + 4); }
            if col > 0 { nbs.push(empty - 1); }
            if col < 3 { nbs.push(empty + 1); }
            nbs.retain(|&n| n != prev);
            let pick = nbs[((seed >> 32) as usize) % nbs.len()];
            self.board.swap(empty, pick);
            prev = empty;
            empty = pick;
        }
        self.moves = 0;
        self.solved = false;
        self.show_hint = false;
    }

    fn pic_key(&self) -> String {
        if self.picture_idx == 0 {
            "puzzle_daisies".to_string()
        } else {
            format!("puzzle_{}", self.picture_idx.clamp(1, 11))
        }
    }

    fn try_slide(&mut self, cell: usize) -> bool {
        let Some(empty) = self.board.iter().position(|&v| v == 15) else {
            return false;
        };
        let r1 = (cell / 4) as i32;
        let c1 = (cell % 4) as i32;
        let r2 = (empty / 4) as i32;
        let c2 = (empty % 4) as i32;
        if (r1 - r2).abs() + (c1 - c2).abs() == 1 {
            self.board.swap(cell, empty);
            self.moves += 1;
            self.solved = self.board == [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
            return true;
        }
        false
    }
}

impl Gadget for PuzzleGadget {
    fn id(&self) -> &'static str {
        "puzzle"
    }
    fn name(&self) -> &'static str {
        "Picture Puzzle"
    }
    fn description(&self) -> &'static str {
        "Arrange the 15 picture tiles into order to solve the classic wooden slide puzzle."
    }
    fn category(&self) -> GadgetCategory {
        GadgetCategory::Classic
    }
    fn icon_key(&self) -> &'static str {
        "icon_puzzle"
    }
    fn default_size(&self) -> (f32, f32) {
        (146.0, 155.0)
    }
    fn expanded_size(&self) -> Option<(f32, f32)> {
        Some((196.0, 208.0))
    }
    fn tick_interval_ms(&self) -> u32 {
        60000
    }

    fn apply_settings(&mut self, s: &HashMap<String, Value>) {
        if let Some(v) = s.get("picture").and_then(|v| v.as_str()) {
            if let Ok(idx) = v.parse::<usize>() {
                self.picture_idx = idx.min(11);
            }
        }
    }

    fn export_settings(&self) -> HashMap<String, Value> {
        let mut m = HashMap::new();
        m.insert("picture".into(), Value::String(self.picture_idx.to_string()));
        m
    }

    fn settings_schema(&self) -> Vec<SettingField> {
        let opts: Vec<(String, String)> = (0..=11)
            .map(|i| {
                let lbl = if i == 0 {
                    "Yellow Daisies".to_string()
                } else {
                    format!("Win7 Classic Scene #{}", i)
                };
                (i.to_string(), lbl)
            })
            .collect();
        vec![SettingField {
            key: "picture".into(),
            label: "Puzzle Artwork".into(),
            kind: SettingKind::Select { options: opts },
            value: Value::String(self.picture_idx.to_string()),
        }]
    }

    fn on_mouse_down(
        &mut self,
        pt: MousePoint,
        btn: MouseBtn,
        w: f32,
        h: f32,
        _snap: &ServiceSnapshot,
    ) -> GadgetAction {
        if btn != MouseBtn::Left {
            return GadgetAction::None;
        }
        let scale = w / 130.0;
        if pt_in_rect(pt.x, pt.y, 12.0 * scale, 4.0 * scale, 18.0 * scale, 16.0 * scale) {
            self.shuffle();
            return GadgetAction::Redraw;
        }
        if pt_in_rect(pt.x, pt.y, 34.0 * scale, 4.0 * scale, 18.0 * scale, 16.0 * scale) {
            self.show_hint = !self.show_hint;
            return GadgetAction::Redraw;
        }
        if self.show_hint {
            self.show_hint = false;
            return GadgetAction::Redraw;
        }

        let gx = 11.0 * scale;
        let gy = 19.0 * (h / 138.0);
        let gs = 108.0 * scale;
        if pt_in_rect(pt.x, pt.y, gx, gy, gs, gs) {
            let cell_sz = gs / 4.0;
            let col = ((pt.x - gx) / cell_sz).floor().clamp(0.0, 3.0) as usize;
            let row = ((pt.y - gy) / cell_sz).floor().clamp(0.0, 3.0) as usize;
            if self.try_slide(row * 4 + col) {
                return GadgetAction::Redraw;
            }
        }
        GadgetAction::None
    }

    fn render(
        &self,
        c: &mut Canvas,
        _snap: &ServiceSnapshot,
        w: f32,
        h: f32,
        hovered: bool,
        _focused: bool,
    ) {
        let sx = w / 130.0;
        let sy = h / 138.0;
        c.draw_bitmap("puzzle_bg", 0.0, 0.0, w, h, 1.0);

        // Top wooden bar buttons: Shuffle + Hint + Move count
        c.draw_bitmap(
            if hovered { "puzzle_shuffle_over" } else { "puzzle_shuffle_up" },
            12.0 * sx,
            4.0 * sy,
            14.0 * sx,
            14.0 * sy,
            1.0,
        );
        c.draw_bitmap(
            if hovered { "puzzle_hint_over" } else { "puzzle_hint_up" },
            30.0 * sx,
            4.0 * sy,
            14.0 * sx,
            14.0 * sy,
            1.0,
        );
        c.draw_text(
            &format!("{} moves", self.moves),
            48.0 * sx,
            3.0 * sy,
            72.0 * sx,
            16.0 * sy,
            9.5,
            FontWeight::SemiBold,
            Align::Right,
            rgba(255, 244, 224, 0.94),
            true,
        );

        let key = self.pic_key();
        let gx = 11.0 * sx;
        let gy = 19.0 * sy;
        let tile_dst = (108.0 * sx) / 4.0;
        let src_dim = if self.picture_idx == 0 { 130.0 } else { 108.0 };
        let src_tile = src_dim / 4.0;

        if self.show_hint || self.solved {
            c.draw_bitmap(&key, gx, gy, 108.0 * sx, 108.0 * sy, 1.0);
            if self.solved {
                c.fill_rounded_rect(gx + 10.0, gy + 42.0, 108.0 * sx - 20.0, 24.0, 3.0, rgba(14, 24, 34, 0.85));
                c.draw_text("Solved!", gx, gy + 42.0, 108.0 * sx, 24.0, 12.0, FontWeight::Bold, Align::Center, rgba(130, 240, 145, 1.0), true);
            }
            return;
        }

        for (pos, &piece) in self.board.iter().enumerate() {
            if piece == 15 {
                continue;
            }
            let dr = (pos / 4) as f32;
            let dc = (pos % 4) as f32;
            let sr = (piece / 4) as f32;
            let sc = (piece % 4) as f32;
            let dx = gx + dc * tile_dst;
            let dy = gy + dr * tile_dst;
            c.draw_bitmap_src(
                &key,
                sc * src_tile,
                sr * src_tile,
                src_tile,
                src_tile,
                dx,
                dy,
                tile_dst - 0.5,
                tile_dst - 0.5,
                1.0,
            );
            c.draw_bitmap("puzzle_tile_bezel", dx, dy, tile_dst - 0.5, tile_dst - 0.5, 0.90);
        }
    }
}
