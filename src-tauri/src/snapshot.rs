//! Save the current frame as a JPEG photo.
//!
//! The frame buffer holds either a JPEG (MJPEG cameras) or packed RGB24 (YUY2 cameras,
//! after conversion). [`encode_snapshot_jpeg`] turns either into JPEG bytes: a JPEG is
//! passed through untouched, RGB24 is encoded. [`save_snapshot`] then hands the bytes to
//! a [`GallerySink`], which on Android writes to `Pictures/CleanScope` through
//! `MediaStore` and on desktop writes to a directory.

use chrono::NaiveDateTime;
use std::path::PathBuf;
use thiserror::Error;

use crate::frame_assembler::is_jpeg_data;

/// JPEG quality used when encoding RGB frames (0-100).
pub const SNAPSHOT_JPEG_QUALITY: u8 = 92;

/// Folder name used under the platform's pictures directory.
pub const SNAPSHOT_ALBUM: &str = "CleanScope";

const RGB_BYTES_PER_PIXEL: usize = 3;

/// Errors from encoding or saving a snapshot.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum SnapshotError {
    /// There is no frame to save yet.
    #[error("No frame available")]
    NoFrame,

    /// The RGB frame does not match its stated dimensions.
    #[error("Frame is {actual} bytes, expected {expected} for {width}x{height} RGB")]
    SizeMismatch {
        /// Frame width in pixels.
        width: u32,
        /// Frame height in pixels.
        height: u32,
        /// Expected byte count (`width * height * 3`).
        expected: usize,
        /// Actual byte count.
        actual: usize,
    },

    /// The JPEG encoder failed.
    #[error("JPEG encoding failed: {0}")]
    Encode(String),

    /// The platform could not store the photo.
    #[error("Could not save photo: {0}")]
    Save(String),
}

/// Where a saved snapshot ended up.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct SavedSnapshot {
    /// File name of the photo, e.g. `CleanScope_20261203_201215_042.jpg`.
    pub file_name: String,
    /// Platform location: a `content://` URI on Android, a file path on desktop.
    pub location: String,
    /// Size of the JPEG in bytes.
    pub size: usize,
}

/// Destination for snapshot JPEGs.
pub trait GallerySink {
    /// Store `jpeg` under `file_name` and return its location.
    ///
    /// # Errors
    ///
    /// Returns a human-readable message when the photo cannot be stored.
    fn save_jpeg(&self, jpeg: &[u8], file_name: &str) -> Result<String, String>;
}

/// Turn the current frame into JPEG bytes.
///
/// # Errors
///
/// Returns [`SnapshotError::NoFrame`] for an empty frame, [`SnapshotError::SizeMismatch`]
/// when RGB data does not fit `width`x`height`, and [`SnapshotError::Encode`] when encoding fails.
pub fn encode_snapshot_jpeg(
    frame: &[u8],
    width: u32,
    height: u32,
) -> Result<Vec<u8>, SnapshotError> {
    if frame.is_empty() {
        return Err(SnapshotError::NoFrame);
    }
    if is_jpeg_data(frame) {
        return Ok(frame.to_vec());
    }

    let expected = width as usize * height as usize * RGB_BYTES_PER_PIXEL;
    if expected == 0 || frame.len() < expected {
        return Err(SnapshotError::SizeMismatch {
            width,
            height,
            expected,
            actual: frame.len(),
        });
    }

    let (w, h) = match (u16::try_from(width), u16::try_from(height)) {
        (Ok(w), Ok(h)) => (w, h),
        _ => {
            return Err(SnapshotError::Encode(format!(
                "{width}x{height} exceeds the JPEG limit of 65535 pixels per side"
            )))
        }
    };

    let mut jpeg = Vec::new();
    jpeg_encoder::Encoder::new(&mut jpeg, SNAPSHOT_JPEG_QUALITY)
        .encode(&frame[..expected], w, h, jpeg_encoder::ColorType::Rgb)
        .map_err(|e| SnapshotError::Encode(e.to_string()))?;
    Ok(jpeg)
}

