use std::collections::BTreeMap;

use pdf_writer::types::{CidFontType, FontFlags, LineCapStyle, LineJoinStyle, SystemInfo, UnicodeCmap};
use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, Str, TextStr};
use skrifa::instance::{LocationRef, Size};
use skrifa::{FontRef, MetadataProvider};

pub const PAGE_W: f32 = 595.276;
pub const PAGE_H: f32 = 841.89;

pub fn mm(v: f32) -> f32 {
    v * 72.0 / 25.4
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord, Hash)]
pub enum Face {
    Regular,
    Medium,
    Strong,
    Mono,
    MonoBold,
    Cjk,
}

impl Face {
    pub const ALL: [Face; 6] = [Face::Regular, Face::Medium, Face::Strong, Face::Mono, Face::MonoBold, Face::Cjk];

    pub fn file(self) -> &'static str {
        match self {
            Face::Regular => "Inter-Regular.ttf",
            Face::Medium => "Inter-Medium.ttf",
            Face::Strong => "Inter-SemiBold.ttf",
            Face::Mono => "JetBrainsMono-Regular.ttf",
            Face::MonoBold => eravon_ui::fonts::MONO_BOLD_FILE,
            Face::Cjk => eravon_ui::house::CJK_FILE,
        }
    }

    fn ps(self) -> &'static str {
        match self {
            Face::Regular => "Inter-Regular",
            Face::Medium => "Inter-Medium",
            Face::Strong => "Inter-SemiBold",
            Face::Mono => "JetBrainsMono-Regular",
            Face::MonoBold => "JetBrainsMono-Bold",
            Face::Cjk => "NotoSansSC-Regular",
        }
    }

    fn cff(self) -> bool {
        self == Face::Cjk
    }

    fn tag(self) -> &'static str {
        match self {
            Face::Regular => "ERVAAA",
            Face::Medium => "ERVAAB",
            Face::Strong => "ERVAAC",
            Face::Mono => "ERVAAD",
            Face::MonoBold => "ERVAAE",
            Face::Cjk => "ERVAAF",
        }
    }
}

struct Loaded {
    bytes: &'static [u8],
    font: FontRef<'static>,
    upem: f32,
}

pub struct Fonts {
    loaded: Vec<(Face, Loaded)>,
}

impl Fonts {
    pub fn load() -> Result<Fonts, String> {
        let mut loaded = Vec::with_capacity(Face::ALL.len());
        for f in Face::ALL {
            let bytes = eravon_ui::fonts::embedded(f.file()).ok_or_else(|| format!("{} 不在本件里", f.file()))?;
            let font = FontRef::from_index(bytes, 0).map_err(|e| format!("{} 读不成:{e}", f.file()))?;
            let upem = f32::from(font.metrics(Size::unscaled(), LocationRef::default()).units_per_em.max(1));
            loaded.push((f, Loaded { bytes, font, upem }));
        }
        Ok(Fonts { loaded })
    }

    fn of(&self, f: Face) -> &Loaded {
        &self.loaded.iter().find(|(x, _)| *x == f).expect("每一面都已装上").1
    }

    pub fn glyph(&self, f: Face, c: char) -> Option<u16> {
        let gid = self.of(f).font.charmap().map(c)?.to_u32();
        u16::try_from(gid).ok().filter(|g| *g != 0)
    }

    pub fn advance(&self, f: Face, gid: u16) -> f32 {
        let l = self.of(f);
        l.font.glyph_metrics(Size::unscaled(), LocationRef::default()).advance_width(skrifa::GlyphId::new(u32::from(gid))).unwrap_or(0.0) / l.upem
    }

    pub fn resolve(&self, primary: Face, c: char) -> (Face, u16) {
        if let Some(g) = self.glyph(primary, c) {
            return (primary, g);
        }
        if let Some(g) = self.glyph(Face::Cjk, c) {
            return (Face::Cjk, g);
        }
        if let Some(g) = self.glyph(primary, '?') {
            return (primary, g);
        }
        (primary, 0)
    }
}

pub type Rgb = [f32; 3];

pub fn rgb(hex: u32) -> Rgb {
    [((hex >> 16) & 0xff) as f32 / 255.0, ((hex >> 8) & 0xff) as f32 / 255.0, (hex & 0xff) as f32 / 255.0]
}

#[derive(Clone, Debug)]
pub enum Op {
    Text { face: Face, size: f32, x: f32, y: f32, ink: Rgb, spacing: f32, glyphs: Vec<u16> },
    Line { x1: f32, y1: f32, x2: f32, y2: f32, width: f32, ink: Rgb },
    Check { x: f32, y: f32, size: f32, ink: Rgb },
}

