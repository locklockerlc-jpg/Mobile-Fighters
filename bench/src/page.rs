//! What is drawn: the mod's own screen, and the line on top while a run goes on.
use crate::device::heat;
use crate::plan::SEED;
use crate::report::{Past, Report};
use mod_api::DrawContext;

pub const WHITE: u32 = 0xFFFF_FFFF;
const SOFT: u32 = 0xFFB9_C4D0;
const DIM: u32 = 0xFF8A_96A3;
const ACCENT: u32 = 0xFF6F_D3FF;
const WARN: u32 = 0xFFFF_C861;
const PLATE: u32 = 0xE610_1820;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Start,
    Scenes,
    World,
    Phone,
    Runs,
}

pub const TABS: [(Tab, &str); 5] =
    [(Tab::Start, "Start"), (Tab::Scenes, "Scenes"), (Tab::World, "World"), (Tab::Phone, "Phone"), (Tab::Runs, "Runs")];

/// Where things are on a screen of this size.
pub struct Layout {
    /// The middle column, as wide as is good to read.
    pub x: f32,
    pub w: f32,
    pub tabs: [[f32; 4]; 5],
    /// What the page is about goes between these.
    pub top: f32,
    pub end: f32,
    /// Copy, and Done.
    pub foot: [[f32; 4]; 2],
}

pub fn layout([w, h]: [f32; 2]) -> Layout {
    let wide = (w - 12.0).min(400.0).floor();
    let x = ((w - wide) / 2.0).floor();
    let each = ((wide - 8.0) / 5.0).floor();
    let half = ((wide - 4.0) / 2.0).floor();
    Layout {
        x,
        w: wide,
        tabs: std::array::from_fn(|i| [x + (each + 2.0) * i as f32, 4.0, each, 20.0]),
        top: 28.0,
        end: h - 28.0,
        foot: [[x, h - 24.0, half, 20.0], [x + half + 4.0, h - 24.0, half, 20.0]],
    }
}

/// The three buttons that start a run, under one another, with room for a line about each.
pub fn starts(l: &Layout) -> [[f32; 4]; 3] {
    std::array::from_fn(|i| [l.x, l.top + 22.0 + i as f32 * 26.0, 110.0, 20.0])
}

pub struct Page<'a> {
    pub tab: Tab,
    pub report: Option<&'a Report>,
    /// The same of an earlier game, in words.
    pub last: Option<&'a str>,
    pub past: &'a [Past],
    /// Why a run cannot start here, if it cannot.
    pub trouble: Option<&'a str>,
    pub note: Option<&'a str>,
}

/// Writes lines from the top down, each as large as fits.
struct Pen<'a, 'b> {
    draw: &'a mut (dyn DrawContext + 'b),
    x: f32,
    w: f32,
    y: f32,
    end: f32,
}

impl Pen<'_, '_> {
    /// `text` at `x`, no wider than `w`.
    fn fit(&mut self, text: &str, x: f32, w: f32, scale: f32, color: u32) {
        let wide = self.draw.text_width(text) * scale;
        let scale = if wide > w { scale * w / wide } else { scale };
        self.draw.text_scaled(text, [x, self.y], scale, color, true);
    }

    /// `text` that ends at `right`.
    fn right(&mut self, text: &str, right: f32, scale: f32, color: u32) {
        let wide = self.draw.text_width(text) * scale;
        self.draw.text_scaled(text, [right - wide, self.y], scale, color, true);
    }

    /// `text` in lines no wider than `w`.
    fn broken(&self, text: &str, w: f32, scale: f32) -> Vec<String> {
        let mut lines = vec![String::new()];
        for word in text.split(' ') {
            let last = lines.last_mut().expect("there is always one");
            let longer = if last.is_empty() { word.to_owned() } else { format!("{last} {word}") };
            if !last.is_empty() && self.draw.text_width(&longer) * scale > w {
                lines.push(word.to_owned());
            } else {
                *last = longer;
            }
        }
        lines
    }

