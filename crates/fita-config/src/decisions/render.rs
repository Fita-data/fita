//! Decisions written back as a decisions file.

use fita_core::Decision;

/// The whole content of the decisions file of `domain`.
pub(crate) fn render(domain: &str, decisions: &[Decision]) -> String {
    let mut text = format!("domain: {domain}\ndecisions:\n");
    for decision in decisions {
        push_entry(&mut text, decision);
    }
    text
}

/// One decision, as an entry of the `decisions` list.
fn push_entry(text: &mut String, decision: &Decision) {
    push_field(text, "  - left", &quote(&decision.pair.left().to_string()));
    push_field(
        text,
        "    right",
        &quote(&decision.pair.right().to_string()),
    );
    push_field(text, "    verdict", decision.verdict.word());
    if let Some(rule) = &decision.rule {
        push_field(text, "    rule", &quote(rule));
    }
    if let Some(at) = decision.decided_at {
        let at = at.strftime("%Y-%m-%dT%H:%M:%SZ").to_string();
        push_field(text, "    at", &quote(&at));
    }
    if let Some(by) = &decision.decided_by {
        push_field(text, "    by", &quote(by));
    }
    if let Some(note) = &decision.note {
        push_field(text, "    note", &quote(note));
    }
}

fn push_field(text: &mut String, key: &str, value: &str) {
    text.push_str(key);
    text.push_str(": ");
    text.push_str(value);
    text.push('\n');
}

/// `text` as a YAML double-quoted scalar. YAML 1.2 reads any JSON string,
/// so the JSON encoding is always safe, whatever the text holds.
fn quote(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}
