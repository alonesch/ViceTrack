use crate::{
    art::Images,
    browse::Browse,
    catalog::{Catalog, Language, PLATINUM_ID, TOTAL_G, Tier},
    hotkey::Hotkey,
    progress::Ledger,
};
use std::{io, path::Path, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::{RECT, SIZE},
    Graphics::Gdi::{
        ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC,
        CreateDIBSection, CreateFontW, CreateSolidBrush, DIB_RGB_COLORS, DT_CALCRECT,
        DT_END_ELLIPSIS, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK, DeleteDC,
        DeleteObject, DrawTextW, FillRect, GdiFlush, GetStockObject, GetTextExtentPoint32W, HDC,
        NULL_PEN, RoundRect, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
    },
};

pub const PAGE_SIZE: u8 = 12;
pub const LAST_PAGE: u8 = PLATINUM_ID.div_ceil(PAGE_SIZE) - 1;
pub const MENU_SIZE: (i32, i32) = (752, 610);
pub const TOAST_SIZE: (i32, i32) = (308, 60);
const DESCRIPTION_WIDTH: i32 = 278;

const fn rgb(r: u32, g: u32, b: u32) -> u32 {
    r | g << 8 | b << 16
}
const NIGHT: u32 = rgb(25, 20, 34);
const TILE: u32 = rgb(37, 29, 51);
const DIVIDER: u32 = rgb(72, 58, 89);
const CONTROL: u32 = rgb(56, 43, 70);
const WHITE: u32 = rgb(247, 239, 250);
const MUTED: u32 = rgb(198, 179, 208);
const PINK: u32 = rgb(236, 115, 159);
const PEACH: u32 = rgb(255, 183, 146);
const BLUE: u32 = rgb(21, 30, 45);
const BLUE_TILE: u32 = rgb(34, 49, 69);
const BLUE_TEXT: u32 = rgb(172, 196, 224);

#[derive(Clone, Copy)]
enum Font {
    Body,
    Strong,
    Small,
    Title,
    CompactTitle,
    Description10,
    Description9,
    Description8,
}

struct Painter {
    dc: HDC,
    scale: f64,
    fonts: [windows_sys::Win32::Graphics::Gdi::HFONT; 8],
}

impl Painter {
    fn new(dc: HDC, scale: f64) -> Self {
        let fonts = [
            (12, 400),
            (15, 600),
            (11, 400),
            (26, 650),
            (12, 600),
            (10, 400),
            (9, 400),
            (8, 400),
        ]
        .map(|(size, weight)| unsafe {
            CreateFontW(
                -((f64::from(size) * scale).round() as i32).max(if size < 11 { 6 } else { 8 }),
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                1,
                0,
                0,
                u32::from(ANTIALIASED_QUALITY),
                0,
                windows_sys::w!("Segoe UI"),
            )
        });
        unsafe { SetBkMode(dc, TRANSPARENT as i32) };
        Self { dc, scale, fonts }
    }

    fn rect(&self, x: i32, y: i32, w: i32, h: i32) -> RECT {
        let scale = |n| (f64::from(n) * self.scale).round() as i32;
        RECT {
            left: scale(x),
            top: scale(y),
            right: scale(x + w),
            bottom: scale(y + h),
        }
    }

    fn fill(&self, area: (i32, i32, i32, i32), color: u32) {
        let rect = self.rect(area.0, area.1, area.2, area.3);
        unsafe {
            let brush = CreateSolidBrush(color);
            if !brush.is_null() {
                FillRect(self.dc, &rect, brush);
                DeleteObject(brush);
            }
        }
    }

    fn rounded(&self, area: (i32, i32, i32, i32), radius: i32, color: u32) {
        let rect = self.rect(area.0, area.1, area.2, area.3);
        let diameter = (f64::from(radius * 2) * self.scale).round() as i32;
        unsafe {
            let brush = CreateSolidBrush(color);
            if brush.is_null() {
                return;
            }
            let old_brush = SelectObject(self.dc, brush);
            let old_pen = SelectObject(self.dc, GetStockObject(NULL_PEN));
            RoundRect(
                self.dc,
                rect.left,
                rect.top,
                rect.right,
                rect.bottom,
                diameter,
                diameter,
            );
            SelectObject(self.dc, old_pen);
            SelectObject(self.dc, old_brush);
            DeleteObject(brush);
        }
    }

