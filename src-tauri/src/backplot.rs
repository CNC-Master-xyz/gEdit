//! `backplot_compute`: the tool path of a document for the editor's backplot view.
//!
//! The geometry is `gedit_nc::backplot` (no Python, no process): the webview sends the same
//! context a script gets (the document's profile, code database, machine and channels) and
//! the document's text, and gets the backplot's JSON text back, which it parses itself.
//!
//! A program of 300,000 lines takes seconds, so the work runs on a blocking thread of Tauri's
//! runtime and the window stays responsive. A panic in the crate is an `Err` with the
//! reason, never a crashed app.

/// Computes the backplot of the whole document `text` with the script context `context`.
/// `Err` is a refusal (no profile, no code database) or an internal error, as text.
#[tauri::command]
pub async fn backplot_compute(context: serde_json::Value, text: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || compute(&context, &text))
        .await
        .map_err(|err| format!("The backplot stopped: {err}"))?
}

/// The work of [`backplot_compute`], on the calling thread.
fn compute(context: &serde_json::Value, text: &str) -> Result<String, String> {
    // The same text a script reads out of its context file.
    let context = serde_json::to_string(context).map_err(|err| format!("context: {err}"))?;
    let outcome = std::panic::catch_unwind(|| {
        let context = gedit_nc::script::parse_context(&context)
            .map_err(|err| format!("The backplot cannot read the context ({err})"))?;
        let lines = gedit_nc::script::split_input(text);
        gedit_nc::backplot::compute(&context, &lines)
    });
    match outcome {
        Ok(result) => result,
        Err(panic) => {
            let reason = panic
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| panic.downcast_ref::<&str>().copied())
                .unwrap_or("no reason given");
            Err(format!(
                "The backplot stopped on an internal error: {reason}"
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_json(path: &str) -> serde_json::Value {
        let full = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../tests/fixtures")
            .join(path);
        let text =
            std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("{}: {e}", full.display()));
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", full.display()))
    }

    #[test]
    fn a_context_without_a_profile_is_refused() {
        let refused = compute(&serde_json::json!({}), "G0 X0\n").unwrap_err();
        assert!(refused.contains("profile"), "{refused}");
    }

    #[test]
    fn a_program_comes_back_as_the_backplot_json() {
        let effective = fixture_json("resolved/effective/fanuc-gcode/preset-calculator.json");
        let codes_name = effective["codes"].as_str().expect("codes");
        let codes = fixture_json(&format!("resolved/codes/{codes_name}.json"));
        let context = serde_json::json!({
            "contract": 2,
            "input": { "scope": "document", "startLine": 1 },
            "profile": effective["profile"],
            "codes": codes["codes"],
            "machine": effective["machine"],
        });
        let text = "G21 G17 G90\r\nG0 X0. Y0. Z5.\r\nG1 Z-1. F100.\r\nM30\r\n";
        let out: serde_json::Value =
            serde_json::from_str(&compute(&context, text).expect("a backplot")).unwrap();
        assert_eq!(out["units"], "mm");
        assert_eq!(out["lines"], 4);
        assert_eq!(out["seg"]["line"], serde_json::json!([3]));
        assert_eq!(out["seg"]["kind"], serde_json::json!([1]));
        assert_eq!(out["seg"]["to"], serde_json::json!([0, 0, -1]));
    }
}