/// Photo file name for a capture taken at `taken_at`, with millisecond resolution so
/// quick repeated taps do not collide.
pub fn snapshot_file_name(taken_at: NaiveDateTime) -> String {
    format!(
        "{SNAPSHOT_ALBUM}_{}.jpg",
        taken_at.format("%Y%m%d_%H%M%S_%3f")
    )
}

/// Encode the frame and store it through `sink`.
///
/// # Errors
///
/// Propagates [`encode_snapshot_jpeg`] errors and wraps sink failures in [`SnapshotError::Save`].
pub fn save_snapshot(
    frame: &[u8],
    width: u32,
    height: u32,
    file_name: &str,
    sink: &dyn GallerySink,
) -> Result<SavedSnapshot, SnapshotError> {
    let jpeg = encode_snapshot_jpeg(frame, width, height)?;
    let location = sink
        .save_jpeg(&jpeg, file_name)
        .map_err(SnapshotError::Save)?;
    Ok(SavedSnapshot {
        file_name: file_name.to_string(),
        location,
        size: jpeg.len(),
    })
}

/// Writes snapshots into a directory (desktop builds).
pub struct DirectorySink {
    dir: PathBuf,
}

impl DirectorySink {
    /// Sink that writes into `dir`, creating it on first save.
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }
}

impl GallerySink for DirectorySink {
    fn save_jpeg(&self, jpeg: &[u8], file_name: &str) -> Result<String, String> {
        use std::io::Write;

        std::fs::create_dir_all(&self.dir).map_err(|e| format!("{}: {e}", self.dir.display()))?;
        let path = self.dir.join(file_name);
        // create_new: never overwrite an earlier photo with the same name.
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        file.write_all(jpeg)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(path.to_string_lossy().into_owned())
    }
}

/// Saves snapshots to the shared gallery through `MainActivity.saveJpegToGallery`,
/// which inserts them into `MediaStore` under `Pictures/CleanScope`.
#[cfg(target_os = "android")]
pub struct MediaStoreSink;

#[cfg(target_os = "android")]
impl GallerySink for MediaStoreSink {
    fn save_jpeg(&self, jpeg: &[u8], file_name: &str) -> Result<String, String> {
        use jni::objects::{JObject, JString, JValue};

        let ctx = ndk_context::android_context();
        // SAFETY: ctx.vm() returns a valid JNI JavaVM pointer from the Android runtime.
        let vm = unsafe { jni::JavaVM::from_raw(ctx.vm().cast()) }
            .map_err(|e| format!("JavaVM unavailable: {e}"))?;
        // SAFETY: ctx.context() returns a valid reference to the running MainActivity.
        let activity = unsafe { JObject::from_raw(ctx.context().cast()) };
        let mut env = vm
            .attach_current_thread()
            .map_err(|e| format!("JNI attach failed: {e}"))?;

        let bytes = env
            .byte_array_from_slice(jpeg)
            .map_err(|e| format!("JNI byte array: {e}"))?;
        let name = env
            .new_string(file_name)
            .map_err(|e| format!("JNI string: {e}"))?;

        let result = env.call_method(
            &activity,
            "saveJpegToGallery",
            "([BLjava/lang/String;)Ljava/lang/String;",
            &[JValue::Object(&bytes), JValue::Object(&name)],
        );

        match result {
            Ok(value) => {
                let uri: JString = value.l().map_err(|e| format!("JNI result: {e}"))?.into();
                env.get_string(&uri)
                    .map(String::from)
                    .map_err(|e| format!("JNI result string: {e}"))
            }
            Err(jni::errors::Error::JavaException) => Err(take_java_exception_message(&mut env)),
            Err(e) => Err(format!("JNI call failed: {e}")),
        }
    }
}

