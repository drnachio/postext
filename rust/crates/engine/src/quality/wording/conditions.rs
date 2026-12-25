//! The words of the findings about conditions and variables.

use serde_json::Value;

use super::{has, s, truthy};

/// The message of a `condition` finding.
pub(super) fn text(w: &Value) -> Option<String> {
    let cond = if has(w, "text") { format!(" in \"{}\"", s(w, "text")) } else { String::new() };
    let name = s(w, "name");
    Some(match w["problem"].as_str()? {
        "unknownAxis" => format!(
            "The condition{cond} names the axis \"{}\", which conditions.axes does not declare, so it is false — \
             declare the axis or correct its name",
            s(w, "axis")
        ),
        "unknownValue" => {
            let axis = if truthy(w, "axis") { format!(" of \"{}\"", s(w, "axis")) } else { String::new() };
            format!(
                "The condition{cond} names the value \"{}\"{axis}, which no axis declares, so it never holds — add it \
                 to the axis's values or correct it",
                s(w, "value")
            )
        }
        "neverShown" => format!(
            "No declared variant shows the content under the condition{cond}: it is left out of every version — check \
             the condition or the variants"
        ),
        "strayOtherwise" => "This :::otherwise does not follow a :::when (or another :::otherwise), so it is left out \
                             — put it right after the :::when it completes"
            .to_owned(),
        "variableUndefined" => format!(
            "The variable \"{name}\" is not declared in variables, so \"[{name}]\" prints — declare it or correct its \
             name"
        ),
        "variableNoValue" => format!(
            "The variable \"{name}\" has no value for this version, so \"[{name}]\" prints — add one, or a $default"
        ),
        "unknownVariant" => format!(
            "conditions.active names the variant \"{name}\", which conditions.variants does not declare — the axes \
             keep their defaults"
        ),
        "refToExcluded" => format!(
            "This refers to \"{name}\", which this version leaves out, so the reference has nothing to point to — \
             make the reference conditional too, or keep its target"
        ),
        _ => return None,
    })
}
