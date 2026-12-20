use std::{fs, io, path::Path};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_F1, VK_F2, VK_F12};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hotkey(VIRTUAL_KEY);

impl Default for Hotkey {
    fn default() -> Self {
        Self(VK_F2)
    }
}

impl Hotkey {
    pub(crate) fn from_key(key: VIRTUAL_KEY) -> Option<Self> {
        (VK_F1..=VK_F12).contains(&key).then_some(Self(key))
    }

    pub(crate) fn virtual_key(self) -> VIRTUAL_KEY {
        self.0
    }

    pub fn label(self) -> String {
        format!("F{}", self.0 - VK_F1 + 1)
    }

    pub(crate) fn load(path: &Path) -> io::Result<Self> {
        let saved = match fs::read_to_string(path) {
            Ok(saved) => saved,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(error),
        };
        Ok(saved
            .trim_start_matches('\u{feff}')
            .trim()
            .strip_prefix(['F', 'f'])
            .and_then(|number| number.parse::<VIRTUAL_KEY>().ok())
            .filter(|number| (1..=12).contains(number))
            .and_then(|number| Self::from_key(VK_F1 + number - 1))
            .unwrap_or_default())
    }

    pub(crate) fn save(self, path: &Path) -> io::Result<()> {
        let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&temporary, self.label())?;
        if let Err(error) = fs::rename(&temporary, path) {
            let _ = fs::remove_file(temporary);
            return Err(error);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_custom_key_and_reset_and_defaults_for_missing_or_invalid_files() {
        let folder = std::env::temp_dir().join(format!("vicetrack-hotkey-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join("atalho.txt");
        let default = Hotkey::default();
        assert_eq!(default.label(), "F2");
        assert_eq!(Hotkey::load(&path).unwrap(), default);

        let custom = Hotkey::from_key(VK_F12).unwrap();
        custom.save(&path).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "F12");
        assert_eq!(Hotkey::load(&path).unwrap(), custom);
        default.save(&path).unwrap();
        assert_eq!(Hotkey::load(&path).unwrap(), default);

        for invalid in ["", "F0", "F13", "F65535", "L"] {
            fs::write(&path, invalid).unwrap();
            assert_eq!(Hotkey::load(&path).unwrap(), default);
        }
        fs::remove_file(&path).unwrap();
        fs::remove_dir(&folder).unwrap();
    }
}