    fn width(&self, text: &str, font: Font) -> i32 {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut size = SIZE::default();
        unsafe {
            let previous = SelectObject(self.dc, self.fonts[font as usize]);
            GetTextExtentPoint32W(self.dc, wide.as_ptr(), wide.len() as i32, &mut size);
            SelectObject(self.dc, previous);
        }
        (f64::from(size.cx) / self.scale).ceil() as i32
    }

    fn text(&self, text: &str, area: (i32, i32, i32, i32), font: Font, color: u32, right: bool) {
        let mut rect = self.rect(area.0, area.1, area.2, area.3);
        let wide = text.encode_utf16().collect::<Vec<_>>();
        unsafe {
            let selected = self.fonts[font as usize];
            if selected.is_null() {
                return;
            }
            let previous = SelectObject(self.dc, selected);
            let alignment = if right { DT_RIGHT } else { 0 };
            SetTextColor(self.dc, color);
            DrawTextW(
                self.dc,
                wide.as_ptr(),
                wide.len() as i32,
                &mut rect,
                DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS | alignment,
            );
            SelectObject(self.dc, previous);
        }
    }
    fn centered_text(&self, text: &str, area: (i32, i32, i32, i32), font: Font, color: u32) {
        let inset = ((area.2 - self.width(text, font)) / 2).max(0);
        self.text(
            text,
            (area.0 + inset, area.1, area.2 - inset, area.3),
            font,
            color,
            false,
        );
    }
}

