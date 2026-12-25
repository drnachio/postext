//! The words of a finding about an article's metadata.

use serde_json::Value;

use super::s;

/// The message of an `articleMetadata` finding: where it is and what is wrong.
#[allow(clippy::unnecessary_wraps)]
pub(super) fn text(w: &Value) -> Option<String> {
    Some(format!("Article metadata, {}: {}", s(w, "path"), s(w, "message")))
}
