use crate::{
    art::Images,
    browse::Browse,
    catalog::{Catalog, Language, PLATINUM_ID},
    hotkey::Hotkey,
    input::{self, Attach, Update},
    pe::GameLayout,
    progress::{self, Ledger},
    tequila,
    view::{
        Frame, HotkeyMenu, HotkeyStatus, MENU_SIZE, MenuAction, PAGE_SIZE, TOAST_SIZE, action_at,
        card_at_order,
    },
};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    ffi::c_void,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    ptr::null_mut,
    sync::mpsc::{Receiver, SyncSender, sync_channel},
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{
        Foundation::{CloseHandle, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::{
            BeginPaint, BitBlt, ClientToScreen, CreateCompatibleBitmap, CreateCompatibleDC,
            DeleteDC, DeleteObject, EndPaint, InvalidateRect, PAINTSTRUCT, SRCCOPY, SelectObject,
        },
        System::{
            LibraryLoader::{
                GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_PIN,
                GetModuleHandleExW,
            },
            Threading::{CreateThread, GetCurrentProcessId},
        },
        UI::{
            Input::KeyboardAndMouse::{self as keyboard, VIRTUAL_KEY},
            WindowsAndMessaging::*,
        },
    },
    w,
};

const CLASS: windows_sys::core::PCWSTR = w!("ViceTrack.Overlay");
const CAPTURE_KEYS: [VIRTUAL_KEY; 14] = [
    keyboard::VK_ESCAPE,
    keyboard::VK_BACK,
    keyboard::VK_F1,
    keyboard::VK_F2,
    keyboard::VK_F3,
    keyboard::VK_F4,
    keyboard::VK_F5,
    keyboard::VK_F6,
    keyboard::VK_F7,
    keyboard::VK_F8,
    keyboard::VK_F9,
    keyboard::VK_F10,
    keyboard::VK_F11,
    keyboard::VK_F12,
];

fn key_down(key: VIRTUAL_KEY) -> bool {
    (unsafe { keyboard::GetAsyncKeyState(i32::from(key)) }) < 0
}

fn shortcut_modifier_down() -> bool {
    [
        keyboard::VK_CONTROL,
        keyboard::VK_MENU,
        keyboard::VK_LWIN,
        keyboard::VK_RWIN,
    ]
    .into_iter()
    .any(key_down)
}

type CapturedKeys = [bool; CAPTURE_KEYS.len()];

fn capture_press(previous: &mut CapturedKeys, keys: CapturedKeys) -> Option<VIRTUAL_KEY> {
    let before = std::mem::replace(previous, keys);
    CAPTURE_KEYS
        .into_iter()
        .zip(keys)
        .zip(before)
        .find_map(|((key, down), was_down)| (down && !was_down).then_some(key))
}

#[derive(Default)]
enum HotkeyEditor {
    #[default]
    Idle,
    Listening(CapturedKeys),
    SaveFailed,
}

impl HotkeyEditor {
    fn status(&self) -> HotkeyStatus {
        match self {
            Self::Idle => HotkeyStatus::Ready,
            Self::Listening(_) => HotkeyStatus::Listening,
            Self::SaveFailed => HotkeyStatus::SaveFailed,
        }
    }
}

#[derive(Clone, Copy)]
struct Notice {
    id: u8,
    is_preview: bool,
}

struct GameState {
    catalog: Catalog,
    images: Images,
    language: Language,
    book: Ledger,
    page: u8,
    notice: Option<Notice>,
    hover_card: Option<u8>,
    hotkey: Hotkey,
    hotkey_editor: HotkeyEditor,
    browse: Browse,
}

