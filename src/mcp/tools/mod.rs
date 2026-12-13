//! The tools agents call, one file each: a typed `Input`, a `spec()` with its JSON schema and hints
//! (`readOnlyHint`, `destructiveHint`), and `handle`, which acts for the calling Window.

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::models::Window;

/// Every tool, as `tools/list` shows them.
pub fn specs() -> Vec<Value> {
    Vec::new()
}

/// Runs the tool `name` for `caller`. `Ok(Err(..))` is a failure the agent reads, such as bad
/// arguments or a Window it can't see; `Err` is the app's own failure.
pub async fn call(name: &str, arguments: Value, caller: &Window) -> laravel::Result<Result<String, String>> {
    let _ = (arguments, caller);
    Ok(Err(format!("unknown tool {name}")))
}

/// A tool's typed input, or why the agent's arguments don't fit it.
pub fn input<T: DeserializeOwned>(arguments: Value) -> Result<T, String> {
    serde_json::from_value(arguments).map_err(|error| format!("invalid arguments: {error}"))
}