    /// `text` over as many lines as it needs.
    fn wrap(&mut self, text: &str, scale: f32, color: u32) {
        for line in self.broken(text, self.w, scale) {
            self.line(&line, scale, color);
        }
    }

    fn line(&mut self, text: &str, scale: f32, color: u32) {
        if self.y + 8.0 * scale <= self.end {
            self.fit(text, self.x, self.w, scale, color);
        }
        self.y += (10.0 * scale).ceil();
    }
}

pub fn draw(draw: &mut dyn DrawContext, page: &Page<'_>) {
    let size = draw.size();
    let l = layout(size);
    draw.fill([l.x - 4.0, l.top - 2.0, l.w + 8.0, l.end - l.top + 2.0], PLATE);
    // The tab that is open.
    if let Some(i) = TABS.iter().position(|(t, _)| *t == page.tab) {
        let [x, y, w, h] = l.tabs[i];
        draw.fill([x, y + h, w, 2.0], ACCENT);
    }
    let mut pen = Pen { draw, x: l.x, w: l.w, y: l.top + 3.0, end: l.end };
    match (page.tab, page.report) {
        (Tab::Start, _) => start(&mut pen, page, &l),
        (Tab::Runs, _) => runs(&mut pen, page.past),
        (Tab::Scenes, None) if page.last.is_some() => {
            // Two columns where one is not enough.
            let words = page.last.unwrap_or_default();
            let rows = (((pen.end - pen.y) / 8.0) as usize).max(1);
            let all = |pen: &Pen<'_, '_>, w: f32| -> Vec<String> {
                // A line that is a little too long is written smaller, and only a longer one is broken.
                let fits = |l: &str| pen.draw.text_width(l) * 0.7 <= w * 1.25;
                let lines = words.lines().filter(|l| !l.is_empty());
                lines.flat_map(|l| if fits(l) { vec![l.to_owned()] } else { pen.broken(l, w, 0.7) }).collect()
            };
            let (mut w, mut lines) = (l.w, all(&pen, l.w));
            if lines.len() > rows {
                w = l.w / 2.0 - 3.0;
                lines = all(&pen, w);
            }
            let top = pen.y;
            for (i, line) in lines.iter().take(rows * 2).enumerate() {
                pen.y = top + (i % rows) as f32 * 8.0;
                pen.fit(line, l.x + (i / rows) as f32 * (w + 6.0), w, 0.7, if i < 2 { WHITE } else { SOFT });
            }
        }
        (_, None) => pen.wrap("Nothing measured yet. Press Start, and choose a run.", 1.0, SOFT),
        (Tab::Scenes, Some(r)) => scenes(&mut pen, r),
        (Tab::World, Some(r)) => {
            pairs(&mut pen, "The world", &r.world());
            pen.y += 4.0;
            for finding in r.findings() {
                pen.wrap(&finding, 0.8, WARN);
            }
        }
        (Tab::Phone, Some(r)) => phone(&mut pen, r),
    }
}

fn start(pen: &mut Pen<'_, '_>, page: &Page<'_>, l: &Layout) {
    pen.line("Starling Bench", 1.2, ACCENT);
    let about = [
        ["Four flights: frame rate and its lows.", "About 2 to 4 minutes."],
        ["Phone, new land, flights, rain, mobs,", "particles, blocks. About 5 to 10 minutes."],
        ["The same view, over and over, to see what", "heat does. 10 minutes."],
    ];
    for ([x, y, w, _], lines) in starts(l).into_iter().zip(about) {
        for (i, line) in lines.into_iter().enumerate() {
            pen.y = y + 2.0 + i as f32 * 9.0;
            pen.fit(line, x + w + 6.0, l.w - w - 6.0, 0.8, SOFT);
        }
    }
    pen.y = starts(l)[2][1] + 25.0;
    if let Some(trouble) = page.trouble {
        pen.wrap(trouble, 0.9, WARN);
        return;
    }
    if let Some(note) = page.note {
        pen.wrap(note, 0.9, WARN);
    }
    let advice = format!(
        "Best in a creative world of its own with the seed {SEED}. Close other apps, and let the phone cool down first. \
         The game flies by itself: do not touch it. Opening the menu stops it. Then you, the time and the weather are put back."
    );
    pen.wrap(&advice, 0.8, DIM);
}