impl GameState {
    fn frame(&self, is_toast: bool) -> Option<Frame<'_>> {
        if is_toast {
            self.notice.map(|notice| Frame::Toast {
                catalog: &self.catalog,
                images: &self.images,
                language: self.language,
                id: notice.id,
                is_preview: notice.is_preview,
            })
        } else {
            Some(Frame::Menu {
                catalog: &self.catalog,
                images: &self.images,
                language: self.language,
                book: &self.book,
                page: self.page,
                hover_card: self.hover_card,
                browse: self.browse,
                hotkey: HotkeyMenu {
                    key: self.hotkey,
                    status: self.hotkey_editor.status(),
                },
            })
        }
    }

    fn edit_hotkey(
        &mut self,
        click: Option<MenuAction>,
        focused: bool,
        file: &Path,
        folder: &Path,
    ) -> bool {
        let configure = click == Some(MenuAction::Hotkey);
        let HotkeyEditor::Listening(previous) = &mut self.hotkey_editor else {
            if configure {
                self.hotkey_editor = HotkeyEditor::Listening(CAPTURE_KEYS.map(key_down));
            }
            return configure;
        };

        if !focused || configure {
            self.hotkey_editor = HotkeyEditor::Idle;
        } else if let Some(key) = capture_press(previous, CAPTURE_KEYS.map(key_down)) {
            if key == keyboard::VK_ESCAPE {
                self.hotkey_editor = HotkeyEditor::Idle;
            } else if !shortcut_modifier_down() && !key_down(keyboard::VK_SHIFT) {
                let selected = if key == keyboard::VK_BACK {
                    Some(Hotkey::default())
                } else {
                    Hotkey::from_key(key)
                };
                if let Some(selected) = selected {
                    match selected.save(file) {
                        Ok(()) => {
                            self.hotkey = selected;
                            self.hotkey_editor = HotkeyEditor::Idle;
                        }
                        Err(error) => {
                            diagnostic(folder, &format!("Falha ao gravar o atalho: {error}"));
                            self.hotkey_editor = HotkeyEditor::SaveFailed;
                        }
                    }
                }
            }
        }
        true
    }
}

thread_local! {
    static STATE: RefCell<Option<GameState>> = const { RefCell::new(None) };
    static CLICK: Cell<Option<MenuAction>> = const { Cell::new(None) };
}

unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_NCHITTEST if unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } == 1 => {
            HTTRANSPARENT as LRESULT
        }
        WM_LBUTTONUP if unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } != 1 => {
            let mut rect = RECT::default();
            if unsafe { GetClientRect(window, &mut rect) } != 0 {
                let x = i32::from(lparam as i16);
                let y = i32::from((lparam >> 16) as i16);
                CLICK.set(action_at(x, y, rect.right));
            }
            0
        }
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            let dc = unsafe { BeginPaint(window, &mut paint) };
            let mut client = RECT::default();
            unsafe { GetClientRect(window, &mut client) };
            let width = client.right;
            let height = client.bottom;
            let is_toast = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } == 1;
            if !dc.is_null() && width > 0 && height > 0 {
                STATE.with(|state| {
                    if let Ok(data) = state.try_borrow()
                        && let Some(frame) = data.as_ref().and_then(|data| data.frame(is_toast))
                    {
                        repaint(dc, width, height, &frame);
                    }
                });
            }
            unsafe { EndPaint(window, &paint) };
            0
        }
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

fn repaint(dc: windows_sys::Win32::Graphics::Gdi::HDC, width: i32, height: i32, frame: &Frame<'_>) {
    unsafe {
        let back = CreateCompatibleDC(dc);
        if back.is_null() {
            frame.paint(dc, width);
            return;
        }
        let bitmap = CreateCompatibleBitmap(dc, width, height);
        if !bitmap.is_null() {
            let previous = SelectObject(back, bitmap);
            frame.paint(back, width);
            BitBlt(dc, 0, 0, width, height, back, 0, 0, SRCCOPY);
            SelectObject(back, previous);
            DeleteObject(bitmap);
        } else {
            frame.paint(dc, width);
        }
        DeleteDC(back);
    }
}

