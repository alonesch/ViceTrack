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
    dates: [Option<u64>; COUNT as usize],
}

impl Default for Ledger {
    fn default() -> Self {
        Self {
            percentages: [0; COUNT as usize],
            dates: [None; COUNT as usize],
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

    pub fn date(&self, id: u8) -> Option<u64> {
        if id == PLATINUM_ID {
            // The platinum is earned when the last base achievement is earned.
            // Its date is unknown if any base date is missing.
            return self
                .dates
                .iter()
                .copied()
                .collect::<Option<Vec<_>>>()?
                .into_iter()
                .max();
        }
        id.checked_sub(1)
            .and_then(|i| self.dates.get(usize::from(i)))
            .copied()
            .flatten()
    }

    pub fn record(&mut self, id: u8, percent: u8) -> bool {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .map(|d| d.as_secs());
        let date = if self.percent(id) < 100 && percent == 100 {
            now
        } else {
            None
        };
        self.record_at(id, percent, date)
    }

    /// A missing timestamp remains unknown, including for imported progress.
    pub fn record_at(&mut self, id: u8, percent: u8, date: Option<u64>) -> bool {
        if !(1..=COUNT).contains(&id) || percent > 100 {
            return false;
        }
        let slot = &mut self.percentages[usize::from(id - 1)];
        let newly_unlocked = *slot < 100 && percent == 100;
        *slot = (*slot).max(percent);
        if percent == 100 && self.dates[usize::from(id - 1)].is_none() {
            self.dates[usize::from(id - 1)] = date.filter(|&d| d > 0);
        }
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
                result.record_at((index + 1) as u8, percent, None);
            }
        }
        if let Ok(text) = fs::read_to_string(path.with_extension("dates.json"))
            && let Ok(dates) = serde_json::from_str::<serde_json::Value>(&text)
        {
            for id in 1..=COUNT {
                if result.percent(id) == 100 {
                    result.dates[usize::from(id - 1)] = dates
                        .get(id.to_string())
                        .and_then(|v| v.as_u64())
                        .filter(|&d| d > 0);
                }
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
        fs::rename(temporary, path)?;
        let dates: serde_json::Map<String, Value> = (1..=COUNT)
            .filter_map(|id| Some((id.to_string(), Value::from(self.date(id)?))))
            .collect();
        let date_path = path.with_extension("dates.json");
        let temporary = date_path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&temporary, Value::Object(dates).to_string())?;
        fs::rename(temporary, date_path)
    }
}

pub fn local_data() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
}
