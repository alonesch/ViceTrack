use crate::{
    pe::{GameLayout, ImageId, image_id},
    progress::updates,
};
use std::{
    ffi::{c_char, c_void},
    io,
    mem::{size_of, transmute},
    path::PathBuf,
    ptr::null_mut,
    sync::{
        OnceLock,
        atomic::{AtomicUsize, Ordering},
        mpsc::SyncSender,
    },
};
use windows_sys::Win32::{
    Foundation::HMODULE,
    System::{
        Diagnostics::Debug::ReadProcessMemory,
        Memory::{
            MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE, PAGE_EXECUTE_READ,
            PAGE_EXECUTE_READWRITE, PAGE_EXECUTE_WRITECOPY, PAGE_GUARD, PAGE_NOACCESS,
            PAGE_READWRITE, VirtualProtect, VirtualQuery,
        },
        ProcessStatus::{K32EnumProcessModules, K32GetModuleBaseNameW},
        Threading::GetCurrentProcess,
    },
};

pub type Update = (u8, u8);
type BytesFn = unsafe extern "system" fn(*mut c_void, *const u8, u32) -> i32;
type TextFn = unsafe extern "system" fn(*mut c_void, *const c_char) -> i32;
const MAX_BODY: usize = 32_768;
const FAILED: i32 = 0x80004005u32 as i32;
static BYTES: AtomicUsize = AtomicUsize::new(0);
static TEXT: AtomicUsize = AtomicUsize::new(0);
static SINK: OnceLock<SyncSender<Update>> = OnceLock::new();

fn report(body: &[u8]) {
    if let Some(sender) = SINK.get()
        && body
            .windows(b"progressUpdate".len())
            .any(|fragment| fragment == b"progressUpdate")
    {
        for event in updates(body) {
            let _ = sender.try_send(event);
        }
    }
}

unsafe extern "system" fn body_bytes(request: *mut c_void, data: *const u8, length: u32) -> i32 {
    let address = BYTES.load(Ordering::Acquire);
    if address == 0 {
        return FAILED;
    }
    // SAFETY: the original target is checked against the game's own library export before publication.
    let original: BytesFn = unsafe { transmute(address) };
    let result = unsafe { original(request, data, length) };
    if result >= 0 && !data.is_null() && (length as usize) <= MAX_BODY {
        // The caller owns the input until this function returns.
        report(unsafe { std::slice::from_raw_parts(data, length as usize) });
    }
    result
}

unsafe extern "system" fn body_text(request: *mut c_void, data: *const c_char) -> i32 {
    let address = TEXT.load(Ordering::Acquire);
    if address == 0 {
        return FAILED;
    }
    let original: TextFn = unsafe { transmute(address) };
    let result = unsafe { original(request, data) };
    if result >= 0 && !data.is_null() {
        let data = data.cast::<u8>();
        // The API requires a NUL-terminated input string. Stop as soon as it ends.
        if let Some(length) = (0..MAX_BODY).find(|&at| unsafe { data.add(at).read() } == 0) {
            report(unsafe { std::slice::from_raw_parts(data, length) });
        }
    }
    result
}

pub fn game_directory() -> io::Result<PathBuf> {
    if let Some(path) = std::env::var_os("LARP_GAME_DIR").filter(|path| !path.is_empty()) {
        return Ok(PathBuf::from(path));
    }
    let executable = std::env::current_exe()?;
    let root = executable
        .parent()
        .and_then(|path| path.parent())
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Pasta do Larp"))?;
    let config = std::fs::read_to_string(root.join("game-dir.txt"))?;
    let directory = config
        .trim()
        .trim_start_matches('\u{feff}')
        .trim_matches('"');
    if directory.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "Pasta do jogo não configurada",
        ));
    }
    Ok(PathBuf::from(directory))
}

fn read<const N: usize>(address: usize) -> Option<[u8; N]> {
    let mut bytes = [0; N];
    let mut count = 0;
    let copied = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            address as *const c_void,
            bytes.as_mut_ptr().cast(),
            N,
            &mut count,
        )
    };
    (copied != 0 && count == N).then_some(bytes)
}

