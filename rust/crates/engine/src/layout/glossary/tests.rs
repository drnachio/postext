use super::*;

fn read(model: Value) -> Vec<Entry> {
    defined(&model).iter().map(|(id, v)| Entry::read(id, v, &json!({"enabled": true}))).collect()
}

#[test]
fn an_entry_prints_in_the_list_of_its_kind() {
    let all = read(json!({
        "par": {"short": "PAR", "long": "active radiation", "description": "Light."},
        "l": {"symbol": "λ", "description": "Wavelength", "unit": "nm"},
        "kern": {"term": "*Kerning*", "description": "Space.", "list": "type"},
        "none": "no entry",
    }));
    let lists: Vec<_> = all.iter().map(|e| (&*e.list, &*e.head, &*e.sort, e.parts.len())).collect();
    assert_eq!(
        lists,
        [("abbreviations", "PAR", "PAR", 2), ("symbols", "λ", "λ", 2), ("type", "*Kerning*", "Kerning", 1)]
    );
    assert!(all[1].unit && !all[0].unit);
}

#[test]
fn a_definition_beside_the_text_leaves_out_the_long_form() {
    let all = read(json!([
        {"id": "par", "short": "PAR", "long": "active radiation", "description": "Light\nfor plants."},
        {"id": "ph", "short": "pH", "long": "acidity"},
        {"id": 7, "symbol": "λ", "description": "Wavelength", "unit": "nm"},
        {"id": "bare", "term": "Bare"},
        {"term": "Without an id"},
    ]));
    let beside: Vec<_> = all.iter().map(|e| e.beside.as_deref()).collect();
    assert_eq!(
        beside,
        [Some("**PAR** Light for plants."), Some("**pH** acidity"), Some("**λ** Wavelength (nm)"), None]
    );
    assert_eq!(&*all[2].id, "7");
}

#[test]
fn names_come_from_a_list_or_from_one_text() {
    assert_eq!(names(&json!("a, b c ,")), ["a", "b c"]);
    assert_eq!(names(&json!(["a", 2, null])), ["a", "2"]);
}
