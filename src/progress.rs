use crate::catalog::{COUNT, PLATINUM_ID};
use serde_json::Value;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

fn integer(value: &Value) -> Option<u8> {
    match value {
        Value::String(inner) => inner.parse().ok(),
        _ => value.as_u64().and_then(|n| n.try_into().ok()),
    }
}

pub fn updates(input: &[u8]) -> std::vec::IntoIter<(u8, u8)> {
    let mut events = Vec::new();
    if let Ok(value) = serde_json::from_slice::<Value>(input)
        && value.get("action").and_then(Value::as_str) == Some("progressUpdate")
        && let Some(items) = value.get("achievements").and_then(Value::as_array)
    {
        events.extend(items.iter().filter_map(|item| {
            let id = integer(item.get("id")?)?;
            let percent = integer(item.get("percentComplete")?)?;
            ((1..=COUNT).contains(&id) && percent <= 100).then_some((id, percent))
        }));
    }
    events.into_iter()
}

pub struct Ledger {
    percentages: [u8; COUNT as usize],
}

impl Default for Ledger {
    fn default() -> Self {
        Self {
            percentages: [0; COUNT as usize],
        }
    }
}

impl Ledger {
    pub fn percent(&self, id: u8) -> u8 {
        if id == PLATINUM_ID {
            return (self.unlocked() * 100 / usize::from(COUNT)) as u8;
        }
        id.checked_sub(1)
            .and_then(|index| self.percentages.get(usize::from(index)))
            .copied()
            .unwrap_or(0)
    }

    pub fn record(&mut self, id: u8, percent: u8) -> bool {
        if !(1..=COUNT).contains(&id) || percent > 100 {
            return false;
        }
        let slot = &mut self.percentages[usize::from(id - 1)];
        let newly_unlocked = *slot < 100 && percent == 100;
        *slot = (*slot).max(percent);
        newly_unlocked
    }

    pub fn unlocked(&self) -> usize {
        self.percentages
            .iter()
            .filter(|&&value| value == 100)
            .count()
    }

    pub fn load(path: &Path) -> io::Result<Self> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(error),
        };
        let mut result = Self::default();
        for (index, value) in text
            .split_ascii_whitespace()
            .take(usize::from(COUNT))
            .enumerate()
        {
            if let Ok(percent) = value.parse() {
                result.record((index + 1) as u8, percent);
            }
        }
        Ok(result)
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        use std::io::Write;
        let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut file = fs::File::create(&temporary)?;
        for percent in self.percentages {
            writeln!(file, "{percent}")?;
        }
        file.sync_all()?;
        drop(file);
        fs::rename(temporary, path)
    }
}

pub fn local_data() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
}
