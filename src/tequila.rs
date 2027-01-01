//! Read-only adapter for the shared Tequila Classic / Native achievement store.
use crate::catalog::COUNT;
use serde_json::Value;
use std::{
    io::{self, Read},
    path::{Path, PathBuf},
};

const TITLE: &str = "7952987A";
const MAX_FILE: u64 = 1 << 20;
pub type Snapshot = Vec<(u8, u8, Option<u64>)>;

/// Tequila's launcher passes LARP_DATA_DIR to both engines. A portable install
/// can also use a data directory next to tequila.exe.
pub fn data_file(executable: &Path, data_dir: Option<&Path>, local: &Path) -> Option<PathBuf> {
    if !executable
        .file_name()?
        .to_str()?
        .eq_ignore_ascii_case("tequila.exe")
    {
        return None;
    }
    let root = data_dir
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_owned)
        .unwrap_or_else(|| {
            let portable = executable.parent().unwrap_or(Path::new(".")).join("data");
            if portable.is_dir() {
                portable
            } else {
                local.join("larp").join("data")
            }
        });
    Some(root.join(TITLE).join("achievements.json"))
}

/// Reject other titles, unsupported schemas and malformed entries. Tequila's
/// synthetic ID 1000 is deliberately ignored; ViceTrack derives its platinum.
pub fn snapshot(bytes: &[u8]) -> Result<Snapshot, &'static str> {
    let root: Value = serde_json::from_slice(bytes).map_err(|_| "JSON inválido")?;
    if root.get("schema").and_then(Value::as_u64) != Some(1) {
        return Err("versão de arquivo incompatível");
    }
    if !root
        .get("title_id")
        .and_then(Value::as_str)
        .is_some_and(|s| s.eq_ignore_ascii_case(TITLE))
    {
        return Err("identificador de jogo incompatível");
    }
    let entries = root
        .get("entries")
        .and_then(Value::as_object)
        .ok_or("lista de conquistas ausente")?;
    let mut values = Vec::new();
    for (key, entry) in entries {
        let Ok(id) = key.parse::<u8>() else { continue };
        if !(1..=COUNT).contains(&id) {
            continue;
        }
        let percent = entry
            .get("percent")
            .and_then(Value::as_u64)
            .filter(|&n| n <= 100)
            .ok_or("percentual inválido")?;
        let date = (percent == 100)
            .then(|| entry.get("unlocked_at").and_then(Value::as_u64))
            .flatten()
            .filter(|&d| d > 0);
        values.push((id, percent as u8, date));
    }
    Ok(values)
}

pub fn read(path: &Path) -> io::Result<Snapshot> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(MAX_FILE + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_FILE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "arquivo muito grande",
        ));
    }
    snapshot(&bytes).map_err(|message| io::Error::new(io::ErrorKind::InvalidData, message))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_modes_share_the_title_file_and_ignore_platinum() {
        let data = br#"{"schema":1,"title_id":"7952987A","entries":{"27":{"percent":38},"1":{"percent":100,"unlocked_at":1700000000},"1000":{"percent":100}}}"#;
        let mut result = snapshot(data).unwrap();
        result.sort_unstable();
        assert_eq!(result, [(1, 100, Some(1700000000)), (27, 38, None)]);
        assert_eq!(
            data_file(
                Path::new("C:/Tequila/tequila.exe"),
                Some(Path::new("D:/data")),
                Path::new("local")
            ),
            Some(
                PathBuf::from("D:/data")
                    .join(TITLE)
                    .join("achievements.json")
            )
        );
        assert!(
            data_file(
                Path::new("larp.exe"),
                Some(Path::new("data")),
                Path::new("local")
            )
            .is_none()
        );
    }

    #[test]
    fn invalid_files_are_not_treated_as_empty_progress() {
        for data in [
            r#"{"schema":2,"title_id":"7952987A","entries":{}}"#,
            r#"{"schema":1,"title_id":"00000000","entries":{}}"#,
            r#"{"schema":1,"title_id":"7952987A","entries":{"27":{"percent":101}}}"#,
            "{",
        ] {
            assert!(snapshot(data.as_bytes()).is_err());
        }
    }
}
