use postext_engine::config::ContentInConfig;
use serde_json::{Value, json};

pub fn fields(finding: &ContentInConfig) -> Value {
    let mut result = json!({
        "kind":"contentInConfig", "path":finding.path, "value":finding.value,
        "used":"", "count":finding.count, "chars":finding.chars, "elements":finding.elements,
    });
    if let Some(id) = &finding.owner_id {
        result["ownerId"] = json!(id);
    }
    result
}