impl Drop for Painter {
    fn drop(&mut self) {
        for font in self.fonts {
            if !font.is_null() {
                unsafe { DeleteObject(font) };
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    Portuguese,
    English,
    Previous,
    Next,
    Preview,
    Hotkey,
    Sort,
    Tier,
    Direction,
}

#[derive(Clone, Copy)]
struct Button {
    area: (i32, i32, i32, i32),
    action: MenuAction,
}

const HOTKEY_BUTTON: Button = Button {
    area: (22, 565, 115, 30),
    action: MenuAction::Hotkey,
};

const PREVIOUS_BUTTON: Button = Button {
    area: (216, 565, 123, 30),
    action: MenuAction::Previous,
};

const NEXT_BUTTON: Button = Button {
    area: (413, 565, 123, 30),
    action: MenuAction::Next,
};

const BUTTONS: [Button; 9] = [
    Button {
        area: (625, 19, 56, 26),
        action: MenuAction::Portuguese,
    },
    Button {
        area: (681, 19, 49, 26),
        action: MenuAction::English,
    },
    PREVIOUS_BUTTON,
    NEXT_BUTTON,
    Button {
        area: (293, 20, 120, 26),
        action: MenuAction::Preview,
    },
    HOTKEY_BUTTON,
    Button {
        area: (22, 66, 226, 29),
        action: MenuAction::Sort,
    },
    Button {
        area: (260, 66, 226, 29),
        action: MenuAction::Tier,
    },
    Button {
        area: (498, 66, 232, 29),
        action: MenuAction::Direction,
    },
];

pub fn action_at(x: i32, y: i32, width: i32) -> Option<MenuAction> {
    if width <= 0 || x < 0 || y < 0 {
        return None;
    }
    let scale = f64::from(width) / f64::from(MENU_SIZE.0);
    BUTTONS.iter().find_map(|button| {
        let (left, top, w, h) = button.area;
        let edge = |value| (f64::from(value) * scale).round() as i32;
        (x >= edge(left) && x < edge(left + w) && y >= edge(top) && y < edge(top + h))
            .then_some(button.action)
    })
}

fn card_position(slot: u8) -> (i32, i32) {
    (
        22 + i32::from(slot % 2) * 358,
        108 + i32::from(slot / 2) * 74,
    )
}

pub fn card_at(x: i32, y: i32, width: i32, page: u8) -> Option<u8> {
    let ids: Vec<_> = (1..=PLATINUM_ID).collect();
    card_at_order(x, y, width, page, &ids)
}

pub fn card_at_order(x: i32, y: i32, width: i32, page: u8, ids: &[u8]) -> Option<u8> {
    if width <= 0 {
        return None;
    }
    let scale =
        |value| (f64::from(value) * f64::from(width) / f64::from(MENU_SIZE.0)).round() as i32;
    (0..PAGE_SIZE).find_map(|slot| {
        let (left, top) = card_position(slot);
        let index = usize::from(page) * usize::from(PAGE_SIZE) + usize::from(slot);
        (scale(left)..scale(left + 350))
            .contains(&x)
            .then_some(())
            .filter(|_| (scale(top)..scale(top + 68)).contains(&y))
            .and_then(|_| ids.get(index).copied())
    })
}

fn title_style(p: &Painter, text: &str, percent: u8) -> (Font, i32) {
    let width = if percent == 100 { 259 } else { 279 };
    let font = if p.width(text, Font::Strong) > width {
        Font::CompactTitle
    } else {
        Font::Strong
    };
    (font, width)
}

fn description_font(p: &Painter, text: &str) -> Font {
    [
        Font::Small,
        Font::Description10,
        Font::Description9,
        Font::Description8,
    ]
    .into_iter()
    .find(|&font| p.width(text, font) <= DESCRIPTION_WIDTH)
    .unwrap_or(Font::Description8)
}

fn card_tooltip(
    p: &Painter,
    catalog: &Catalog,
    language: Language,
    book: &Ledger,
    slot: u8,
    id: u8,
) {
    let Some(entry) = catalog.get(id, language) else {
        return;
    };
    let (font, limit) = title_style(p, entry.title, book.percent(id));
    let clipped_title = p.width(entry.title, font) > limit;
    let clipped_description =
        p.width(entry.description, description_font(p, entry.description)) > DESCRIPTION_WIDTH;
    let content = match (clipped_title, clipped_description) {
        (true, true) => std::borrow::Cow::Owned(format!("{}\n{}", entry.title, entry.description)),
        (true, false) => std::borrow::Cow::Borrowed(entry.title),
        (false, true) => std::borrow::Cow::Borrowed(entry.description),
        (false, false) => return,
    };

    let (card_x, card_y) = card_position(slot);
    let width = (content
        .lines()
        .map(|line| p.width(line, Font::Body))
        .max()
        .unwrap_or(0)
        + 26)
        .clamp(224, 540);
    let left = (card_x + 54).min(MENU_SIZE.0 - width - 12);
    let text = content.encode_utf16().collect::<Vec<_>>();
    let flags = DT_WORDBREAK | DT_NOPREFIX;
    let mut measured = p.rect(0, 0, width - 24, 0);
    let height = unsafe {
        let previous = SelectObject(p.dc, p.fonts[Font::Body as usize]);
        DrawTextW(
            p.dc,
            text.as_ptr(),
            text.len() as i32,
            &mut measured,
            flags | DT_CALCRECT,
        );
        SelectObject(p.dc, previous);
        (f64::from(measured.bottom - measured.top) / p.scale).ceil() as i32 + 16
    }
    .clamp(32, MENU_SIZE.1 - 20);
    let top = if card_y + 65 + height <= MENU_SIZE.1 - 8 {
        card_y + 65
    } else {
        (card_y + 3 - height).max(8)
    };
    p.rounded((left, top, width, height), 6, DIVIDER);
    p.rounded((left + 1, top + 1, width - 2, height - 2), 5, NIGHT);
    let mut area = p.rect(left + 12, top + 8, width - 24, height - 16);
    unsafe {
        let previous = SelectObject(p.dc, p.fonts[Font::Body as usize]);
        SetTextColor(p.dc, WHITE);
        DrawTextW(p.dc, text.as_ptr(), text.len() as i32, &mut area, flags);
        SelectObject(p.dc, previous);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HotkeyStatus {
    #[default]
    Ready,
    Listening,
    SaveFailed,
}

#[derive(Clone, Copy, Default)]
pub struct HotkeyMenu {
    pub key: Hotkey,
    pub status: HotkeyStatus,
}

pub enum Frame<'a> {
    Menu {
        catalog: &'a Catalog,
        images: &'a Images,
        language: Language,
        book: &'a Ledger,
        page: u8,
        hover_card: Option<u8>,
        hotkey: HotkeyMenu,
        browse: Browse,
    },
    Toast {
        catalog: &'a Catalog,
        images: &'a Images,
        language: Language,
        id: u8,
        is_preview: bool,
    },
}

impl Frame<'_> {
    pub fn size(&self) -> (i32, i32) {
        match self {
            Self::Menu { .. } => MENU_SIZE,
            Self::Toast { .. } => TOAST_SIZE,
        }
    }

    pub(crate) fn paint(&self, dc: HDC, width: i32) {
        let brush = Painter::new(dc, f64::from(width) / f64::from(self.size().0));
        match self {
            Self::Menu {
                catalog,
                images,
                language,
                book,
                page,
                hover_card,
                hotkey,
                browse,
            } => {
                let ids = browse.ids(catalog, book);
                menu(
                    &brush,
                    catalog,
                    images,
                    *language,
                    book,
                    MenuOptions {
                        page: *page,
                        hotkey: *hotkey,
                        browse: *browse,
                        ids: &ids,
                    },
                );
                if let Some(id) = *hover_card
                    && let Some(index) = ids.iter().position(|&n| n == id)
                    && index / usize::from(PAGE_SIZE) == usize::from(*page)
                {
                    card_tooltip(
                        &brush,
                        catalog,
                        *language,
                        book,
                        (index % usize::from(PAGE_SIZE)) as u8,
                        id,
                    );
                }
            }
            Self::Toast {
                catalog,
                images,
                language,
                id,
                is_preview,
            } => toast(&brush, catalog, images, *language, *id, *is_preview),
        }
    }

    pub fn preview(&self, output: &Path) -> io::Result<()> {
        let (width, height) = self.size();
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..BITMAPINFOHEADER::default()
            },
            ..BITMAPINFO::default()
        };
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return Err(io::Error::last_os_error());
            }
            let mut bits = null_mut();
            let image = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if image.is_null() || bits.is_null() {
                DeleteDC(dc);
                return Err(io::Error::last_os_error());
            }
            let previous = SelectObject(dc, image);
            self.paint(dc, width);
            GdiFlush();
            let length = (width * height * 4) as u32;
            let mut bmp = Vec::with_capacity(54 + length as usize);
            bmp.extend_from_slice(b"BM");
            bmp.extend_from_slice(&(54 + length).to_le_bytes());
            bmp.extend_from_slice(&[0; 4]);
            bmp.extend_from_slice(&54u32.to_le_bytes());
            bmp.extend_from_slice(&40u32.to_le_bytes());
            bmp.extend_from_slice(&width.to_le_bytes());
            bmp.extend_from_slice(&height.to_le_bytes());
            bmp.extend_from_slice(&[1, 0, 32, 0]);
            bmp.extend_from_slice(&[0; 24]);
            bmp.extend_from_slice(std::slice::from_raw_parts(
                bits.cast::<u8>(),
                length as usize,
            ));
            SelectObject(dc, previous);
            DeleteObject(image);
            DeleteDC(dc);
            std::fs::write(output, bmp)
        }
    }
}