/// Clear the pending Java exception and return its message.
#[cfg(target_os = "android")]
fn take_java_exception_message(env: &mut jni::JNIEnv) -> String {
    let Ok(throwable) = env.exception_occurred() else {
        return "unknown Java exception".to_string();
    };
    let _ = env.exception_clear();
    // Prefer the message (written for the user in MainActivity); fall back to the class name.
    for method in ["getMessage", "toString"] {
        let text = env
            .call_method(&throwable, method, "()Ljava/lang/String;", &[])
            .and_then(|v| v.l())
            .ok()
            .filter(|obj| !obj.is_null())
            .and_then(|obj| env.get_string(&obj.into()).ok().map(String::from));
        if let Some(text) = text {
            return text;
        }
    }
    "unknown Java exception".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use std::cell::RefCell;

    fn rgb_gradient(width: u32, height: u32) -> Vec<u8> {
        let mut data = Vec::with_capacity((width * height) as usize * RGB_BYTES_PER_PIXEL);
        for y in 0..height {
            for x in 0..width {
                data.extend_from_slice(&[(x * 255 / width) as u8, (y * 255 / height) as u8, 128]);
            }
        }
        data
    }

    fn decode(jpeg: &[u8]) -> (Vec<u8>, u16, u16) {
        let mut decoder = jpeg_decoder::Decoder::new(jpeg);
        let pixels = decoder.decode().expect("valid JPEG");
        let info = decoder.info().expect("JPEG info");
        (pixels, info.width, info.height)
    }

    #[test]
    fn jpeg_frame_is_passed_through_unchanged() {
        let jpeg = encode_snapshot_jpeg(&rgb_gradient(16, 8), 16, 8).unwrap();
        let out = encode_snapshot_jpeg(&jpeg, 0, 0).unwrap();
        assert_eq!(out, jpeg);
    }

    #[test]
    fn rgb_frame_is_encoded_with_its_dimensions() {
        let rgb = rgb_gradient(64, 48);
        let jpeg = encode_snapshot_jpeg(&rgb, 64, 48).unwrap();

        assert!(is_jpeg_data(&jpeg));
        let (pixels, w, h) = decode(&jpeg);
        assert_eq!((w, h), (64, 48));
        assert_eq!(pixels.len(), rgb.len());
    }

    #[test]
    fn rgb_encoding_keeps_colours_close() {
        let rgb = rgb_gradient(64, 48);
        let (pixels, _, _) = decode(&encode_snapshot_jpeg(&rgb, 64, 48).unwrap());

        let mean_abs_diff = rgb
            .iter()
            .zip(&pixels)
            .map(|(a, b)| u32::from(a.abs_diff(*b)))
            .sum::<u32>() as f64
            / rgb.len() as f64;
        assert!(mean_abs_diff < 4.0, "mean abs diff {mean_abs_diff}");
    }

    #[test]
    fn rgb_frame_with_trailing_bytes_uses_the_stated_dimensions() {
        let mut rgb = rgb_gradient(32, 16);
        rgb.extend_from_slice(&[0; 7]);
        let (_, w, h) = decode(&encode_snapshot_jpeg(&rgb, 32, 16).unwrap());
        assert_eq!((w, h), (32, 16));
    }

    #[test]
    fn empty_frame_is_rejected() {
        assert_eq!(
            encode_snapshot_jpeg(&[], 640, 480),
            Err(SnapshotError::NoFrame)
        );
    }

    #[test]
    fn short_rgb_frame_is_rejected() {
        let err = encode_snapshot_jpeg(&[0; 100], 640, 480).unwrap_err();
        assert_eq!(
            err,
            SnapshotError::SizeMismatch {
                width: 640,
                height: 480,
                expected: 921_600,
                actual: 100
            }
        );
    }

    #[test]
    fn rgb_frame_without_dimensions_is_rejected() {
        assert!(matches!(
            encode_snapshot_jpeg(&[0; 300], 0, 0),
            Err(SnapshotError::SizeMismatch { .. })
        ));
    }

    #[test]
    fn oversized_dimensions_are_rejected() {
        // The encoder takes u16 dimensions; larger frames must fail cleanly, not truncate.
        let w = 70_000u32;
        let rgb = vec![0; w as usize * RGB_BYTES_PER_PIXEL];
        assert!(matches!(
            encode_snapshot_jpeg(&rgb, w, 1),
            Err(SnapshotError::Encode(_))
        ));
    }

    #[test]
    fn file_name_is_sortable_and_has_milliseconds() {
        let t = NaiveDate::from_ymd_opt(2026, 12, 3)
            .unwrap()
            .and_hms_milli_opt(20, 12, 5, 42)
            .unwrap();
        assert_eq!(snapshot_file_name(t), "CleanScope_20261203_201205_042.jpg");
    }

    struct RecordingSink {
        saved: RefCell<Vec<(Vec<u8>, String)>>,
        result: Result<String, String>,
    }

    impl GallerySink for RecordingSink {
        fn save_jpeg(&self, jpeg: &[u8], file_name: &str) -> Result<String, String> {
            self.saved
                .borrow_mut()
                .push((jpeg.to_vec(), file_name.to_string()));
            self.result.clone()
        }
    }

    #[test]
    fn save_snapshot_hands_jpeg_to_sink_and_reports_location() {
        let sink = RecordingSink {
            saved: RefCell::new(Vec::new()),
            result: Ok("content://media/external/images/media/7".into()),
        };
        let saved = save_snapshot(&rgb_gradient(8, 8), 8, 8, "a.jpg", &sink).unwrap();

        let calls = sink.saved.borrow();
        assert_eq!(calls.len(), 1);
        assert!(is_jpeg_data(&calls[0].0));
        assert_eq!(calls[0].1, "a.jpg");
        assert_eq!(
            saved,
            SavedSnapshot {
                file_name: "a.jpg".into(),
                location: "content://media/external/images/media/7".into(),
                size: calls[0].0.len(),
            }
        );
    }

    #[test]
    fn save_snapshot_reports_sink_failure() {
        let sink = RecordingSink {
            saved: RefCell::new(Vec::new()),
            result: Err("disk full".into()),
        };
        assert_eq!(
            save_snapshot(&rgb_gradient(8, 8), 8, 8, "a.jpg", &sink),
            Err(SnapshotError::Save("disk full".into()))
        );
    }

    #[test]
    fn save_snapshot_does_not_call_sink_without_a_frame() {
        let sink = RecordingSink {
            saved: RefCell::new(Vec::new()),
            result: Ok(String::new()),
        };
        assert_eq!(
            save_snapshot(&[], 8, 8, "a.jpg", &sink),
            Err(SnapshotError::NoFrame)
        );
        assert!(sink.saved.borrow().is_empty());
    }

    #[test]
    fn directory_sink_creates_folder_and_writes_file() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Pictures").join(SNAPSHOT_ALBUM);
        let sink = DirectorySink::new(dir.clone());

        let location = sink.save_jpeg(b"\xFF\xD8data", "x.jpg").unwrap();

        assert_eq!(PathBuf::from(&location), dir.join("x.jpg"));
        assert_eq!(std::fs::read(dir.join("x.jpg")).unwrap(), b"\xFF\xD8data");
    }

    #[test]
    fn directory_sink_does_not_overwrite_existing_file() {
        let tmp = tempfile::tempdir().unwrap();
        let sink = DirectorySink::new(tmp.path().to_path_buf());
        sink.save_jpeg(b"first", "x.jpg").unwrap();

        assert!(sink.save_jpeg(b"second", "x.jpg").is_err());
        assert_eq!(std::fs::read(tmp.path().join("x.jpg")).unwrap(), b"first");
    }
}
