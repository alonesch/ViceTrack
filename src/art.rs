use crate::catalog::PLATINUM_ID;
use std::{ffi::c_void, os::windows::ffi::OsStrExt, path::Path, ptr::null_mut};
use windows_sys::Win32::Graphics::{
    Gdi::{GdiFlush, HDC},
    GdiPlus::{
        GdipCreateFromHDC, GdipDeleteGraphics, GdipDisposeImage, GdipDrawImageRectI,
        GdipLoadImageFromFile, GdipLoadImageFromStream, GdipSetInterpolationMode, GdiplusShutdown,
        GdiplusStartup, GdiplusStartupInput, GpImage, InterpolationModeHighQualityBicubic,
    },
};

use windows_sys::Win32::UI::Shell::SHCreateMemStream;

const BUNDLED: [&[u8]; PLATINUM_ID as usize] = [
    include_bytes!("../assets/achievements/1.jpg"),
    include_bytes!("../assets/achievements/2.jpg"),
    include_bytes!("../assets/achievements/3.jpg"),
    include_bytes!("../assets/achievements/4.jpg"),
    include_bytes!("../assets/achievements/5.jpg"),
    include_bytes!("../assets/achievements/6.jpg"),
    include_bytes!("../assets/achievements/7.jpg"),
    include_bytes!("../assets/achievements/8.jpg"),
    include_bytes!("../assets/achievements/9.jpg"),
    include_bytes!("../assets/achievements/10.jpg"),
    include_bytes!("../assets/achievements/11.jpg"),
    include_bytes!("../assets/achievements/12.jpg"),
    include_bytes!("../assets/achievements/13.jpg"),
    include_bytes!("../assets/achievements/14.jpg"),
    include_bytes!("../assets/achievements/15.jpg"),
    include_bytes!("../assets/achievements/16.jpg"),
    include_bytes!("../assets/achievements/17.jpg"),
    include_bytes!("../assets/achievements/18.jpg"),
    include_bytes!("../assets/achievements/19.jpg"),
    include_bytes!("../assets/achievements/20.jpg"),
    include_bytes!("../assets/achievements/21.jpg"),
    include_bytes!("../assets/achievements/22.jpg"),
    include_bytes!("../assets/achievements/23.jpg"),
    include_bytes!("../assets/achievements/24.jpg"),
    include_bytes!("../assets/achievements/25.jpg"),
    include_bytes!("../assets/achievements/26.jpg"),
    include_bytes!("../assets/achievements/27.jpg"),
    include_bytes!("../assets/achievements/28.jpg"),
    include_bytes!("../assets/achievements/29.jpg"),
    include_bytes!("../assets/achievements/30.jpg"),
    include_bytes!("../assets/achievements/31.jpg"),
    include_bytes!("../assets/achievements/32.jpg"),
    include_bytes!("../assets/achievements/33.jpg"),
    include_bytes!("../assets/achievements/34.jpg"),
    include_bytes!("../assets/achievements/35.jpg"),
    include_bytes!("../assets/achievements/36.jpg"),
    include_bytes!("../assets/achievements/37.jpg"),
    include_bytes!("../assets/achievements/38.jpg"),
    include_bytes!("../assets/achievements/39.jpg"),
    include_bytes!("../assets/achievements/40.jpg"),
    include_bytes!("../assets/achievements/41.jpg"),
    include_bytes!("../assets/achievements/42.jpg"),
    include_bytes!("../assets/achievements/43.jpg"),
    include_bytes!("../assets/achievements/44.jpg"),
    include_bytes!("../assets/achievements/45.jpg"),
    include_bytes!("../assets/achievements/46.jpg"),
    include_bytes!("../assets/achievements/47.jpg"),
    include_bytes!("../assets/achievements/48.jpg"),
    include_bytes!("../assets/achievements/49.jpg"),
    include_bytes!("../assets/achievements/50.jpg"),
    include_bytes!("../assets/achievements/51.jpg"),
    include_bytes!("../assets/achievements/52.jpg"),
    include_bytes!("../assets/achievements/53.jpg"),
    include_bytes!("../assets/achievements/54.jpg"),
    include_bytes!("../assets/achievements/55.jpg"),
];

pub struct Images {
    token: usize,
    files: [*mut GpImage; PLATINUM_ID as usize],
    streams: [*mut c_void; PLATINUM_ID as usize],
}

impl Images {
    pub fn load(directory: &Path) -> Self {
        let mut images = Self {
            token: 0,
            files: [null_mut(); PLATINUM_ID as usize],
            streams: [null_mut(); PLATINUM_ID as usize],
        };
        let config = GdiplusStartupInput {
            GdiplusVersion: 1,
            ..Default::default()
        };
        if unsafe { GdiplusStartup(&mut images.token, &config, null_mut()) } != 0 {
            images.token = 0;
            return images;
        }
        for (index, target) in images.files.iter_mut().enumerate() {
            let path = directory.join(format!("{}.jpg", index + 1));
            if path.is_file() {
                let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
                let mut image = null_mut();
                if unsafe { GdipLoadImageFromFile(wide.as_ptr(), &mut image) } == 0 {
                    *target = image;
                    continue;
                }
            }
            let bytes = BUNDLED[index];
            let stream = unsafe { SHCreateMemStream(bytes.as_ptr(), bytes.len() as u32) };
            if !stream.is_null() {
                let mut image = null_mut();
                if unsafe { GdipLoadImageFromStream(stream, &mut image) } == 0 {
                    *target = image;
                    // The decoder may still read the stream when drawing the image.
                    images.streams[index] = stream;
                } else {
                    unsafe { release_stream(stream) };
                }
            }
        }
        images
    }

    pub fn count(&self) -> usize {
        self.files.iter().filter(|image| !image.is_null()).count()
    }

    pub(crate) fn draw(&self, dc: HDC, id: u8, x: i32, y: i32, size: i32) -> bool {
        let Some(image) = id
            .checked_sub(1)
            .and_then(|index| self.files.get(usize::from(index)))
        else {
            return false;
        };
        if image.is_null() || size <= 0 {
            return false;
        }
        let mut context = null_mut();
        unsafe {
            GdiFlush();
            if GdipCreateFromHDC(dc, &mut context) != 0 || context.is_null() {
                return false;
            }
            GdipSetInterpolationMode(context, InterpolationModeHighQualityBicubic);
            let status = GdipDrawImageRectI(context, *image, x, y, size, size);
            GdipDeleteGraphics(context);
            status == 0
        }
    }
}

impl Drop for Images {
    fn drop(&mut self) {
        if self.token == 0 {
            return;
        }
        unsafe {
            for image in self.files.iter().filter(|image| !image.is_null()) {
                GdipDisposeImage(*image);
            }
            for &stream in self.streams.iter().filter(|stream| !stream.is_null()) {
                release_stream(stream);
            }
            GdiplusShutdown(self.token);
        }
    }
}

// IStream inherits the first three entries of the IUnknown COM ABI.
#[repr(C)]
struct UnknownVtable {
    query_interface: *const c_void,
    add_ref: *const c_void,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
}

unsafe fn release_stream(stream: *mut c_void) {
    let vtable = unsafe { *stream.cast::<*const UnknownVtable>() };
    unsafe { ((*vtable).release)(stream) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_bundled_images_decode_without_external_files() {
        let no_overrides = Path::new("target/vicetrack-test-no-art-overrides");
        let images = Images::load(no_overrides);
        assert_eq!(images.count(), usize::from(PLATINUM_ID));
    }
}