fn find_game(identity: ImageId) -> Option<usize> {
    let mut modules = [null_mut::<c_void>(); 1024];
    let mut reported = 0;
    let process = unsafe { GetCurrentProcess() };
    if unsafe {
        K32EnumProcessModules(
            process,
            modules.as_mut_ptr(),
            size_of::<[HMODULE; 1024]>() as u32,
            &mut reported,
        )
    } == 0
    {
        return None;
    }
    let count = (reported as usize / size_of::<HMODULE>()).min(modules.len());
    modules[..count].iter().copied().find_map(|handle| {
        let mut name = [0u16; 260];
        let len =
            unsafe { K32GetModuleBaseNameW(process, handle, name.as_mut_ptr(), name.len() as u32) }
                as usize;
        let name = String::from_utf16_lossy(name.get(..len)?).to_ascii_lowercase();
        if !(name.starts_with("larp-image-") || name == "game_scarlett_master.exe") {
            return None;
        }
        let address = handle as usize;
        (image_id(&read::<4096>(address)?)? == identity).then_some(address)
    })
}

fn exchange(slot: usize, before: usize, after: usize) -> bool {
    let mut page = MEMORY_BASIC_INFORMATION::default();
    let pointer = slot as *mut usize;
    if unsafe {
        VirtualQuery(
            pointer.cast(),
            &mut page,
            size_of::<MEMORY_BASIC_INFORMATION>(),
        )
    } == 0
        || page.State != MEM_COMMIT
        || page.Protect & (PAGE_GUARD | PAGE_NOACCESS) != 0
    {
        return false;
    }
    let executable = matches!(
        page.Protect & 0xff,
        PAGE_EXECUTE | PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY
    );
    let writable = if executable {
        PAGE_EXECUTE_READWRITE
    } else {
        PAGE_READWRITE
    };
    let mut old = 0;
    if unsafe { VirtualProtect(pointer.cast(), size_of::<usize>(), writable, &mut old) } == 0 {
        return false;
    }
    // SAFETY: only called for an aligned IAT slot in the validated mapped PE.
    let success = unsafe { AtomicUsize::from_ptr(pointer) }
        .compare_exchange(before, after, Ordering::AcqRel, Ordering::Acquire)
        .is_ok();
    let mut ignored = 0;
    unsafe { VirtualProtect(pointer.cast(), size_of::<usize>(), old, &mut ignored) };
    success
}

pub enum Attach {
    Waiting,
    Active,
    Conflict,
}

pub fn attach(layout: &GameLayout, sink: &SyncSender<Update>) -> Attach {
    let Some(game) = find_game(layout.game) else {
        return Attach::Waiting;
    };
    let slots = layout.slots.map(|offset| game + offset as usize);
    let [Some(first), Some(second)] = slots.map(|slot| read::<8>(slot).map(usize::from_le_bytes))
    else {
        return Attach::Waiting;
    };
    let Some(base) = first.checked_sub(layout.exports[0] as usize) else {
        return Attach::Waiting;
    };
    if base % 4096 != 0
        || base.checked_add(layout.exports[1] as usize) != Some(second)
        || read::<4096>(base).and_then(|bytes| image_id(&bytes)) != Some(layout.http)
    {
        return Attach::Waiting;
    }
    let _ = SINK.set(sink.clone());
    BYTES.store(first, Ordering::Release);
    TEXT.store(second, Ordering::Release);
    let bytes_hook = body_bytes as BytesFn as usize;
    let text_hook = body_text as TextFn as usize;
    if !exchange(slots[0], first, bytes_hook) {
        return Attach::Conflict;
    }
    if !exchange(slots[1], second, text_hook) {
        exchange(slots[0], bytes_hook, first);
        return Attach::Conflict;
    }
    Attach::Active
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{ffi::CString, sync::mpsc::sync_channel};

    unsafe extern "system" fn succeeded(_: *mut c_void, _: *const u8, _: u32) -> i32 {
        7
    }
    unsafe extern "system" fn accepted(_: *mut c_void, _: *const c_char) -> i32 {
        0
    }

    #[test]
    fn callbacks_forward_and_observe_both_http_apis() {
        let (sender, receiver) = sync_channel(4);
        SINK.set(sender).unwrap();
        BYTES.store(succeeded as BytesFn as usize, Ordering::Release);
        TEXT.store(accepted as TextFn as usize, Ordering::Release);
        let packet =
            br#"{"action":"progressUpdate","achievements":[{"id":7,"percentComplete":100}]}"#;
        let text = CString::new(
            br#"{"action":"progressUpdate","achievements":[{"id":"8","percentComplete":23}]}"#
                .as_slice(),
        )
        .unwrap();
        assert_eq!(
            unsafe { body_bytes(null_mut(), packet.as_ptr(), packet.len() as u32) },
            7
        );
        assert_eq!(unsafe { body_text(null_mut(), text.as_ptr()) }, 0);
        assert_eq!(receiver.try_recv().unwrap(), (7, 100));
        assert_eq!(receiver.try_recv().unwrap(), (8, 23));
    }
}
