//! Small reader for the PE32+ structures required by the game adapter.
use std::{io, path::Path};

const HTTP: &str = "libHttpClient.GDK.dll";
const NAMES: [&str; 2] = [
    "HCHttpCallRequestSetRequestBodyBytes",
    "HCHttpCallRequestSetRequestBodyString",
];

fn number<const N: usize>(bytes: &[u8], at: usize) -> Option<[u8; N]> {
    bytes.get(at..at.checked_add(N)?)?.try_into().ok()
}
fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(number(bytes, at)?))
}
fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(number(bytes, at)?))
}
fn u64_at(bytes: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(number(bytes, at)?))
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ImageId {
    pub timestamp: u32,
    pub size: u32,
}

struct Header {
    identity: ImageId,
    sections: usize,
    section_count: usize,
    directories: usize,
}

impl Header {
    fn parse(bytes: &[u8]) -> Option<Self> {
        if bytes.get(..2)? != b"MZ" {
            return None;
        }
        let pe = u32_at(bytes, 0x3c)? as usize;
        if number::<4>(bytes, pe)? != *b"PE\0\0" {
            return None;
        }
        if u16_at(bytes, pe + 4)? != 0x8664 {
            return None;
        }
        let optional = pe + 24;
        if u16_at(bytes, optional)? != 0x20b || u32_at(bytes, optional + 108)? < 2 {
            return None;
        }
        Some(Self {
            identity: ImageId {
                timestamp: u32_at(bytes, pe + 8)?,
                size: u32_at(bytes, optional + 56)?,
            },
            sections: optional + usize::from(u16_at(bytes, pe + 20)?),
            section_count: usize::from(u16_at(bytes, pe + 6)?),
            directories: optional + 112,
        })
    }
}
pub fn image_id(header: &[u8]) -> Option<ImageId> {
    Some(Header::parse(header)?.identity)
}

struct Pe<'a> {
    bytes: &'a [u8],
    header: Header,
}

impl<'a> Pe<'a> {
    fn open(bytes: &'a [u8]) -> Option<Self> {
        Some(Self {
            bytes,
            header: Header::parse(bytes)?,
        })
    }

    fn offset(&self, rva: u32) -> Option<usize> {
        for index in 0..self.header.section_count {
            let section = self.header.sections + 40 * index;
            let start = u32_at(self.bytes, section + 12)?;
            if let Some(displacement) = rva.checked_sub(start)
                && displacement < u32_at(self.bytes, section + 16)?
            {
                let offset = u32_at(self.bytes, section + 20)?.checked_add(displacement)? as usize;
                return (offset < self.bytes.len()).then_some(offset);
            }
        }
        None
    }

    fn name(&self, rva: u32) -> Option<&'a str> {
        let rest = self.bytes.get(self.offset(rva)?..)?;
        let limit = rest.len().min(512);
        let length = rest[..limit].iter().position(|&b| b == 0)?;
        std::str::from_utf8(&rest[..length]).ok()
    }

    fn http_slots(&self) -> Option<[u32; 2]> {
        let directory = u32_at(self.bytes, self.header.directories + 8)?;
        let count = (u32_at(self.bytes, self.header.directories + 12)? / 20).clamp(1, 4096);
        for index in 0..count {
            let descriptor = self.offset(directory.checked_add(20 * index)?)?;
            let library = u32_at(self.bytes, descriptor + 12)?;
            if library == 0 {
                break;
            }
            if !self.name(library)?.eq_ignore_ascii_case(HTTP) {
                continue;
            }
            let slots = u32_at(self.bytes, descriptor + 16)?;
            let lookup = match u32_at(self.bytes, descriptor)? {
                0 => slots,
                value => value,
            };
            let mut target = [0; 2];
            for entry in 0..8192 {
                let item = u64_at(self.bytes, self.offset(lookup.checked_add(8 * entry)?)?)?;
                if item == 0 {
                    break;
                }
                if let Ok(name_rva) = u32::try_from(item)
                    && let Some(name) = self.name(name_rva.checked_add(2)?)
                    && let Some(position) = NAMES.iter().position(|expected| *expected == name)
                {
                    target[position] = slots.checked_add(8 * entry)?;
                }
            }
            return (!target.contains(&0)).then_some(target);
        }
        None
    }

    fn http_exports(&self) -> Option<[u32; 2]> {
        let directory = u32_at(self.bytes, self.header.directories)?;
        let size = u32_at(self.bytes, self.header.directories + 4)?;
        let at = self.offset(directory)?;
        let function_count = u32_at(self.bytes, at + 20)?;
        let name_count = u32_at(self.bytes, at + 24)?.min(65536);
        let functions = u32_at(self.bytes, at + 28)?;
        let names = u32_at(self.bytes, at + 32)?;
        let ordinals = u32_at(self.bytes, at + 36)?;
        let mut target = [0; 2];
        for index in 0..name_count {
            let name_rva = u32_at(self.bytes, self.offset(names.checked_add(4 * index)?)?)?;
            if let Some(name) = self.name(name_rva)
                && let Some(position) = NAMES.iter().position(|expected| *expected == name)
            {
                let ordinal = u32::from(u16_at(
                    self.bytes,
                    self.offset(ordinals.checked_add(2 * index)?)?,
                )?);
                if ordinal >= function_count {
                    return None;
                }
                let rva = u32_at(
                    self.bytes,
                    self.offset(functions.checked_add(4 * ordinal)?)?,
                )?;
                if rva == 0
                    || rva >= self.header.identity.size
                    || (directory..directory.checked_add(size)?).contains(&rva)
                {
                    return None;
                }
                target[position] = rva;
            }
        }
        (!target.contains(&0)).then_some(target)
    }
}

#[derive(Debug)]
pub struct GameLayout {
    pub game: ImageId,
    pub http: ImageId,
    pub slots: [u32; 2],
    pub exports: [u32; 2],
}

impl GameLayout {
    pub fn read(game_dir: &Path) -> io::Result<Self> {
        let game_bytes = std::fs::read(game_dir.join("game_scarlett_master.exe"))?;
        let http_bytes = std::fs::read(game_dir.join(HTTP))?;
        Self::from_images(&game_bytes, &http_bytes).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "Importações de conquistas incompatíveis",
            )
        })
    }

    pub fn from_images(game_bytes: &[u8], http_bytes: &[u8]) -> Option<Self> {
        let game = Pe::open(game_bytes)?;
        let http = Pe::open(http_bytes)?;
        let slots = game.http_slots()?;
        if slots
            .iter()
            .any(|slot| slot % 8 != 0 || game.header.identity.size.saturating_sub(*slot) < 8)
        {
            return None;
        }
        Some(Self {
            game: game.header.identity,
            http: http.header.identity,
            slots,
            exports: http.http_exports()?,
        })
    }
}