#[derive(Clone, Debug, Default)]
pub struct Page {
    pub ops: Vec<Op>,
}

pub struct Doc {
    pub fonts: Fonts,
    pub pages: Vec<Page>,
    used: BTreeMap<Face, BTreeMap<u16, char>>,
}

impl Doc {
    pub fn new(fonts: Fonts) -> Doc {
        Doc { fonts, pages: vec![Page::default()], used: BTreeMap::new() }
    }

    pub fn new_page(&mut self) {
        self.pages.push(Page::default());
    }

    pub fn text_on(&mut self, page: usize, primary: Face, size: f32, spacing: f32, x: f32, y: f32, ink: Rgb, text: &str) -> f32 {
        let mut runs: Vec<(Face, f32, Vec<u16>)> = Vec::new();
        let mut at = x;
        for c in text.chars() {
            let (face, gid) = self.fonts.resolve(primary, c);
            self.used.entry(face).or_default().entry(gid).or_insert(c);
            let adv = self.fonts.advance(face, gid) * size + spacing;
            match runs.last_mut() {
                Some((f, _, g)) if *f == face => g.push(gid),
                _ => runs.push((face, at, vec![gid])),
            }
            at += adv;
        }
        let target = &mut self.pages[page];
        for (face, rx, glyphs) in runs {
            target.ops.push(Op::Text { face, size, x: rx, y, ink, spacing, glyphs });
        }
        at - x
    }

    pub fn width(&self, primary: Face, size: f32, spacing: f32, text: &str) -> f32 {
        text.chars()
            .map(|c| {
                let (face, gid) = self.fonts.resolve(primary, c);
                self.fonts.advance(face, gid) * size + spacing
            })
            .sum()
    }

    #[cfg(test)]
    pub fn text(&self) -> String {
        let mut out = String::new();
        for p in &self.pages {
            for op in &p.ops {
                if let Op::Text { face, glyphs, .. } = op {
                    for g in glyphs {
                        if let Some(c) = self.used.get(face).and_then(|m| m.get(g)) {
                            out.push(*c);
                        }
                    }
                }
            }
            out.push('\n');
        }
        out
    }

    #[cfg(test)]
    pub fn runs(&self) -> Vec<String> {
        let mut out = Vec::new();
        for p in &self.pages {
            for op in &p.ops {
                if let Op::Text { face, glyphs, .. } = op {
                    out.push(glyphs.iter().filter_map(|g| self.used.get(face).and_then(|m| m.get(g))).collect());
                }
            }
        }
        out
    }