/// Convert a recorded Unix timestamp to the user's Windows time zone.
fn local_date(timestamp: u64, language: Language) -> Option<String> {
    use windows_sys::Win32::{
        Foundation::{FILETIME, SYSTEMTIME},
        System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime},
    };
    let ticks = timestamp
        .checked_add(11_644_473_600)?
        .checked_mul(10_000_000)?;
    let file = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut utc = SYSTEMTIME::default();
    let mut local = SYSTEMTIME::default();
    unsafe {
        if FileTimeToSystemTime(&file, &mut utc) == 0
            || SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) == 0
        {
            return None;
        }
    }
    Some(match language {
        Language::Pt => format!("{:02}/{:02}/{:04}", local.wDay, local.wMonth, local.wYear),
        Language::En => format!("{:02}/{:02}/{:04}", local.wMonth, local.wDay, local.wYear),
    })
}

fn tier_color(tier: Tier) -> u32 {
    match tier {
        Tier::Bronze => rgb(230, 167, 123),
        Tier::Silver => rgb(194, 204, 223),
        Tier::Gold => rgb(247, 208, 113),
        Tier::Platinum => rgb(174, 225, 246),
    }
}

fn thumb(p: &Painter, images: &Images, id: u8, tier: Tier, x: i32, y: i32, size: i32) {
    p.rounded((x - 1, y - 1, size + 2, size + 2), 3, DIVIDER);
    let rect = p.rect(x, y, size, size);
    if !images.draw(p.dc, id, rect.left, rect.top, rect.right - rect.left) {
        p.fill((x, y, size, size), CONTROL);
        let badge = match tier {
            Tier::Bronze => "B",
            Tier::Silver => "S",
            Tier::Gold => "G",
            Tier::Platinum => "P",
        };
        p.text(
            badge,
            (x + size / 3, y, size * 2 / 3, size),
            Font::Strong,
            tier_color(tier),
            false,
        );
    }
}

