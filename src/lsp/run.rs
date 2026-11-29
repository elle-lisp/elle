// audited: 2026-11-29
//! LSP server main loop and JSON-RPC dispatch.

use crate::lsp::{
    completion, definition, documentsymbol, formatting, hover, references, rename, CompilerState,
};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};

/// Run the LSP server. Reads JSON-RPC from stdin, writes to stdout.
/// Returns 0 on clean shutdown.
pub fn run() -> i32 {
    let mut compiler_state = CompilerState::new();

    let stdin = std::io::stdin();
    let mut reader = BufReader::new(stdin.lock());
    let mut stdout = std::io::stdout();
    let mut shutdown_received = false;

    loop {
        // Read headers until Content-Length
        let mut content_length: usize = 0;
        let mut line = String::new();

        loop {
            line.clear();
            if reader.read_line(&mut line).unwrap() == 0 {
                return 0; // EOF
            }

            if line == "\r\n" || line == "\n" {
                break;
            }

            if line.starts_with("Content-Length:") {
                if let Ok(len) = line.split(':').nth(1).unwrap_or("").trim().parse::<usize>() {
                    content_length = len;
                }
            }
        }

        if content_length == 0 {
            continue;
        }

        // Read message body
        let mut buf = vec![0u8; content_length];
        if reader.read_exact(&mut buf).is_err() {
            break;
        }

        let message = String::from_utf8_lossy(&buf);
        if let Ok(request) = serde_json::from_str::<Value>(&message) {
            let method = request.get("method").and_then(|v| v.as_str()).unwrap_or("");
            let (response, notifications) = handle_request(&request, &mut compiler_state);

            // Only send response for requests (not notifications)
            if request.get("id").is_some() {
                let body = response.to_string();
                let _ = write!(stdout, "Content-Length: {}\r\n\r\n{}", body.len(), body);
                let _ = stdout.flush();
            }

            // Send notifications (e.g., diagnostics)
            for notification in notifications {
                let body = notification.to_string();
                let _ = write!(stdout, "Content-Length: {}\r\n\r\n{}", body.len(), body);
                let _ = stdout.flush();
            }

            // LSP spec: exit notification causes the server to exit.
            // Must check AFTER sending any pending response/notifications.
            if method == "exit" {
                return if shutdown_received { 0 } else { 1 };
            }

            if method == "shutdown" {
                shutdown_received = true;
            }
        }
    }

    0
}

/// Convert a `Diagnostic` to an LSP diagnostic JSON value.
fn diagnostic_to_json(d: &crate::lint::diagnostics::Diagnostic) -> Value {
    let (line, col) = match &d.location {
        Some(loc) => (loc.line as u32, loc.col as u32),
        None => (1, 1), // Default to (1,1) so subtracting 1 stays non-zero
    };
    json!({
        "range": {
            "start": { "line": line.saturating_sub(1), "character": col.saturating_sub(1) },
            "end": { "line": line.saturating_sub(1), "character": col }
        },
        "severity": match d.severity {
            crate::lint::diagnostics::Severity::Error => 1,
            crate::lint::diagnostics::Severity::Warning => 2,
            crate::lint::diagnostics::Severity::Info => 3,
        },
        "code": d.code,
        "source": "elle-lint",
        "message": d.message
    })
}

/// Collect diagnostics from a compiled document and return a
/// `textDocument/publishDiagnostics` notification.
fn diagnostics_notification(uri: &str, compiler_state: &CompilerState) -> Option<Value> {
    let doc = compiler_state.get_document(uri)?;
    let diags: Vec<Value> = doc.diagnostics.iter().map(diagnostic_to_json).collect();
    Some(json!({
        "jsonrpc": "2.0",
        "method": "textDocument/publishDiagnostics",
        "params": {
            "uri": uri,
            "diagnostics": diags
        }
    }))
}

/// Extract the word/prefix at the given position
fn extract_prefix_at_position(text: &str, line: u32, character: u32) -> String {
    let lines: Vec<&str> = text.lines().collect();

    if line as usize >= lines.len() {
        return String::new();
    }

    let target_line = lines[line as usize];
    let col = character as usize;

    if col > target_line.len() {
        return String::new();
    }

    let mut start = col;
    for (i, ch) in target_line[..col].chars().rev().enumerate() {
        if !ch.is_alphanumeric() && ch != '-' && ch != '_' {
            start = col - i;
            break;
        }
        if i == col - 1 {
            start = 0;
        }
    }

    target_line[start..col].to_string()
}

