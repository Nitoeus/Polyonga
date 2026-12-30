//! A temporary file that disappears with the program, even after a crash.

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::sync::atomic::{AtomicU32, Ordering};

pub struct ScratchFile {
    file: File,
    end: u64,
}

impl ScratchFile {
    pub fn create() -> Result<Self, String> {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("polyonga-undo-{}-{number}.tmp", std::process::id()));
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            const DELETE_ON_CLOSE: u32 = 0x0400_0000;
            options.custom_flags(DELETE_ON_CLOSE);
        }
        let fail = |e: std::io::Error| format!("could not create {}: {e}", path.display());
        let file = options.open(&path).map_err(fail)?;
        // An open file stays usable without its name.
        #[cfg(unix)]
        std::fs::remove_file(&path).map_err(fail)?;
        Ok(Self { file, end: 0 })
    }

    /// Returns where the bytes begin.
    pub fn append(&mut self, bytes: &[u8]) -> Result<u64, String> {
        let start = self.end;
        let write = |file: &mut File| {
            file.seek(SeekFrom::Start(start))?;
            file.write_all(bytes)
        };
        write(&mut self.file).map_err(|e| format!("could not write the temporary file: {e}"))?;
        self.end += bytes.len() as u64;
        Ok(start)
    }

    /// Reads bytes and cuts the file off where they began.
    pub fn take(&mut self, start: u64, length: u64) -> Result<Vec<u8>, String> {
        let mut bytes = vec![0; length as usize];
        let read = |file: &mut File, bytes: &mut [u8]| {
            file.seek(SeekFrom::Start(start))?;
            file.read_exact(bytes)?;
            file.set_len(start)
        };
        read(&mut self.file, &mut bytes).map_err(|e| format!("could not read the temporary file: {e}"))?;
        self.end = start;
        Ok(bytes)
    }
}