struct MenuOptions<'a> {
    page: u8,
    hotkey: HotkeyMenu,
    browse: Browse,
    ids: &'a [u8],
}

fn menu(
    p: &Painter,
    catalog: &Catalog,
    images: &Images,
    language: Language,
    book: &Ledger,
    options: MenuOptions<'_>,
) {
    let MenuOptions {
        page,
        hotkey,
        browse,
        ids,
    } = options;
    p.fill((0, 0, MENU_SIZE.0, MENU_SIZE.1), NIGHT);
    p.text(
        language.label("Conquistas", "Achievements"),
        (22, 14, 395, 36),
        Font::Title,
        WHITE,
        false,
    );
    let count = book.unlocked() + usize::from(book.percent(PLATINUM_ID) == 100);
    let score: u16 = (1..=PLATINUM_ID)
        .filter(|&id| book.percent(id) == 100)
        .filter_map(|id| catalog.get(id, language))
        .map(|entry| entry.gamerscore)
        .sum();
    let area = BUTTONS[4].area;
    p.rounded(area, 6, CONTROL);
    p.text(
        language.label("Testar pop-up", "Test pop-up"),
        (area.0 + 12, area.1, area.2 - 20, area.3),
        Font::Body,
        WHITE,
        false,
    );
    let summary = format!("{count}/{PLATINUM_ID}   ·   {score}/{TOTAL_G} G");
    p.text(&summary, (416, 19, 193, 26), Font::Body, MUTED, true);
    p.rounded((625, 19, 105, 26), 6, CONTROL);
    p.rounded(BUTTONS[language as usize].area, 6, PINK);
    p.text(
        "PT-BR",
        (635, 19, 46, 26),
        Font::Body,
        if language == Language::Pt {
            NIGHT
        } else {
            MUTED
        },
        false,
    );
    p.text(
        "EN",
        (695, 19, 34, 26),
        Font::Body,
        if language == Language::En {
            NIGHT
        } else {
            MUTED
        },
        false,
    );
    p.fill((22, 58, 708, 2), DIVIDER);
    if score > 0 {
        p.fill(
            (22, 58, 708 * i32::from(score) / i32::from(TOTAL_G), 2),
            PEACH,
        );
    }

    for (button, label) in [
        (
            BUTTONS[6],
            format!(
                "{} · {}",
                language.label("Ordenar", "Sort"),
                browse.sort_label(language)
            ),
        ),
        (
            BUTTONS[7],
            format!(
                "{} · {}",
                language.label("Nível", "Tier"),
                browse.tier_label(language)
            ),
        ),
        (
            BUTTONS[8],
            if browse.descending {
                language.label("↓ Decrescente", "↓ Descending").to_owned()
            } else {
                language.label("↑ Crescente", "↑ Ascending").to_owned()
            },
        ),
    ] {
        p.rounded(button.area, 6, CONTROL);
        p.centered_text(&label, button.area, Font::CompactTitle, WHITE);
    }

    for slot in 0..PAGE_SIZE {
        let Some(&id) = ids.get(usize::from(page) * usize::from(PAGE_SIZE) + usize::from(slot))
        else {
            break;
        };
        let Some(entry) = catalog.get(id, language) else {
            break;
        };
        let (x, y) = card_position(slot);
        let percent = book.percent(id);
        let title_x = x + 61;
        p.rounded((x, y, 350, 68), 8, TILE);
        thumb(p, images, id, entry.tier, x + 10, y + 12, 42);
        let (title_font, title_limit) = title_style(p, entry.title, percent);
        p.text(
            entry.title,
            (title_x, y + 5, title_limit, 22),
            title_font,
            WHITE,
            false,
        );
        if percent == 100 {
            let check = title_x + p.width(entry.title, title_font).min(title_limit) + 5;
            p.text(
                "✓",
                (check, y + 5, 14, 22),
                Font::Body,
                rgb(151, 209, 182),
                false,
            );
        }
        p.text(
            entry.description,
            (title_x, y + 28, DESCRIPTION_WIDTH, 16),
            description_font(p, entry.description),
            MUTED,
            false,
        );
        let grade = format!("{} · {} G", entry.tier.label(language), entry.gamerscore);
        p.text(
            &grade,
            (title_x, y + 46, 113, 16),
            Font::Small,
            tier_color(entry.tier),
            false,
        );
        if percent == 100 {
            let date = book
                .date(id)
                .and_then(|timestamp| local_date(timestamp, language))
                .unwrap_or_else(|| {
                    language
                        .label("Data desconhecida", "Date unknown")
                        .to_owned()
                });
            p.text(
                &date,
                (title_x + 114, y + 46, 164, 16),
                Font::Small,
                MUTED,
                true,
            );
        } else {
            let track = (title_x + 114, y + 53, 120, 4);
            p.rounded(track, 2, DIVIDER);
            if percent > 0 {
                p.rounded(
                    (
                        track.0,
                        track.1,
                        (120 * i32::from(percent) / 100).max(2),
                        track.3,
                    ),
                    2,
                    PINK,
                );
            }
            p.text(
                &format!("{percent}%"),
                (title_x + 240, y + 46, 38, 16),
                Font::Small,
                MUTED,
                true,
            );
        }
    }

    let last_page = (ids.len().saturating_sub(1) / usize::from(PAGE_SIZE)) as u8;
    menu_footer(p, language, page, last_page, hotkey);
}

