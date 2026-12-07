use hdf5_pure::{FormatError, Source};
use js_sys::Uint8Array;
use web_sys::{Blob, FileReaderSync};

/// Reads byte ranges of a browser `Blob` on demand. Only works inside a Web Worker.
pub struct BlobSource {
    blob: Blob,
    reader: FileReaderSync,
    len: u64,
}

// SAFETY: without the `atomics` target feature, wasm32 runs on a single thread, so these
// JS handles can never be observed from another thread.
#[cfg(not(target_feature = "atomics"))]
unsafe impl Send for BlobSource {}
#[cfg(not(target_feature = "atomics"))]
unsafe impl Sync for BlobSource {}

impl BlobSource {
    pub fn new(blob: Blob) -> Result<Self, String> {
        let reader = FileReaderSync::new()
            .map_err(|_| "FileReaderSync is only available inside a Web Worker".to_string())?;
        let len = blob.size() as u64;
        Ok(Self { blob, reader, len })
    }
}

impl Source for BlobSource {
    fn len(&self) -> u64 {
        self.len
    }

    fn read_at(&self, offset: u64, buf: &mut [u8]) -> Result<(), FormatError> {
        let length = buf.len() as u64;
        let end = offset
            .checked_add(length)
            .ok_or(FormatError::OffsetOverflow { offset, length })?;
        if end > self.len {
            return Err(FormatError::UnexpectedSourceEof {
                expected: end,
                available: self.len,
            });
        }
        let slice = self
            .blob
            .slice_with_f64_and_f64(offset as f64, end as f64)
            .map_err(|_| FormatError::Source("Blob.slice failed".into()))?;
        let bytes = self
            .reader
            .read_as_array_buffer(&slice)
            .map_err(|_| FormatError::Source("FileReaderSync.readAsArrayBuffer failed".into()))?;
        let view = Uint8Array::new(&bytes);
        if view.length() as usize != buf.len() {
            return Err(FormatError::Source("short read from FileReaderSync".into()));
        }
        view.copy_to(buf);
        Ok(())
    }
}