#[derive(PartialEq, Eq, Clone, Copy)]
struct Bounds {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

struct Overlay {
    hwnd: HWND,
    bounds: Option<Bounds>,
}

impl Overlay {
    fn create(module: HINSTANCE, is_toast: bool) -> io::Result<Self> {
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW
                    | WS_EX_TOPMOST
                    | WS_EX_NOACTIVATE
                    | if is_toast { WS_EX_TRANSPARENT } else { 0 },
                CLASS,
                w!("ViceTrack"),
                WS_POPUP,
                0,
                0,
                32,
                32,
                null_mut(),
                null_mut(),
                module,
                std::ptr::null(),
            )
        };
        if hwnd.is_null() {
            return Err(io::Error::last_os_error());
        }
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, isize::from(is_toast)) };
        Ok(Self { hwnd, bounds: None })
    }

    fn present(&mut self, at: Option<Bounds>, redraw: bool) {
        if at != self.bounds {
            if let Some(b) = at {
                if unsafe {
                    SetWindowPos(
                        self.hwnd,
                        HWND_TOPMOST,
                        b.x,
                        b.y,
                        b.width,
                        b.height,
                        SWP_NOACTIVATE | SWP_SHOWWINDOW,
                    )
                } == 0
                {
                    return;
                }
            } else {
                unsafe { ShowWindow(self.hwnd, SW_HIDE) };
            }
            self.bounds = at;
            if at.is_some() {
                unsafe { InvalidateRect(self.hwnd, std::ptr::null(), 0) };
                return;
            }
        }
        if redraw && at.is_some() {
            unsafe { InvalidateRect(self.hwnd, std::ptr::null(), 0) };
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        unsafe { DestroyWindow(self.hwnd) };
    }
}

fn game_bounds() -> Option<Bounds> {
    let window = unsafe { GetForegroundWindow() };
    if window.is_null() || unsafe { IsIconic(window) } != 0 {
        return None;
    }
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(window, &mut pid) };
    if pid != unsafe { GetCurrentProcessId() } {
        return None;
    }
    let mut area = RECT::default();
    let mut origin = POINT::default();
    if unsafe { GetClientRect(window, &mut area) } == 0
        || unsafe { ClientToScreen(window, &mut origin) } == 0
    {
        return None;
    }
    let (width, height) = (area.right, area.bottom);
    (width >= 320 && height >= 220).then_some(Bounds {
        x: origin.x,
        y: origin.y,
        width,
        height,
    })
}

fn hovered_card(area: Bounds, page: u8, ids: &[u8]) -> Option<u8> {
    let mut cursor = POINT::default();
    if unsafe { GetCursorPos(&mut cursor) } == 0 {
        return None;
    }
    card_at_order(cursor.x - area.x, cursor.y - area.y, area.width, page, ids)
}

fn placement(game: Bounds, size: (i32, i32), in_corner: bool) -> Bounds {
    let (w, h) = size;
    let scale = (f64::from(game.width - 40) / f64::from(w))
        .min(f64::from(game.height - 40) / f64::from(h))
        .min((f64::from(game.height) / 900.0).clamp(0.62, 1.60));
    let width = (scale * f64::from(w)) as i32;
    let height = (scale * f64::from(h)) as i32;
    if in_corner {
        Bounds {
            x: game.x + game.width - width - 20,
            y: game.y + game.height - height - 20,
            width,
            height,
        }
    } else {
        Bounds {
            x: game.x + (game.width - width) / 2,
            y: game.y + (game.height - height) / 2,
            width,
            height,
        }
    }
}

fn diagnostic(folder: &Path, text: &str) {
    if let Ok(mut file) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(folder.join("vicetrack.log"))
    {
        let _ = writeln!(file, "{text}");
    }
}

fn listen(folder: PathBuf, send: SyncSender<Update>) {
    let layout = match input::game_directory().and_then(|path| GameLayout::read(&path)) {
        Ok(layout) => layout,
        Err(error) => {
            diagnostic(
                &folder,
                &format!("Leitura de conquistas indisponível: {error}"),
            );
            return;
        }
    };
    let deadline = Instant::now() + Duration::from_secs(120);
    while Instant::now() < deadline {
        match input::attach(&layout, &send) {
            Attach::Active => {
                diagnostic(&folder, "Leitor de conquistas conectado.");
                return;
            }
            Attach::Conflict => {
                diagnostic(
                    &folder,
                    "Conflito ao conectar o leitor. Use uma única DLL de conquistas.",
                );
                return;
            }
            Attach::Waiting => std::thread::sleep(Duration::from_millis(400)),
        }
    }
    diagnostic(
        &folder,
        "A imagem carregada não ficou disponível com as importações esperadas.",
    );
}