    pub fn finish(self, title: &str) -> Result<Vec<u8>, String> {
        let mut pdf = Pdf::new();
        let mut next = 1i32;
        let mut alloc = || {
            let r = Ref::new(next);
            next += 1;
            r
        };
        let catalog = alloc();
        let tree = alloc();
        let info = alloc();
        let mut font_refs: Vec<(Face, Ref, BTreeMap<u16, u16>)> = Vec::new();
        for (face, glyphs) in &self.used {
            let l = self.fonts.of(*face);
            let mut remap = subsetter::GlyphRemapper::new();
            let mut new_of: BTreeMap<u16, u16> = BTreeMap::new();
            for g in glyphs.keys() {
                new_of.insert(*g, remap.remap(*g));
            }
            let sub = subsetter::subset(l.bytes, 0, &remap).map_err(|e| format!("{} 取子集不成:{e}", face.file()))?;
            let (t0, cid, desc, cmap, file) = (alloc(), alloc(), alloc(), alloc(), alloc());
            let base = format!("{}+{}", face.tag(), face.ps());
            pdf.type0_font(t0).base_font(Name(base.as_bytes())).encoding_predefined(Name(b"Identity-H")).descendant_font(cid).to_unicode(cmap);
            let sys = SystemInfo { registry: Str(b"Adobe"), ordering: Str(b"Identity"), supplement: 0 };
            let mut widths: Vec<(u16, f32)> = new_of.iter().map(|(old, new)| (*new, self.fonts.advance(*face, *old) * 1000.0)).collect();
            widths.sort_by_key(|(n, _)| *n);
            {
                let mut c = pdf.cid_font(cid);
                c.subtype(if face.cff() { CidFontType::Type0 } else { CidFontType::Type2 });
                c.base_font(Name(base.as_bytes()));
                c.system_info(sys);
                c.font_descriptor(desc);
                c.default_width(0.0);
                if !face.cff() {
                    c.cid_to_gid_map_predefined(Name(b"Identity"));
                }
                let mut w = c.widths();
                for (n, wd) in &widths {
                    w.consecutive(*n, [*wd]);
                }
            }
            let m = l.font.metrics(Size::unscaled(), LocationRef::default());
            let k = 1000.0 / l.upem;
            let bb = m.bounds.map_or(Rect::new(0.0, -300.0, 1000.0, 1000.0), |b| Rect::new(b.x_min * k, b.y_min * k, b.x_max * k, b.y_max * k));
            let mut flags = FontFlags::NON_SYMBOLIC;
            if matches!(face, Face::Mono | Face::MonoBold) {
                flags |= FontFlags::FIXED_PITCH;
            }
            {
                let mut d = pdf.font_descriptor(desc);
                d.name(Name(base.as_bytes()))
                    .flags(flags)
                    .bbox(bb)
                    .italic_angle(0.0)
                    .ascent(m.ascent * k)
                    .descent(m.descent * k)
                    .cap_height(m.cap_height.unwrap_or(m.ascent) * k)
                    .stem_v(80.0);
                if face.cff() {
                    d.font_file3(file);
                } else {
                    d.font_file2(file);
                }
            }
            let mut uni = UnicodeCmap::new(Name(b"Custom"), sys);
            for (old, c) in glyphs {
                if let Some(n) = new_of.get(old) {
                    uni.pair(*n, *c);
                }
            }
            let uni = uni.finish();
            pdf.cmap(cmap, &uni).system_info(sys).name(Name(b"Custom"));
            if face.cff() {
                pdf.stream(file, &sub).pair(Name(b"Subtype"), Name(b"OpenType"));
            } else {
                pdf.stream(file, &sub).pair(Name(b"Length1"), i32::try_from(sub.len()).unwrap_or(i32::MAX));
            }
            font_refs.push((*face, t0, new_of));
        }
        let mut page_ids = Vec::with_capacity(self.pages.len());
        for page in &self.pages {
            let (pid, cid) = (alloc(), alloc());
            let mut c = Content::new();
            for op in &page.ops {
                match op {
                    Op::Text { face, size, x, y, ink, spacing, glyphs } => {
                        let Some((_, _, new_of)) = font_refs.iter().find(|(f, ..)| f == face) else { continue };
                        let mut bytes = Vec::with_capacity(glyphs.len() * 2);
                        for g in glyphs {
                            let n = new_of.get(g).copied().unwrap_or(0);
                            bytes.extend_from_slice(&n.to_be_bytes());
                        }
                        c.set_fill_rgb(ink[0], ink[1], ink[2]);
                        c.begin_text();
                        c.set_font(Name(font_name(*face).as_bytes()), *size);
                        c.set_char_spacing(*spacing);
                        c.next_line(*x, PAGE_H - *y);
                        c.show(Str(&bytes));
                        c.end_text();
                    }
                    Op::Line { x1, y1, x2, y2, width, ink } => {
                        c.set_stroke_rgb(ink[0], ink[1], ink[2]);
                        c.set_line_width(*width);
                        c.set_line_cap(LineCapStyle::ButtCap);
                        c.move_to(*x1, PAGE_H - *y1);
                        c.line_to(*x2, PAGE_H - *y2);
                        c.stroke();
                    }
                    Op::Check { x, y, size, ink } => {
                        let k = size / 12.0;
                        let p = |a: f32, b: f32| (x + a * k, PAGE_H - (y + b * k));
                        c.set_stroke_rgb(ink[0], ink[1], ink[2]);
                        c.set_line_width(1.5 * k);
                        c.set_line_cap(LineCapStyle::RoundCap);
                        c.set_line_join(LineJoinStyle::RoundJoin);
                        let (a, b, d) = (p(2.5, 6.4), p(5.0, 8.8), p(9.6, 3.5));
                        c.move_to(a.0, a.1);
                        c.line_to(b.0, b.1);
                        c.line_to(d.0, d.1);
                        c.stroke();
                    }
                }
            }
            let data = c.finish();
            pdf.stream(cid, &data);
            let mut p = pdf.page(pid);
            p.media_box(Rect::new(0.0, 0.0, PAGE_W, PAGE_H)).parent(tree).contents(cid);
            let mut res = p.resources();
            let mut fonts = res.fonts();
            for (face, t0, _) in &font_refs {
                fonts.pair(Name(font_name(*face).as_bytes()), *t0);
            }
            fonts.finish();
            res.finish();
            p.finish();
            page_ids.push(pid);
        }
        pdf.pages(tree).kids(page_ids.iter().copied()).count(i32::try_from(page_ids.len()).unwrap_or(i32::MAX));
        pdf.catalog(catalog).pages(tree);
        pdf.document_info(info).title(TextStr(title)).producer(TextStr(crate::app_name::APP_NAME));
        Ok(pdf.finish())
    }
}

fn font_name(f: Face) -> String {
    format!("F{}", Face::ALL.iter().position(|x| *x == f).unwrap_or(0))
}
