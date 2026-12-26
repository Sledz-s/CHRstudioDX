use std::fs;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct BinaryDocument {
    pub data: Vec<u8>,
    pub path: Option<PathBuf>,
    pub dirty: bool,
}

impl BinaryDocument {
    pub fn new_workspace() -> Self {
        Self {
            data: vec![0; 8 * 1024],
            path: None,
            dirty: false,
        }
    }

    pub fn load(&mut self, path: &Path) -> Result<(), String> {
        if path.extension().and_then(|v| v.to_str()).is_some_and(|s| s.eq_ignore_ascii_case("zip")) {
            return Err("Archiwa ZIP nie są obsługiwane. Otwórz surowy plik ROM, CHR, BIN lub inny plik binarny.".into());
        }
        let bytes = fs::read(path).map_err(|e| format!("Nie udało się otworzyć pliku: {e}"))?;
        if bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"PK\x05\x06") || bytes.starts_with(b"PK\x07\x08") {
            return Err("To archiwum ZIP. CHRstudioDX otwiera surowe dane binarne, a nie archiwa ZIP.".into());
        }
        self.data = bytes;
        self.path = Some(path.to_path_buf());
        self.dirty = false;
        Ok(())
    }

    pub fn create(&mut self, size: usize, fill: u8) {
        self.data = vec![fill; size];
        self.path = None;
        self.dirty = true;
    }

    pub fn resize(&mut self, size: usize, fill: u8) {
        self.data.resize(size, fill);
        self.dirty = true;
    }

    pub fn save(&mut self) -> Result<(), String> {
        let path = self.path.clone().ok_or_else(|| "Najpierw wybierz Save As.".to_string())?;
        self.save_as(&path)
    }

    pub fn save_as(&mut self, path: &Path) -> Result<(), String> {
        if path.extension().and_then(|v| v.to_str()).is_some_and(|s| s.eq_ignore_ascii_case("zip")) {
            return Err("CHRstudioDX zapisuje surowe dane binarne, nie archiwa ZIP. Wybierz inne rozszerzenie.".into());
        }
        fs::write(path, &self.data).map_err(|e| format!("Nie udało się zapisać pliku: {e}"))?;
        self.path = Some(path.to_path_buf());
        self.dirty = false;
        Ok(())
    }

}