fn keycap(p: &Painter, text: &str, area: (i32, i32, i32, i32), fill: u32, color: u32) {
    p.rounded(area, 4, fill);
    p.centered_text(text, area, Font::Small, color);
}

fn menu_footer(p: &Painter, language: Language, page: u8, last_page: u8, hotkey: HotkeyMenu) {
    p.fill((22, 554, 708, 1), DIVIDER);
    let listening = hotkey.status == HotkeyStatus::Listening;
    let (x, y, width, height) = HOTKEY_BUTTON.area;
    let current_key = hotkey.key.label();
    let (button, key) = if listening {
        (language.label("Cancelar", "Cancel"), "Esc")
    } else {
        (language.label("Atalho", "Hotkey"), current_key.as_str())
    };
    p.rounded(HOTKEY_BUTTON.area, 7, CONTROL);
    p.text(
        button,
        (x + 11, y, 61, height),
        Font::CompactTitle,
        WHITE,
        false,
    );
    keycap(
        p,
        key,
        (x + width - 41, y + 5, 34, 20),
        if listening { PINK } else { DIVIDER },
        if listening { NIGHT } else { WHITE },
    );

    if listening {
        p.centered_text(
            language.label(
                "Pressione uma tecla de F1 a F12",
                "Press a key from F1 to F12",
            ),
            (216, y, 320, height),
            Font::CompactTitle,
            WHITE,
        );
        let restore = language.label("Restaurar F2", "Restore F2");
        let restore_width = p.width(restore, Font::Body);
        let restore_x = 730 - restore_width;
        keycap(
            p,
            "Backspace",
            (restore_x - 74, y + 5, 66, 20),
            CONTROL,
            MUTED,
        );
        p.text(
            restore,
            (restore_x - 2, y, restore_width + 2, height),
            Font::Body,
            MUTED,
            true,
        );
        return;
    }

    for (button, label, key, enabled, key_first) in [
        (
            PREVIOUS_BUTTON,
            language.label("Anterior", "Previous"),
            "PgUp",
            page > 0,
            true,
        ),
        (
            NEXT_BUTTON,
            language.label("Próxima", "Next"),
            "PgDn",
            page < last_page,
            false,
        ),
    ] {
        let (x, y, width, height) = button.area;
        let key_x = if key_first { x + 8 } else { x + width - 47 };
        let text_x = if key_first { x + 54 } else { x + 10 };
        p.rounded(button.area, 7, if enabled { CONTROL } else { TILE });
        keycap(
            p,
            key,
            (key_x, y + 5, 39, 20),
            if enabled { DIVIDER } else { CONTROL },
            MUTED,
        );
        p.text(
            label,
            (text_x, y, 58, height),
            Font::CompactTitle,
            if enabled { WHITE } else { MUTED },
            !key_first,
        );
    }
    p.centered_text(
        &format!("{} / {}", page + 1, last_page + 1),
        (339, y, 74, height),
        Font::CompactTitle,
        WHITE,
    );

    if hotkey.status == HotkeyStatus::SaveFailed {
        p.text(
            language.label("Falha ao salvar o atalho", "Could not save hotkey"),
            (548, y, 182, height),
            Font::Body,
            PEACH,
            true,
        );
    } else {
        let label = language.label("Idioma", "Language");
        let label_width = p.width(label, Font::Body);
        let label_x = 730 - label_width;
        keycap(p, "L", (label_x - 29, y + 5, 21, 20), CONTROL, MUTED);
        p.text(
            label,
            (label_x - 2, y, label_width + 2, height),
            Font::Body,
            MUTED,
            true,
        );
    }
}