/// Extract (uri, line, character) from a textDocument/position request.
fn extract_position(params: Option<&Value>) -> Option<(&str, u32, u32)> {
    let params = params?;
    let uri = params
        .get("textDocument")
        .and_then(|d| d.get("uri"))
        .and_then(|u| u.as_str())?;
    let position = params.get("position").and_then(|p| p.as_object())?;
    let line = position.get("line").and_then(|l| l.as_u64())? as u32;
    let character = position.get("character").and_then(|c| c.as_u64())? as u32;
    Some((uri, line, character))
}

/// Extract the textDocument URI from params.
fn extract_uri(params: Option<&Value>) -> Option<&str> {
    params?
        .get("textDocument")
        .and_then(|d| d.get("uri"))
        .and_then(|u| u.as_str())
}

fn handle_request(request: &Value, compiler_state: &mut CompilerState) -> (Value, Vec<Value>) {
    let method = request.get("method").and_then(|v| v.as_str()).unwrap_or("");
    let id = request.get("id");
    let params = request.get("params");
    let mut notifications = Vec::new();

    let response = match method {
        "initialize" => {
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "capabilities": {
                        "textDocumentSync": {
                            "openClose": true,
                            "change": 1,
                            "save": { "includeText": true }
                        },
                        "hoverProvider": true,
                        "definitionProvider": true,
                        "referencesProvider": true,
                        "renameProvider": { "prepareProvider": false },
                        "documentSymbolProvider": true,
                        "workspaceSymbolProvider": true,
                        "documentFormattingProvider": true,
                        "completionProvider": {
                            "resolveProvider": false,
                            "triggerCharacters": ["("]
                        }
                    },
                    "serverInfo": {
                        "name": "Elle Language Server",
                        "version": crate::VERSION
                    }
                }
            })
        }
        "shutdown" => {
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": null
            })
        }
        "textDocument/didOpen" => {
            if let Some(params) = params {
                if let Some(uri) = params
                    .get("textDocument")
                    .and_then(|d| d.get("uri"))
                    .and_then(|u| u.as_str())
                {
                    if let Some(text) = params
                        .get("textDocument")
                        .and_then(|d| d.get("text"))
                        .and_then(|t| t.as_str())
                    {
                        compiler_state.on_document_open(uri.to_string(), text.to_string());
                        compiler_state.compile_document(uri);

                        if let Some(notification) = diagnostics_notification(uri, compiler_state) {
                            notifications.push(notification);
                        }
                    }
                }
            }
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": null
            })
        }
        "textDocument/didChange" => {
            if let Some(params) = params {
                if let Some(uri) = params
                    .get("textDocument")
                    .and_then(|d| d.get("uri"))
                    .and_then(|u| u.as_str())
                {
                    if let Some(changes) = params.get("contentChanges").and_then(|c| c.as_array()) {
                        if let Some(text) = changes
                            .first()
                            .and_then(|c| c.get("text"))
                            .and_then(|t| t.as_str())
                        {
                            compiler_state.on_document_change(uri, text.to_string());
                            compiler_state.compile_document(uri);

                            if let Some(notification) =
                                diagnostics_notification(uri, compiler_state)
                            {
                                notifications.push(notification);
                            }
                        }
                    }
                }
            }
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": null
            })
        }
        "textDocument/didClose" => {
            if let Some(params) = params {
                if let Some(uri) = params
                    .get("textDocument")
                    .and_then(|d| d.get("uri"))
                    .and_then(|u| u.as_str())
                {
                    compiler_state.on_document_close(uri);
                }
            }
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": null
            })
        }
        "textDocument/didSave" => {
            // A save can carry the saved text (we request `includeText`). Resync
            // from it when present, then recompile and republish diagnostics so a
            // save always reflects on-disk reality.
            if let Some(uri) = extract_uri(params) {
                if let Some(text) = params.and_then(|p| p.get("text")).and_then(|t| t.as_str()) {
                    compiler_state.on_document_change(uri, text.to_string());
                }
                compiler_state.compile_document(uri);
                if let Some(notification) = diagnostics_notification(uri, compiler_state) {
                    notifications.push(notification);
                }
            }
            json!({ "jsonrpc": "2.0", "id": id, "result": null })
        }
        "workspace/didChangeWatchedFiles" => {
            // Re-analyze any tracked document whose file the client reports as
            // changed on disk, and republish its diagnostics. Files we do not
            // have open are ignored: there is no cross-file workspace index to
            // refresh, so nothing else depends on them.
            if let Some(changes) = params
                .and_then(|p| p.get("changes"))
                .and_then(|c| c.as_array())
            {
                for change in changes {
                    if let Some(uri) = change.get("uri").and_then(|u| u.as_str()) {
                        if compiler_state.get_document(uri).is_some() {
                            compiler_state.compile_document(uri);
                            if let Some(notification) =
                                diagnostics_notification(uri, compiler_state)
                            {
                                notifications.push(notification);
                            }
                        }
                    }
                }
            }
            json!({ "jsonrpc": "2.0", "id": id, "result": null })
        }
        "textDocument/hover" => {
            let result = extract_position(params).and_then(|(uri, line, character)| {
                let doc = compiler_state.get_document(uri)?;
                hover::find_hover_info(line, character, &doc.symbol_index, compiler_state.docs())
            });

            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": result
            })
        }
        "textDocument/completion" => {
            let items = extract_position(params)
                .and_then(|(uri, line, character)| {
                    let doc = compiler_state.get_document(uri)?;
                    let prefix = extract_prefix_at_position(&doc.source_text, line, character);
                    let builtins = compiler_state.builtin_names();
                    Some(completion::get_completions(
                        line,
                        character,
                        &prefix,
                        &doc.symbol_index,
                        &builtins,
                        compiler_state.docs(),
                    ))
                })
                .unwrap_or_default();

            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "isIncomplete": false,
                    "items": items
                }
            })
        }
        "textDocument/definition" => {
            let result = extract_position(params).and_then(|(uri, line, character)| {
                let doc = compiler_state.get_document(uri)?;
                definition::find_definition(line, character, &doc.symbol_index)
            });

            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": result
            })
        }
        "textDocument/references" => {
            let results = extract_position(params)
                .and_then(|(uri, line, character)| {
                    let include_declaration = params
                        .and_then(|p| p.get("context"))
                        .and_then(|ctx| ctx.get("includeDeclaration"))
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    let doc = compiler_state.get_document(uri)?;
                    Some(references::find_references(
                        line,
                        character,
                        include_declaration,
                        &doc.symbol_index,
                    ))
                })
                .unwrap_or_default();

            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": results
            })
        }
        "textDocument/documentSymbol" => {
            let result = extract_uri(params)
                .and_then(|u| compiler_state.get_document(u))
                .map(|doc| documentsymbol::document_symbols(&doc.symbol_index))
                .unwrap_or_default();
            json!({ "jsonrpc": "2.0", "id": id, "result": result })
        }
        "workspace/symbol" => {
            let query = params
                .and_then(|p| p.get("query"))
                .and_then(|q| q.as_str())
                .unwrap_or("");
            let result =
                documentsymbol::workspace_symbols(compiler_state.document_indices(), query);
            json!({ "jsonrpc": "2.0", "id": id, "result": result })
        }
        "textDocument/formatting" => {
            let uri = extract_uri(params);
            let fmt_result = uri.and_then(|u| compiler_state.get_document(u)).map(|doc| {
                let (end_line, end_char) = formatting::document_end_position(&doc.source_text);
                formatting::format_document(&doc.source_text, end_line, end_char)
            });

            match fmt_result {
                Some(Err(e)) => json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": { "code": -32603, "message": format!("Formatting error: {e}") }
                }),
                Some(Ok(edits)) => json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": edits
                }),
                None => json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": []
                }),
            }
        }
        "textDocument/rename" => {
            let rename_result = extract_position(params).and_then(|(uri, line, character)| {
                let new_name = params?.get("newName")?.as_str()?;
                let doc = compiler_state.get_document(uri)?;
                Some(rename::rename_symbol(
                    line,
                    character,
                    new_name,
                    &doc.symbol_index,
                    compiler_state.symbol_table(),
                    uri,
                ))
            });

            match rename_result {
                Some(Ok(workspace_edit)) => json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": workspace_edit
                }),
                Some(Err(e)) => json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": { "code": -32603, "message": e.description() }
                }),
                None => json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": null
                }),
            }
        }
        // JSON-RPC's MethodNotFound. `run` sends no answer to a notification,
        // so only a request ever reads this.
        _ => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32601, "message": format!("method not found: {method}") }
        }),
    };

    (response, notifications)
}