fn scenes(pen: &mut Pen<'_, '_>, r: &Report) {
    let head = format!("{:.0} FPS", r.average());
    pen.fit(&head, pen.x, pen.w * 0.5, 1.8, WHITE);
    let wide = pen.draw.text_width(&head) * 1.8;
    let (x, w) = (pen.x + wide + 8.0, pen.w - wide - 8.0);
    pen.fit(&format!("1% low {:.0} FPS", r.low()), x, w, 1.0, ACCENT);
    pen.y += 9.0;
    pen.fit(&format!("{}: {}", r.device(), r.settings()), x, w, 0.75, DIM);
    pen.y += 10.0;

    let columns = [0.50, 0.66, 0.84, 1.0].map(|at| pen.x + pen.w * at);
    for (name, right) in ["FPS", "1% low", "slowest", "tick"].into_iter().zip(columns) {
        pen.right(name, right, 0.8, DIM);
    }
    pen.y += 9.0;
    let rows: Vec<[String; 5]> = if let Some(s) = r.scene("heat") {
        // The turns that fit, evenly picked, the last among them.
        let room = (((pen.end - pen.y) / 9.0) as usize).saturating_sub(1).max(2);
        let step = s.turns.len().div_ceil(room).max(1);
        let picked = s.turns.iter().enumerate().skip((s.turns.len() + step - 1) % step).step_by(step);
        picked
            .map(|(i, t)| {
                let at = format!("After {}:{:02}", i.div_ceil(2), (i + 1) % 2 * 30);
                [at, format!("{:.0}", t.rate), format!("{:.0}", t.low), format!("{:.0} ms", t.max), String::new()]
            })
            .collect()
    } else {
        let timed = r.scenes.iter().filter(|s| s.stage.seconds > 0.0);
        timed
            .filter_map(|s| {
                let (f, tick) = (s.frames.as_ref()?, s.ticks.as_ref().map(|t| format!("{:.1} ms", t.mean)));
                let name = if s.loaded { s.stage.name.to_owned() } else { format!("{} *", s.stage.name) };
                Some([name, format!("{:.0}", f.rate), format!("{:.0}", f.low), format!("{:.0} ms", f.max), tick.unwrap_or_default()])
            })
            .collect()
    };
    for (i, [name, cells @ ..]) in rows.iter().enumerate() {
        if i % 2 == 0 {
            pen.draw.fill([pen.x - 2.0, pen.y - 1.0, pen.w + 4.0, 9.0], 0x18FF_FFFF);
        }
        pen.fit(name, pen.x, pen.w * 0.34, 0.8, WHITE);
        for (j, (cell, right)) in cells.iter().zip(columns).enumerate() {
            pen.right(cell, right, 0.8, if j == 0 { WHITE } else { SOFT });
        }
        pen.y += 9.0;
    }
    pen.y += 3.0;
    for finding in r.findings() {
        pen.wrap(&finding, 0.75, WARN);
    }
}