fn toast(
    p: &Painter,
    catalog: &Catalog,
    images: &Images,
    language: Language,
    id: u8,
    is_preview: bool,
) {
    let Some(entry) = catalog.get(id, language) else {
        return;
    };
    p.fill((0, 0, TOAST_SIZE.0, TOAST_SIZE.1), BLUE);
    p.fill((0, 0, 3, TOAST_SIZE.1), tier_color(entry.tier));
    p.rounded((10, 9, 42, 42), 5, BLUE_TILE);
    thumb(p, images, id, entry.tier, 12, 11, 38);
    p.text(
        if is_preview {
            language.label(
                "Prévia · Conquista desbloqueada",
                "Preview · Achievement unlocked",
            )
        } else {
            language.label("Conquista desbloqueada", "Achievement unlocked")
        },
        (62, 7, 235, 15),
        Font::Small,
        BLUE_TEXT,
        false,
    );
    p.text(entry.title, (62, 21, 235, 21), Font::Strong, WHITE, false);
    let grade = format!("{} · +{} G", entry.tier.label(language), entry.gamerscore);
    p.text(
        &grade,
        (62, 41, 235, 13),
        Font::Small,
        tier_color(entry.tier),
        false,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_descriptions_fit_at_common_panel_scales() {
        let dc = unsafe { CreateCompatibleDC(null_mut()) };
        assert!(!dc.is_null());
        let catalog = Catalog::default();
        for scale in [0.8, 1.0, 1.2] {
            let painter = Painter::new(dc, scale);
            for language in [Language::Pt, Language::En] {
                for id in 1..=PLATINUM_ID {
                    let entry = catalog.get(id, language).unwrap();
                    let font = description_font(&painter, entry.description);
                    let width = painter.width(entry.description, font);
                    assert!(
                        width <= DESCRIPTION_WIDTH,
                        "ID {id}, {}, escala {scale}: {width}px",
                        language.code()
                    );
                }
            }
        }
        unsafe { DeleteDC(dc) };
    }
}
