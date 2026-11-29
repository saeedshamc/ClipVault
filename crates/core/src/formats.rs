//! Helpers for multi-format clipboard payloads and blob offloading.

use crate::blob::{BlobStore, DEFAULT_BLOB_THRESHOLD};
use crate::error::CoreResult;
use crate::model::{FormatPayload, ItemKind};

/// Infer a primary [`ItemKind`] from the set of captured MIME types.
pub fn infer_kind(formats: &[FormatPayload]) -> ItemKind {
    let mut has_text = false;
    let mut has_html = false;
    let mut has_rtf = false;
    let mut has_image = false;
    let mut has_files = false;

    for f in formats {
        let mime = f.mime.as_str();
        if mime == "text/plain" {
            has_text = true;
        } else if mime == "text/html" {
            has_html = true;
        } else if mime == "text/rtf" || mime == "application/rtf" {
            has_rtf = true;
        } else if mime.starts_with("image/") {
            has_image = true;
        } else if mime == "text/uri-list" {
            has_files = true;
        }
    }

    let distinct = [has_text, has_html, has_rtf, has_image, has_files]
        .into_iter()
        .filter(|x| *x)
        .count();
    if distinct > 1 && !(has_text && has_html && !has_rtf && !has_image && !has_files) {
        // text+html alone is still Html; anything broader is Mixed.
        if has_image || has_files || has_rtf {
            return ItemKind::Mixed;
        }
    }
    if has_image && !has_text && !has_html && !has_files {
        return ItemKind::Image;
    }
    if has_files && !has_image {
        return ItemKind::Files;
    }
    if has_rtf {
        return ItemKind::Rtf;
    }
    if has_html {
        return ItemKind::Html;
    }
    if has_text {
        return ItemKind::Text;
    }
    ItemKind::Mixed
}

/// Move large inline payloads into the blob store.
pub fn offload_large_formats(
    formats: &mut [FormatPayload],
    blobs: &BlobStore,
    threshold: u64,
) -> CoreResult<()> {
    for format in formats.iter_mut() {
        if format.blob_path.is_some() {
            continue;
        }
        if let Some(data) = format.inline_data.take() {
            if data.len() as u64 >= threshold {
                let rel = blobs.put(&data)?;
                format.blob_path = Some(rel);
                format.size = data.len() as u64;
            } else {
                format.size = data.len() as u64;
                format.inline_data = Some(data);
            }
        }
    }
    Ok(())
}

/// Load bytes for a format (inline or blob).
pub fn load_format_bytes(format: &FormatPayload, blobs: &BlobStore) -> CoreResult<Vec<u8>> {
    if let Some(data) = &format.inline_data {
        return Ok(data.clone());
    }
    if let Some(path) = &format.blob_path {
        return blobs.get(path);
    }
    Ok(Vec::new())
}

/// Default threshold helper.
pub fn default_threshold() -> u64 {
    DEFAULT_BLOB_THRESHOLD
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn infer_html_from_text_and_html() {
        let formats = vec![
            FormatPayload::text_plain("hi"),
            FormatPayload::text_html("<b>hi</b>"),
        ];
        assert_eq!(infer_kind(&formats), ItemKind::Html);
    }

    #[test]
    fn offload_moves_large_payload() {
        let dir = tempdir().expect("temp");
        let blobs = BlobStore::new(dir.path()).expect("blobs");
        let big = vec![0_u8; 1024];
        let mut formats = vec![FormatPayload {
            mime: "image/png".into(),
            size: big.len() as u64,
            inline_data: Some(big),
            blob_path: None,
        }];
        offload_large_formats(&mut formats, &blobs, 512).expect("offload");
        assert!(formats[0].inline_data.is_none());
        assert!(formats[0].blob_path.is_some());
        let bytes = load_format_bytes(&formats[0], &blobs).expect("load");
        assert_eq!(bytes.len(), 1024);
    }
}