fn pairs(pen: &mut Pen<'_, '_>, title: &str, all: &[(&'static str, String)]) {
    pen.line(title, 1.0, ACCENT);
    pen.y += 1.0;
    for (name, value) in all {
        if pen.y + 8.0 > pen.end {
            return;
        }
        pen.fit(name, pen.x, pen.w * 0.42, 0.85, SOFT);
        pen.fit(value, pen.x + pen.w * 0.44, pen.w * 0.56, 0.85, WHITE);
        pen.y += 10.0;
    }
    if all.is_empty() {
        pen.wrap("Not measured in this run. \"Everything\" has it.", 0.85, SOFT);
    }
}

fn phone(pen: &mut Pen<'_, '_>, r: &Report) {
    let about = &r.conditions.about;
    let more: Vec<_> = [&about.chip, &about.system].into_iter().flatten().cloned().collect();
    let title = if more.is_empty() { r.device() } else { format!("{} ({})", r.device(), more.join(", ")) };
    pairs(pen, &title, &r.numbers());
    if r.hottest().is_none() {
        pen.y += 2.0;
        pen.wrap("This device does not tell its heat.", 0.75, DIM);
    }
}

fn runs(pen: &mut Pen<'_, '_>, past: &[Past]) {
    pen.line("Your runs, the newest first", 1.0, ACCENT);
    pen.y += 1.0;
    if past.is_empty() {
        pen.wrap("None yet.", 0.85, SOFT);
    }
    for (i, p) in past.iter().enumerate() {
        if pen.y + 17.0 > pen.end {
            return;
        }
        // Against the run before it of the same kind.
        let earlier = past[i + 1..].iter().find(|q| q.mode == p.mode && q.average > 0.0);
        let change = earlier.map(|q| format!(" ({:+.0}%)", (p.average / q.average - 1.0) * 100.0)).unwrap_or_default();
        let when = format!("{} {}", p.created.get(5..10).unwrap_or(""), p.created.get(11..16).unwrap_or(""));
        pen.fit(&format!("{}: {:.0} FPS{change}, 1% low {:.0}", p.mode, p.average, p.low), pen.x, pen.w * 0.76, 0.85, WHITE);
        pen.right(&when, pen.x + pen.w, 0.75, DIM);
        pen.y += 9.0;
        pen.fit(&p.settings, pen.x, pen.w, 0.7, DIM);
        pen.y += 9.0;
    }
}

/// What the line on top says while a run goes on.
pub struct Going {
    pub scene: (usize, usize),
    pub name: &'static str,
    pub doing: String,
    pub rate: Option<f64>,
    pub heat: Option<i32>,
}

pub fn going(draw: &mut dyn DrawContext, g: &Going) {
    let [w, _] = draw.size();
    let rate = g.rate.map(|r| format!("{r:.0} FPS")).unwrap_or_default();
    let warm = g.heat.filter(|h| *h > 0).map(|h| format!(", heat {}", heat(h))).unwrap_or_default();
    let lines = [
        format!("{}/{} {}   {rate}", g.scene.0, g.scene.1, g.name),
        format!("{}{warm}. Open the menu to stop.", g.doing),
    ];
    let wide = draw.text_width(&lines[0]).max(draw.text_width(&lines[1]) * 0.8) + 12.0;
    let x = ((w - wide) / 2.0).floor();
    draw.fill([x, 2.0, wide, 23.0], 0xA010_1820);
    draw.text(&lines[0], [x + 6.0, 5.0], WHITE, true);
    draw.text_scaled(&lines[1], [x + 6.0, 15.0], 0.8, SOFT, true);
}

/// A word to the player after the run, over the game.
pub fn note(draw: &mut dyn DrawContext, text: &str) {
    let [w, _] = draw.size();
    let wide = draw.text_width(text).min(w - 20.0) + 12.0;
    let x = ((w - wide) / 2.0).floor();
    draw.fill([x, 2.0, wide, 14.0], 0xC010_1820);
    draw.text(text, [x + 6.0, 5.0], WARN, true);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_all_fits_on_a_small_phone() {
        for size in [[320.0, 180.0], [427.0, 240.0], [480.0, 216.0], [640.0, 360.0]] {
            let l = layout(size);
            let all = l.tabs.iter().chain(&l.foot);
            for [x, y, w, h] in all.copied().chain(starts(&l)) {
                assert!(x >= 0.0 && y >= 0.0 && x + w <= size[0] && y + h <= size[1], "{size:?}");
                assert!(w >= 40.0 && h >= 20.0, "too small to touch");
            }
            assert!(starts(&l)[2][1] + 20.0 < l.end);
        }
    }
}
