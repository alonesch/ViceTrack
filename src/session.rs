use crate::{
    art::Images,
    catalog::{Catalog, Language, PLATINUM_ID},
    input::{self, Attach, Update},
    pe::GameLayout,
    progress::{self, Ledger},
    view::{Frame, LAST_PAGE, MENU_SIZE, MenuAction, TOAST_SIZE, action_at, card_at},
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
            Input::KeyboardAndMouse::{GetAsyncKeyState, VK_F8, VK_L, VK_NEXT, VK_PRIOR, VK_SHIFT},
            WindowsAndMessaging::*,
        },
    },
    w,
};

const CLASS: windows_sys::core::PCWSTR = w!("ViceTrack.Overlay");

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
            })
        }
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

fn hovered_card(area: Bounds, page: u8) -> Option<u8> {
    let mut cursor = POINT::default();
    if unsafe { GetCursorPos(&mut cursor) } == 0 {
        return None;
    }
    card_at(cursor.x - area.x, cursor.y - area.y, area.width, page)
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
    let mut popup_until = None;
    let mut pending = VecDeque::new();
    let mut preview_pending = false;
    let mut save_at = None;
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
        let keys = [VK_F8, VK_PRIOR, VK_NEXT, VK_L]
            .map(|code| (unsafe { GetAsyncKeyState(i32::from(code)) }) < 0);
        let pressed = |index: usize| keys[index] && !previous[index] && bounds.is_some();
        let (menu_changed, popup_changed) = STATE.with_borrow_mut(|state| {
            let Some(state) = state.as_mut() else {
                return (false, false);
            };
            let mut menu_changed = false;
            let mut popup_changed = false;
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

            let shift = unsafe { GetAsyncKeyState(i32::from(VK_SHIFT)) } < 0;
            if pressed(0) && !shift {
                is_open = !is_open;
            }
            let click = CLICK.take().filter(|_| bounds.is_some());
            if is_open && (click == Some(MenuAction::Preview) || (shift && pressed(0))) {
                is_open = false;
                if let Some(current) = state.notice.take()
                    && !current.is_preview
                {
                    pending.push_front(current.id);
                }
                popup_until = None;
                preview_pending = true;
            }
            if is_open {
                let page = state.page;
                if pressed(1) || click == Some(MenuAction::Previous) {
                    state.page = state.page.saturating_sub(1);
                }
                if pressed(2) || click == Some(MenuAction::Next) {
                    state.page = (state.page + 1).min(LAST_PAGE);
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
            let hover = if is_open && bounds.is_some() {
                menu_bounds.and_then(|area| hovered_card(area, state.page))
            } else {
                None
            };
            if hover != state.hover_card {
                state.hover_card = hover;
                menu_changed = true;
            }
            (menu_changed, popup_changed)
        });
        previous = keys;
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
    let images = Images::load(&folder.join("imagens"));
    let (book, writable) = match Ledger::load(&file) {
        Ok(book) => (book, true),
        Err(error) => {
            diagnostic(
                &folder,
                &format!("Arquivo de progresso em modo de leitura: {error}"),
            );
            (Ledger::default(), false)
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
        })
    });
    let (send, receive) = sync_channel(512);
    let input_folder = folder.clone();
    std::thread::spawn(move || listen(input_folder, send));
    if let Err(error) = event_loop(module, &folder, writable.then_some(file.as_path()), receive) {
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