fn event_loop(
    module: HINSTANCE,
    folder: &Path,
    save: Option<&Path>,
    receive: Receiver<Update>,
    tequila_file: Option<PathBuf>,
) -> io::Result<()> {
    let class = WNDCLASSW {
        hInstance: module,
        lpfnWndProc: Some(procedure),
        lpszClassName: CLASS,
        hCursor: unsafe { LoadCursorW(null_mut(), IDC_ARROW) },
        ..WNDCLASSW::default()
    };
    if unsafe { RegisterClassW(&class) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut menu = Overlay::create(module, false)?;
    let mut toast = Overlay::create(module, true)?;
    let mut is_open = false;
    let mut previous = [false; 4];
    let language_file = folder.join("idioma.txt");
    let hotkey_file = folder.join("atalho.txt");
    let browse_file = folder.join("menu-order.txt");
    let mut popup_until = None;
    let mut pending = VecDeque::new();
    let mut preview_pending = false;
    let mut save_at = None;
    let mut next_poll = Instant::now();
    let mut tequila_seen = false;
    let mut last_error = None;
    loop {
        let mut message = MSG::default();
        while unsafe { PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) } != 0 {
            if message.message == WM_QUIT {
                return Ok(());
            }
            unsafe {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        let now = Instant::now();
        let bounds = game_bounds();
        let menu_bounds = menu.bounds;
        let (menu_changed, popup_changed) = STATE.with_borrow_mut(|state| {
            let Some(state) = state.as_mut() else {
                return (false, false);
            };
            let mut menu_changed = false;
            let mut popup_changed = false;
            // Tequila owns this file. Never write to it or to the legacy ViceTrack
            // ledger in this mode. A complete snapshot also reflects restored saves.
            if let Some(path) = tequila_file.as_deref()
                && now >= next_poll
            {
                next_poll = now + Duration::from_secs(1);
                match tequila::read(path) {
                    Ok(values) => {
                        let mut fresh = Ledger::default();
                        for (id, percent, date) in values {
                            fresh.record_at(id, percent, date);
                        }
                        for id in 1..=crate::catalog::COUNT {
                            let before = state.book.percent(id);
                            let after = fresh.percent(id);
                            if tequila_seen && before < 100 && after == 100 {
                                pending.push_back(id);
                            }
                            menu_changed |= before != after || state.book.date(id) != fresh.date(id);
                        }
                        state.book = fresh;
                        tequila_seen = true;
                        last_error = None;
                    }
                    Err(error) => {
                        let message = error.to_string();
                        if last_error.as_ref() != Some(&message) {
                            diagnostic(folder, &format!("Tequila: aguardando achievements.json ({}) — {message}. Ative Achievements no Tequila.", path.display()));
                            last_error = Some(message);
                        }
                    }
                }
            }
            for (id, percent) in receive.try_iter() {
                let before = state.book.percent(id);
                let already_platinum = state.book.percent(PLATINUM_ID) == 100;
                if state.book.record(id, percent) {
                    pending.push_back(id);
                    if !already_platinum && state.book.percent(PLATINUM_ID) == 100 {
                        pending.push_back(PLATINUM_ID);
                    }
                }
                if state.book.percent(id) != before {
                    menu_changed = true;
                    // Persist shortly after receiving updates, even if the game keeps sending them.
                    save_at.get_or_insert(now + Duration::from_millis(180));
                }
            }
            if let Some((when, path)) = save_at.zip(save)
                && now >= when
            {
                match state.book.save(path) {
                    Ok(()) => save_at = None,
                    Err(error) => {
                        diagnostic(folder, &format!("Falha ao salvar o progresso: {error}"));
                        save_at = Some(now + Duration::from_secs(5));
                    }
                }
            }

            let keys = [
                state.hotkey.virtual_key(),
                keyboard::VK_PRIOR,
                keyboard::VK_NEXT,
                keyboard::VK_L,
            ]
            .map(key_down);
            let pressed = |index: usize| keys[index] && !previous[index] && bounds.is_some();
            let click = CLICK.take().filter(|_| is_open && bounds.is_some());
            let editor_status = state.hotkey_editor.status();
            let editing =
                is_open && state.edit_hotkey(click, bounds.is_some(), &hotkey_file, folder);
            menu_changed |= editor_status != state.hotkey_editor.status();
            let shift = key_down(keyboard::VK_SHIFT);
            let hotkey_pressed = !editing && pressed(0) && !shortcut_modifier_down();
            if hotkey_pressed && !shift {
                is_open = !is_open;
            }
            if is_open
                && !editing
                && (click == Some(MenuAction::Preview) || (shift && hotkey_pressed))
            {
                is_open = false;
                if let Some(current) = state.notice.take()
                    && !current.is_preview
                {
                    pending.push_front(current.id);
                }
                popup_until = None;
                preview_pending = true;
            }
            if is_open && !editing {
                let page = state.page;
                if pressed(1) || click == Some(MenuAction::Previous) {
                    state.page = state.page.saturating_sub(1);
                }
                let last_page = (state.browse.ids(&state.catalog, &state.book).len().saturating_sub(1) / usize::from(PAGE_SIZE)) as u8;
                if pressed(2) || click == Some(MenuAction::Next) {
                    state.page = (state.page + 1).min(last_page);
                }
                let old_browse = state.browse;
                match click {
                    Some(MenuAction::Sort) => state.browse.next_sort(),
                    Some(MenuAction::Tier) => state.browse.next_tier(),
                    Some(MenuAction::Direction) => state.browse.descending = !state.browse.descending,
                    _ => {}
                }
                if old_browse != state.browse {
                    state.page = 0;
                    state.hover_card = None;
                    if let Err(error) = fs::write(&browse_file, state.browse.encode()) {
                        diagnostic(folder, &format!("Falha ao salvar a ordenação: {error}"));
                    }
                    menu_changed = true;
                }
                menu_changed |= page != state.page;
                let chosen = match click {
                    Some(MenuAction::Portuguese) => Language::Pt,
                    Some(MenuAction::English) => Language::En,
                    _ if pressed(3) => state.language.other(),
                    _ => state.language,
                };
                if chosen != state.language {
                    state.language = chosen;
                    if let Err(error) = fs::write(&language_file, chosen.code()) {
                        diagnostic(folder, &format!("Falha ao gravar o idioma: {error}"));
                    }
                    menu_changed = true;
                    popup_changed = true;
                }
            }
            if popup_until.is_some_and(|until| now >= until) {
                popup_until = None;
                state.notice = None;
            }
            if popup_until.is_none() && bounds.is_some() {
                let next = if std::mem::take(&mut preview_pending) {
                    Some(Notice {
                        id: 1,
                        is_preview: true,
                    })
                } else {
                    pending.pop_front().map(|id| Notice {
                        id,
                        is_preview: false,
                    })
                };
                if let Some(notice) = next {
                    state.notice = Some(notice);
                    popup_until = Some(now + Duration::from_secs(5));
                    popup_changed = true;
                }
            }
            previous = keys;
            if editing {
                previous[0] = key_down(state.hotkey.virtual_key());
            }
            let hover = if is_open
                && bounds.is_some()
                && !matches!(state.hotkey_editor, HotkeyEditor::Listening(_))
            {
                let ids = state.browse.ids(&state.catalog, &state.book);
                menu_bounds.and_then(|area| hovered_card(area, state.page, &ids))
            } else {
                None
            };
            if hover != state.hover_card {
                state.hover_card = hover;
                menu_changed = true;
            }
            (menu_changed, popup_changed)
        });
        menu.present(
            bounds
                .filter(|_| is_open)
                .map(|game| placement(game, MENU_SIZE, false)),
            menu_changed,
        );
        toast.present(
            bounds
                .filter(|_| popup_until.is_some())
                .map(|game| placement(game, TOAST_SIZE, true)),
            popup_changed,
        );
        std::thread::sleep(Duration::from_millis(25));
    }
}

fn run(module: HINSTANCE) {
    let Some(local) = progress::local_data() else {
        return;
    };
    let folder = local.join("ViceTrack");
    if fs::create_dir_all(&folder).is_err() {
        return;
    }
    let file = folder.join("progresso.txt");
    let tequila_file = std::env::current_exe().ok().and_then(|exe| {
        let data = std::env::var_os("LARP_DATA_DIR").map(PathBuf::from);
        tequila::data_file(&exe, data.as_deref(), &local)
    });
    let read_profile = |name| fs::read_to_string(folder.join(name));
    let mut catalog = Catalog::default();
    if let Ok(titles) = read_profile("conquistas.pt-BR.tsv") {
        catalog.apply_tsv(Language::Pt, &titles);
    }
    if let Ok(titles) = read_profile("conquistas.en.tsv") {
        catalog.apply_tsv(Language::En, &titles);
    }
    let language = read_profile("idioma.txt")
        .map(|saved| Language::from_code(&saved))
        .unwrap_or_default();
    let hotkey = Hotkey::load(&folder.join("atalho.txt")).unwrap_or_else(|error| {
        diagnostic(&folder, &format!("Falha ao ler o atalho: {error}"));
        Hotkey::default()
    });
    let images = Images::load(&folder.join("imagens"));
    let (book, writable) = if tequila_file.is_some() {
        diagnostic(&folder, "Tequila: lendo conquistas locais do port.");
        (Ledger::default(), false)
    } else {
        match Ledger::load(&file) {
            Ok(book) => (book, true),
            Err(error) => {
                diagnostic(
                    &folder,
                    &format!("Arquivo de progresso em modo de leitura: {error}"),
                );
                (Ledger::default(), false)
            }
        }
    };
    STATE.with_borrow_mut(|state| {
        *state = Some(GameState {
            catalog,
            images,
            language,
            book,
            page: 0,
            notice: None,
            hover_card: None,
            hotkey,
            hotkey_editor: HotkeyEditor::default(),
            browse: read_profile("menu-order.txt")
                .map(|text| Browse::decode(&text))
                .unwrap_or_default(),
        })
    });
    let (send, receive) = sync_channel(512);
    if tequila_file.is_none() {
        let input_folder = folder.clone();
        std::thread::spawn(move || listen(input_folder, send));
    } else {
        drop(send);
    }
    if let Err(error) = event_loop(
        module,
        &folder,
        writable.then_some(file.as_path()),
        receive,
        tequila_file,
    ) {
        diagnostic(&folder, &format!("Falha ao abrir a interface: {error}"));
    }
}

unsafe extern "system" fn worker(_: *mut c_void) -> u32 {
    let mut module = null_mut();
    if unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN,
            worker as *const () as *const u16,
            &mut module,
        )
    } != 0
    {
        run(module);
    }
    0
}

#[unsafe(no_mangle)]
extern "system" fn DllMain(_: HINSTANCE, reason: u32, _: *mut c_void) -> i32 {
    if reason == 1 {
        // The loader lock is released before Windows schedules the thread's entry point.
        let thread = unsafe {
            CreateThread(
                std::ptr::null(),
                0,
                Some(worker),
                std::ptr::null(),
                0,
                null_mut(),
            )
        };
        if !thread.is_null() {
            unsafe { CloseHandle(thread) };
        }
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recording_waits_for_a_fresh_key_press() {
        let held = |selected| CAPTURE_KEYS.map(|key| key == selected);
        let mut previous = held(keyboard::VK_F2);
        assert_eq!(capture_press(&mut previous, held(keyboard::VK_F2)), None);
        assert_eq!(capture_press(&mut previous, held(0)), None);
        assert_eq!(
            capture_press(&mut previous, held(keyboard::VK_F2)),
            Some(keyboard::VK_F2)
        );
        assert_eq!(capture_press(&mut previous, held(keyboard::VK_F2)), None);
        assert_eq!(
            capture_press(&mut previous, held(keyboard::VK_ESCAPE)),
            Some(keyboard::VK_ESCAPE)
        );
    }
}
