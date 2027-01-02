//! A language server for the game's scripts, `.lisp` files under `game/`:
//! errors as you type (the open file compiled as the game's build would,
//! with the game's data), completion (commands, and the game's ids where
//! they go, see [`complete`]), hover (a command's section of the README,
//! an id's name and stats), go to definition, references (an id's or
//! flag's uses in the scripts and maps), a new name for a flag, "Extract
//! const" and formatting (as `script`'s `fmt`).
//!
//! It speaks LSP over standard input and output; see `README.md` for
//! editors.

mod complete;
mod disk;
mod elsewhere;
mod fixes;
mod preview;
mod quiz;
mod saved;
mod sources;

use std::collections::HashMap;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::disk::same;
use lsp_server::{Connection, ErrorCode, Message, Notification, Response};
use lsp_types::notification::{
    DidChangeTextDocument, DidChangeWatchedFiles, DidCloseTextDocument, DidOpenTextDocument,
    Notification as _, PublishDiagnostics, ShowMessage,
};
use lsp_types::request::{
    CodeActionRequest, CodeLensRequest, Completion, DocumentSymbolRequest, Formatting,
    GotoDefinition, HoverRequest, InlayHintRequest, PrepareRenameRequest, References, Rename,
    Request as _, SignatureHelpRequest, WorkspaceSymbolRequest,
};
use lsp_types::{
    CodeAction, CodeActionKind, CodeActionOrCommand, CodeActionParams,
    CodeActionProviderCapability, CodeLens, CodeLensOptions, CodeLensParams, Command,
    CompletionOptions, CompletionParams, CompletionResponse, Diagnostic, DiagnosticSeverity,
    DidChangeTextDocumentParams, DidCloseTextDocumentParams, DidOpenTextDocumentParams,
    DocumentFormattingParams, DocumentSymbol, DocumentSymbolParams, DocumentSymbolResponse,
    GotoDefinitionParams, GotoDefinitionResponse, Hover, HoverContents, HoverParams,
    HoverProviderCapability, InitializeParams, InlayHint, InlayHintLabel, InlayHintParams,
    Location, MarkupContent, MarkupKind, MessageType, NumberOrString, OneOf, ParameterInformation,
    ParameterLabel, Position, PublishDiagnosticsParams, Range, ReferenceParams, RenameOptions,
    RenameParams, ServerCapabilities, ShowMessageParams, SignatureHelp, SignatureHelpOptions,
    SignatureHelpParams, SignatureInformation, SymbolInformation, SymbolKind,
    TextDocumentPositionParams, TextDocumentSyncCapability, TextDocumentSyncKind, TextEdit, Url,
    WorkspaceEdit, WorkspaceSymbolParams, WorkspaceSymbolResponse,
};

fn main() -> Result<(), Box<dyn Error + Sync + Send>> {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("who-said-it") {
        let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../game");
        let count = args.next().map_or(Ok(10), |n| n.parse())?;
        return Ok(quiz::ask(&game, count)?);
    }
    let (connection, io) = Connection::stdio();
    let capabilities = ServerCapabilities {
        text_document_sync: Some(TextDocumentSyncCapability::Kind(TextDocumentSyncKind::FULL)),
        document_formatting_provider: Some(OneOf::Left(true)),
        hover_provider: Some(HoverProviderCapability::Simple(true)),
        definition_provider: Some(OneOf::Left(true)),
        references_provider: Some(OneOf::Left(true)),
        rename_provider: Some(OneOf::Right(RenameOptions {
            prepare_provider: Some(true),
            work_done_progress_options: Default::default(),
        })),
        code_action_provider: Some(CodeActionProviderCapability::Simple(true)),
        document_symbol_provider: Some(OneOf::Left(true)),
        workspace_symbol_provider: Some(OneOf::Left(true)),
        code_lens_provider: Some(CodeLensOptions {
            resolve_provider: Some(false),
        }),
        inlay_hint_provider: Some(OneOf::Left(true)),
        signature_help_provider: Some(SignatureHelpOptions {
            trigger_characters: Some(vec![" ".into(), "(".into()]),
            ..SignatureHelpOptions::default()
        }),
        completion_provider: Some(CompletionOptions {
            trigger_characters: Some(vec!["(".into(), " ".into(), "\"".into()]),
            ..CompletionOptions::default()
        }),
        ..ServerCapabilities::default()
    };
    let init: InitializeParams =
        serde_json::from_value(connection.initialize(serde_json::to_value(capabilities)?)?)?;
    // The workspace's, to look through for symbols.
    #[allow(deprecated)]
    let root = (init.workspace_folders.unwrap_or_default().first())
        .map(|f| f.uri.clone())
        .or(init.root_uri)
        .and_then(|uri| uri.to_file_path().ok());
    if let Some(there) = root.as_deref().and_then(sources::version)
        && there.to_string() != env!("SOURCES")
    {
        let old = ShowMessageParams {
            typ: MessageType::WARNING,
            message: "script-lsp is from another version of this repository, so it may take \
                      what's new in scripts for mistakes: run editors/vscode/install again"
                .into(),
        };
        let old = Notification::new(ShowMessage::METHOD.into(), old);
        connection.sender.send(Message::Notification(old))?;
    }
    // What's open, as it is in the editor.
    let mut open: HashMap<Url, String> = HashMap::new();
    // What's wrong is looked for once the typing pauses, so that what the
    // editor asks for meanwhile, like a file formatted as it's saved,
    // doesn't wait for it.
    let mut changed = false;
    loop {
        let message = match changed {
            true => connection.receiver.recv_timeout(PAUSE),
            false => connection.receiver.recv().map_err(Into::into),
        };
        let message = match message {
            Ok(message) => message,
            Err(e) if e.is_timeout() => {
                changed = !check_all(&connection, &open)?;
                continue;
            }
            Err(_) => break,
        };
        disk::refresh();
        match message {
            Message::Request(request) => {
                if connection.handle_shutdown(&request)? {
                    break;
                }
                let response = match request.method.as_str() {
                    Formatting::METHOD => {
                        let params: DocumentFormattingParams =
                            serde_json::from_value(request.params)?;
                        let edits = open
                            .get(&params.text_document.uri)
                            .and_then(|src| format(src));
                        Response::new_ok(request.id, edits)
                    }
                    Completion::METHOD => {
                        let params: CompletionParams = serde_json::from_value(request.params)?;
                        let at = params.text_document_position;
                        let found = (open.get(&at.text_document.uri))
                            .zip(at.text_document.uri.to_file_path().ok())
                            .map(|(src, path)| completions(&path, src, at.position, &open))
                            .unwrap_or_default();
                        Response::new_ok(request.id, CompletionResponse::Array(found))
                    }
                    HoverRequest::METHOD => {
                        let params: HoverParams = serde_json::from_value(request.params)?;
                        let at = params.text_document_position_params;
                        let found = (open.get(&at.text_document.uri))
                            .zip(at.text_document.uri.to_file_path().ok())
                            .and_then(|(src, path)| hover(&path, src, at.position, &open));
                        Response::new_ok(request.id, found)
                    }
                    GotoDefinition::METHOD => {
                        let params: GotoDefinitionParams = serde_json::from_value(request.params)?;
                        let at = params.text_document_position_params;
                        let found = (open.get(&at.text_document.uri))
                            .zip(at.text_document.uri.to_file_path().ok())
                            .and_then(|(src, path)| definition(&path, src, at.position, &open));
                        Response::new_ok(request.id, found.map(GotoDefinitionResponse::Scalar))
                    }
                    References::METHOD => {
                        let params: ReferenceParams = serde_json::from_value(request.params)?;
                        let at = params.text_document_position;
                        let found = (open.get(&at.text_document.uri))
                            .zip(at.text_document.uri.to_file_path().ok())
                            .map(|(src, path)| references(&path, src, at.position, &open));
                        Response::new_ok(request.id, found)
                    }
                    PrepareRenameRequest::METHOD => {
                        let at: TextDocumentPositionParams =
                            serde_json::from_value(request.params)?;
                        // Nothing: the editor says it can't have a new name.
                        let found = (open.get(&at.text_document.uri)).and_then(|src| {
                            let (start, name) = saved::renamable(src, offset(src, at.position))?;
                            Some(saved::range(src, start, name.len()))
                        });
                        Response::new_ok(request.id, found)
                    }
                    Rename::METHOD => {
                        let params: RenameParams = serde_json::from_value(request.params)?;
                        let at = params.text_document_position;
                        let found = (open.get(&at.text_document.uri))
                            .zip(at.text_document.uri.to_file_path().ok())
                            .ok_or_else(|| "the file isn't open".to_owned())
                            .and_then(|(src, path)| {
                                rename(&path, src, at.position, &params.new_name, &files(&open))
                            });
                        match found {
                            Ok(edit) => Response::new_ok(request.id, edit),
                            Err(why) => {
                                Response::new_err(request.id, ErrorCode::InvalidRequest as i32, why)
                            }
                        }
                    }
                    CodeActionRequest::METHOD => {
                        let params: CodeActionParams = serde_json::from_value(request.params)?;
                        let uri = params.text_document.uri;
                        let found =
                            (open.get(&uri))
                                .zip(uri.to_file_path().ok())
                                .map(|(src, path)| {
                                    let mut found =
                                        fixes(&path, &uri, src, &params.context.diagnostics, &open);
                                    found.extend(extract_const(
                                        &path,
                                        src,
                                        params.range.start,
                                        &open,
                                    ));
                                    found
                                });
                        Response::new_ok(request.id, found)
                    }
                    SignatureHelpRequest::METHOD => {
                        let params: SignatureHelpParams = serde_json::from_value(request.params)?;
                        let at = params.text_document_position_params;
                        let found = (open.get(&at.text_document.uri))
                            .and_then(|src| signature(src, at.position));
                        Response::new_ok(request.id, found)
                    }
                    DocumentSymbolRequest::METHOD => {
                        let params: DocumentSymbolParams = serde_json::from_value(request.params)?;
                        let uri = params.text_document.uri;
                        let found = open.get(&uri).map(|src| {
                            outline(src, uri.to_file_path().ok().as_deref(), &files(&open))
                        });
                        Response::new_ok(request.id, found.map(DocumentSymbolResponse::Nested))
                    }
                    WorkspaceSymbolRequest::METHOD => {
                        let params: WorkspaceSymbolParams = serde_json::from_value(request.params)?;
                        let found = (root.as_deref())
                            .map(|root| workspace_symbols(root, &params.query, &files(&open)));
                        Response::new_ok(request.id, found.map(WorkspaceSymbolResponse::Flat))
                    }
                    InlayHintRequest::METHOD => {
                        let params: InlayHintParams = serde_json::from_value(request.params)?;
                        let uri = params.text_document.uri;
                        let root = (uri.to_file_path().ok()).and_then(|path| {
                            path.ancestors()
                                .find(|dir| dir.join("items.lisp").is_file())
                                .map(Path::to_path_buf)
                        });
                        let found = (open.get(&uri)).map(|src| {
                            let data = root.map(|root| data(&root, &files(&open)));
                            inlay_hints(src, &data.unwrap_or_default())
                        });
                        Response::new_ok(request.id, found)
                    }
                    CodeLensRequest::METHOD => {
                        let params: CodeLensParams = serde_json::from_value(request.params)?;
                        let uri = params.text_document.uri;
                        let found = (open.get(&uri))
                            .zip(uri.to_file_path().ok())
                            .map(|(src, path)| lenses(&path, src));
                        Response::new_ok(request.id, found)
                    }
                    _ => Response::new_err(request.id, -32601, "not supported".into()),
                };
                connection.sender.send(Message::Response(response))?;
            }
            Message::Notification(notification) => {
                match notification.method.as_str() {
                    DidOpenTextDocument::METHOD => {
                        let params: DidOpenTextDocumentParams =
                            serde_json::from_value(notification.params)?;
                        let text = disk::unix(params.text_document.text);
                        open.insert(params.text_document.uri, text);
                    }
                    DidChangeTextDocument::METHOD => {
                        let params: DidChangeTextDocumentParams =
                            serde_json::from_value(notification.params)?;
                        // Whole files, as asked for.
                        if let Some(change) = params.content_changes.into_iter().last() {
                            open.insert(params.text_document.uri, disk::unix(change.text));
                        }
                    }
                    DidCloseTextDocument::METHOD => {
                        let params: DidCloseTextDocumentParams =
                            serde_json::from_value(notification.params)?;
                        open.remove(&params.text_document.uri);
                        publish(&connection, params.text_document.uri, Vec::new())?;
                        continue;
                    }
                    // Files changed on disk, as the editor was asked to say.
                    DidChangeWatchedFiles::METHOD => disk::forget(),
                    _ => continue,
                }
                changed = true;
            }
            Message::Response(_) => {}
        }
    }
    // Closed, so its threads end.
    drop(connection);
    io.join()?;
    Ok(())
}

/// How long the typing pauses before [`check_all`].
const PAUSE: Duration = Duration::from_millis(200);

/// Says what's wrong in every open file: a data file changed can break the
/// others. Whether it got through them; not if the editor wants something
/// else meanwhile.
fn check_all(
    connection: &Connection,
    open: &HashMap<Url, String>,
) -> Result<bool, Box<dyn Error + Sync + Send>> {
    disk::refresh();
    let files = files(open);
    for (uri, src) in open {
        if !connection.receiver.is_empty() {
            return Ok(false);
        }
        if let Ok(path) = uri.to_file_path() {
            publish(connection, uri.clone(), diagnostics(&path, src, &files))?;
        }
    }
    Ok(true)
}

fn publish(
    connection: &Connection,
    uri: Url,
    diagnostics: Vec<Diagnostic>,
) -> Result<(), Box<dyn Error + Sync + Send>> {
    let params = PublishDiagnosticsParams {
        uri,
        diagnostics,
        version: None,
    };
    let notification = Notification::new(PublishDiagnostics::METHOD.into(), params);
    connection
        .sender
        .send(Message::Notification(notification))?;
    Ok(())
}

/// What could go at `position` in `src`, the file at `path`.
fn completions(
    path: &Path,
    src: &str,
    position: Position,
    open: &HashMap<Url, String>,
) -> Vec<lsp_types::CompletionItem> {
    let at = offset(src, position);
    let root = path
        .ancestors()
        .find(|dir| dir.join("items.lisp").is_file());
    // In text, after a `{`: the names it can be.
    if let Some(typed) = complete::placeholder_begun(src, at) {
        return root.map_or_else(Vec::new, |root| {
            let files = files(open);
            if typed.starts_with(complete::PICTURE) {
                return complete::pictures(&data(root, &files));
            }
            let own = own_consts(&script_files(root, path, src, &files));
            complete::names(&own, &data(root, &files))
        });
    }
    let (head, n, parent, _) = complete::context(src, at);
    let Some(kind) = script::arg(head.as_deref(), n, parent.as_deref()) else {
        return Vec::new();
    };
    let files: HashMap<PathBuf, String> = (open.iter())
        .filter_map(|(uri, src)| Some((uri.to_file_path().ok()?, src.clone())))
        .collect();
    let data = match path
        .ancestors()
        .find(|dir| dir.join("items.lisp").is_file())
    {
        Some(root) => data(root, &files),
        None => complete::Data::default(),
    };
    complete::candidates(kind, &data)
}

/// What the word at `position` in `src` is: a command, or one of the
/// game's ids; what's said there, as the game shows it, and who says it.
fn hover(path: &Path, src: &str, position: Position, open: &HashMap<Url, String>) -> Option<Hover> {
    let at = offset(src, position);
    let root = path
        .ancestors()
        .find(|dir| dir.join("items.lisp").is_file())?;
    let files = files(open);
    let data = data(root, &files);
    let own = own_consts(&script_files(root, path, src, &files));
    // In a text only what's in braces is anything but words.
    let braces = src[..at].rfind(['{', '}', '"']);
    let braced = braces.is_some_and(|i| src[i..].starts_with('{'));
    let shown = preview::preview(src, at, own.clone(), &data, root);
    let about = || -> Option<String> {
        match complete::placeholder(src, at) {
            Some((_, name)) => complete::describe_name(name, &own, &data),
            // Whoever says it.
            None if let Some(person) = complete::said_at(src, at).and_then(|text| {
                script::speaker(&data.cast, text, &complete::npcs_of(root, path))
            }) =>
            {
                Some(person.form())
            }
            None if let Some(id) = complete::named_at(src, at) => {
                complete::describe(id, false, &data)
            }
            None if shown.is_some() && !braced => None,
            None => {
                let (start, word) = complete::word_at(src, at)?;
                // Where a form starts: a command.
                let head = src[..start].trim_end().ends_with('(');
                let about = complete::describe(word, head, &data);
                let chosen = head && word == "choose-party";
                let shown = chosen.then(|| preview::choosing(&data, root)).flatten();
                let parts: Vec<String> = shown.into_iter().chain(about).collect();
                (!parts.is_empty()).then(|| parts.join("\n\n"))
            }
        }
    };
    let about = about();
    let parts: Vec<String> = shown.into_iter().chain(about).collect();
    (!parts.is_empty()).then(|| Hover {
        contents: HoverContents::Markup(MarkupContent {
            kind: MarkupKind::Markdown,
            value: parts.join("\n\n"),
        }),
        range: None,
    })
}

/// Where the word at `position` in `src` is defined, see
/// [`complete::definition`]; a `{name}`, in the script's own files first.
fn definition(
    path: &Path,
    src: &str,
    position: Position,
    open: &HashMap<Url, String>,
) -> Option<Location> {
    let at = offset(src, position);
    // An included file: it, from the top.
    if complete::context(src, at).0.as_deref() == Some("include") {
        let line = src[..at].rfind('\n').map_or(0, |i| i + 1);
        let open = line + src[line..at].rfind('"')?;
        let close = at + src[at..].find('"')?;
        let file = path.parent()?.join(&src[open + 1..close]);
        let file = disk::clean(&file);
        disk::read(&file)?;
        let start = Position::new(0, 0);
        return Some(Location::new(
            Url::from_file_path(&file).ok()?,
            Range::new(start, start),
        ));
    }
    let root = path
        .ancestors()
        .find(|dir| dir.join("items.lisp").is_file())?;
    let own = complete::placeholder(src, at).and_then(|(_, name)| {
        let files = script_files(root, path, src, &files(open));
        files.into_iter().find_map(|(file, text)| {
            let (n, i) = complete::own_const_at(&text, name)?;
            Some((file, n, i))
        })
    });
    let (file, n, i) = match complete::placeholder(src, at) {
        Some(_) if let Some(own) = own => own,
        Some((_, name)) => complete::name_definition(root, name)?,
        None => {
            let (start, word) = complete::word_at(src, at)?;
            let head = src[..start].trim_end().ends_with('(');
            complete::definition(root, word, head)?
        }
    };
    let file = disk::clean(&file);
    // The column in UTF-16, as LSP counts.
    let line = disk::read(&file)?.lines().nth(n)?.to_owned();
    let column = line[..i.min(line.len())].encode_utf16().count() as u32;
    let at = Position::new(n as u32, column);
    Some(Location::new(
        Url::from_file_path(&file).ok()?,
        Range::new(at, at),
    ))
}

/// Everywhere the id or flag at `position` in `src` is used, whole, in
/// the game's scripts and maps (open ones as they're being written); not
/// for commands.
fn references(
    path: &Path,
    src: &str,
    position: Position,
    open: &HashMap<Url, String>,
) -> Vec<Location> {
    let at = offset(src, position);
    let Some(root) = path
        .ancestors()
        .find(|dir| dir.join("items.lisp").is_file())
    else {
        return Vec::new();
    };
    // A `{name}`: where it's written so, and where it's defined.
    let named = complete::placeholder(src, at).map(|(_, name)| name);
    let Some((start, word)) = named.map(|n| (0, n)).or_else(|| complete::word_at(src, at)) else {
        return Vec::new();
    };
    if named.is_none() && src[..start].trim_end().ends_with('(') {
        return Vec::new();
    }
    let open = files(open);
    let mut found = Vec::new();
    for file in disk::scripts(root) {
        let Some(text) = text_of(&file, &open) else {
            continue;
        };
        let Ok(uri) = Url::from_file_path(&file) else {
            continue;
        };
        let lines: Vec<&str> = text.lines().collect();
        let uses = match named {
            Some(name) => complete::find_placeholder(&text, name),
            None => complete::find_word(&text, word),
        };
        for (n, i) in uses {
            // Columns in UTF-16, as LSP counts.
            let column = |i: usize| lines[n][..i].encode_utf16().count() as u32;
            let range = Range::new(
                Position::new(n as u32, column(i)),
                Position::new(n as u32, column(i + word.len())),
            );
            found.push(Location::new(uri.clone(), range));
        }
    }
    if let Some((file, n, i)) = named.and_then(|name| complete::name_definition(root, name))
        && let Some(line) = disk::read(&file).and_then(|s| s.lines().nth(n).map(str::to_owned))
        && let Ok(uri) = Url::from_file_path(disk::clean(&file))
    {
        let column = |i: usize| line[..i].encode_utf16().count() as u32;
        let range = Range::new(
            Position::new(n as u32, column(i)),
            Position::new(n as u32, column(i + word.len())),
        );
        found.push(Location::new(uri, range));
    }
    found
}

/// The edits that give the flag at `position` in `src`, the file at `path`,
/// the name `new`, see [`saved::rename`]; or why it can't have it.
fn rename(
    path: &Path,
    src: &str,
    position: Position,
    new: &str,
    open: &HashMap<PathBuf, String>,
) -> Result<WorkspaceEdit, String> {
    let root = (path.ancestors()).find(|dir| dir.join("items.lisp").is_file());
    let (_, old) = saved::renamable(src, offset(src, position))
        .ok_or("only flags can have a new name here")?;
    saved::rename(root.ok_or("not one of the game's")?, &old, new, open)
}

/// Quick fixes for `diagnostics` in `src`: "Did you mean …?" for something
/// unknown, the nearest ids of its kind, each replacing it; and for a habit
/// the compiler warns of, what puts it right, see [`fixes`](mod@fixes).
fn fixes(
    path: &Path,
    uri: &Url,
    src: &str,
    diagnostics: &[Diagnostic],
    open: &HashMap<Url, String>,
) -> Vec<CodeActionOrCommand> {
    let Some(root) = path
        .ancestors()
        .find(|dir| dir.join("items.lisp").is_file())
    else {
        return Vec::new();
    };
    let files = files(open);
    let (data, set) = (data(root, &files), complete::set_flags(root, &files));
    let elsewhere = elsewhere::unknown(root, path, src, &files);
    let findings = saved::findings(root, path, src, &files);
    let lines: Vec<&str> = src.lines().collect();
    let mut found = Vec::new();
    for diagnostic in diagnostics {
        let here = |f: &&saved::Finding| f.is(diagnostic, src);
        if let Some(finding) = findings.iter().find(here) {
            for (title, file, edit) in finding.fixes(root, path, src, &files) {
                let Ok(uri) = Url::from_file_path(file) else {
                    continue;
                };
                found.push(CodeActionOrCommand::CodeAction(CodeAction {
                    title,
                    kind: Some(CodeActionKind::QUICKFIX),
                    diagnostics: Some(vec![diagnostic.clone()]),
                    edit: Some(WorkspaceEdit::new(HashMap::from([(uri, vec![edit])]))),
                    ..CodeAction::default()
                }));
            }
            continue;
        }
        if let Some(NumberOrString::String(code)) = &diagnostic.code {
            let pos = pos_at(&lines, diagnostic.range.start);
            for (title, fixed) in fixes::fixes(code, src, pos) {
                let mut changes = HashMap::from([(uri.clone(), vec![change(src, &fixed)])]);
                if code == "hides-at-start" {
                    let Some(maps) = property_edits(root, path, src, pos, &files) else {
                        continue;
                    };
                    changes.extend(maps);
                }
                found.push(CodeActionOrCommand::CodeAction(CodeAction {
                    title,
                    kind: Some(CodeActionKind::QUICKFIX),
                    diagnostics: Some(vec![diagnostic.clone()]),
                    edit: Some(WorkspaceEdit::new(changes)),
                    ..CodeAction::default()
                }));
            }
            continue;
        }
        let mut range = diagnostic.range;
        let (start, end) = (offset(src, range.start), offset(src, range.end));
        let Some(word) = src.get(start..end) else {
            continue;
        };
        // A form's command: past its `(`.
        let unknown = |u: &&elsewhere::Unknown| line_column(&lines, u.at) == diagnostic.range.start;
        let (word, known) = match word.strip_prefix('(') {
            _ if let Some(unknown) = elsewhere.iter().find(unknown) => {
                // Music's in quotes.
                let quote = if word.starts_with('"') { "\"" } else { "" };
                let known = unknown.known.iter();
                (word, known.map(|k| format!("{quote}{k}{quote}")).collect())
            }
            Some(command) => {
                range.start.character += 1;
                let names: Vec<String> = complete::commands().into_iter().map(|(n, _)| n).collect();
                (command, names)
            }
            None => {
                let known = complete::meant(&diagnostic.message, &data, &set);
                (word, known.into_iter().map(str::to_owned).collect())
            }
        };
        for meant in complete::nearest(word, known.iter().map(String::as_str)) {
            let edit = TextEdit::new(range, meant.to_owned());
            found.push(CodeActionOrCommand::CodeAction(CodeAction {
                title: format!("Did you mean {meant}?"),
                kind: Some(CodeActionKind::QUICKFIX),
                diagnostics: Some(vec![diagnostic.clone()]),
                edit: Some(WorkspaceEdit::new(HashMap::from([(
                    uri.clone(),
                    vec![edit],
                )]))),
                ..CodeAction::default()
            }));
        }
    }
    found
}

/// The one change that makes `src` `fixed`: what's the same before and
/// after it stays, and the cursor with it.
fn change(src: &str, fixed: &str) -> TextEdit {
    let same = |(a, b): &(char, char)| a == b;
    let before = src.chars().zip(fixed.chars()).take_while(same);
    let start: usize = before.map(|(c, _)| c.len_utf8()).sum();
    let after = (src[start..].chars().rev()).zip(fixed[start..].chars().rev());
    let end: usize = after.take_while(same).map(|(c, _)| c.len_utf8()).sum();
    TextEdit::new(
        Range::new(position(src, start), position(src, src.len() - end)),
        fixed[start..fixed.len() - end].to_owned(),
    )
}

/// The edits to the maps that give the objects with the script at `path`
/// the property its start section at `pos` in `src` stands for; `None` if
/// there are none, or one has such a property already.
fn property_edits(
    root: &Path,
    path: &Path,
    src: &str,
    pos: script::Pos,
    open: &HashMap<PathBuf, String>,
) -> Option<HashMap<Url, Vec<TextEdit>>> {
    let (name, flag) = fixes::hides(src, pos)?;
    let mut found = HashMap::new();
    let is_map = |p: &PathBuf| p.extension().is_some_and(|e| e == "tmx");
    for map in disk::scripts(root).into_iter().filter(is_map) {
        let text = text_of(&map, open)?;
        let dir = map.parent()?;
        let edits: Vec<TextEdit> = (fixes::property((&text, dir), path, (name, &flag))?
            .into_iter())
        .map(|(at, line)| {
            let at = position(&text, at);
            TextEdit::new(Range::new(at, at), line)
        })
        .collect();
        if !edits.is_empty() {
            found.insert(Url::from_file_path(&map).ok()?, edits);
        }
    }
    (!found.is_empty()).then_some(found)
}

/// The forms of the command whose arguments `position` in `src` is among,
/// the one being written marked; see [`complete::signatures`].
fn signature(src: &str, position: Position) -> Option<SignatureHelp> {
    let (head, n, _, _) = complete::context(src, offset(src, position));
    let found = complete::signatures(&head?);
    if found.is_empty() {
        return None;
    }
    // The first with as many arguments, as LSP counts places: UTF-16.
    let active = found
        .iter()
        .position(|(_, args)| args.len() > n)
        .unwrap_or(0);
    let signatures = (found.into_iter())
        .map(|(line, args)| {
            let at = |i: usize| line[..i].encode_utf16().count() as u32;
            let parameters = (args.iter())
                .map(|&(a, b)| ParameterInformation {
                    label: ParameterLabel::LabelOffsets([at(a), at(b)]),
                    documentation: None,
                })
                .collect();
            SignatureInformation {
                label: line,
                documentation: None,
                parameters: Some(parameters),
                active_parameter: None,
            }
        })
        .collect();
    Some(SignatureHelp {
        signatures,
        active_signature: Some(active as u32),
        active_parameter: Some(n as u32),
    })
}

/// `src`'s outline: its forms, `on start` or the id each defines, and a
/// form's `on` sections inside it (a monster's); none while it doesn't
/// read. With `src`'s `path`, an `(include "file")` has the file's
/// outline in it (open files as they are in the editor), up to
/// [`INCLUDES`] deep; an outline points only into its own file, so it's
/// all at the include.
fn outline(src: &str, path: Option<&Path>, open: &HashMap<PathBuf, String>) -> Vec<DocumentSymbol> {
    outline_in(src, path, open, INCLUDES)
}

/// How deep includes go, as in the game's build.
const INCLUDES: usize = 4;

/// [`outline`], includes `left` deep.
fn outline_in(
    src: &str,
    path: Option<&Path>,
    open: &HashMap<PathBuf, String>,
    left: usize,
) -> Vec<DocumentSymbol> {
    let Ok(forms) = script::read(src) else {
        return Vec::new();
    };
    let lines: Vec<&str> = src.lines().collect();
    let until = Position::new(lines.len() as u32, 0);
    let mut found = symbols(&forms, until, &lines, false);
    let includes = found.iter_mut().filter(|s| s.kind == SymbolKind::FILE);
    for include in includes.filter(|_| left > 0) {
        let Some(file) = path.and_then(|path| Some(path.parent()?.join(&include.name))) else {
            continue;
        };
        let src = match open.iter().find(|(open, _)| same(open, &file)) {
            Some((_, src)) => src.clone(),
            None => disk::read(&file).unwrap_or_default(),
        };
        let mut inside = outline_in(&src, Some(&file), open, left - 1);
        pin(&mut inside, include.range);
        include.children = (!inside.is_empty()).then_some(inside);
    }
    found
}

/// The outlines of the scripts under `root` (open files as they are in
/// the editor), what's at their top and the `on` sections in that,
/// whose names have `query`'s letters in turn, whatever their case.
fn workspace_symbols(
    root: &Path,
    query: &str,
    open: &HashMap<PathBuf, String>,
) -> Vec<SymbolInformation> {
    let mut paths = Vec::new();
    scripts(root, &mut paths);
    let query = query.to_lowercase();
    let wanted = |name: &str| {
        let mut name = name.to_lowercase().chars().collect::<Vec<_>>().into_iter();
        query.chars().all(|c| name.any(|n| n == c))
    };
    let mut found = Vec::new();
    for path in paths {
        let src = match open.iter().find(|(open, _)| same(open, &path)) {
            Some((_, src)) => src.clone(),
            None => disk::read(&path).unwrap_or_default(),
        };
        let (Ok(uri), Some(file)) = (Url::from_file_path(&path), path.file_name()) else {
            continue;
        };
        let file = file.to_string_lossy();
        #[allow(deprecated)]
        let mut add = |symbol: &DocumentSymbol, within: &str| {
            if wanted(&symbol.name) {
                found.push(SymbolInformation {
                    name: symbol.name.clone(),
                    kind: symbol.kind,
                    tags: None,
                    deprecated: None,
                    location: Location::new(uri.clone(), symbol.selection_range),
                    container_name: Some(within.to_owned()),
                });
            }
        };
        // Includes' own are in their files.
        for top in outline_in(&src, None, open, 0) {
            add(&top, &file);
            let within = format!("{file}: {}", top.name);
            for inner in top.children.iter().flatten() {
                if inner.kind == SymbolKind::EVENT {
                    add(inner, &within);
                }
            }
        }
    }
    found
}

/// The `.lisp` files under `dir`, but in hidden folders and `target`.
fn scripts(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for path in entries.flatten().map(|e| e.path()) {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if name.starts_with('.') || name == "target" || name == "node_modules" {
            continue;
        }
        if path.is_dir() {
            scripts(&path, found);
        } else if path.extension().is_some_and(|e| e == "lisp") {
            found.push(path);
        }
    }
}

/// `symbols` and theirs all at `range`.
fn pin(symbols: &mut [DocumentSymbol], range: Range) {
    for symbol in symbols {
        symbol.range = range;
        symbol.selection_range = Range::new(range.start, range.start);
        pin(symbol.children.as_deref_mut().unwrap_or_default(), range);
    }
}

/// After each `{id}` in `src`'s text naming a const, the file's own or
/// `consts.lisp`'s, its text: up to [`HINT`] letters of it.
fn inlay_hints(src: &str, data: &complete::Data) -> Vec<InlayHint> {
    let own = complete::own_consts(src);
    let text = |id: &str| {
        (own.iter().chain(&data.consts))
            .find(|(n, _)| n == id)
            .map(|(_, t)| t)
    };
    let mut hints = Vec::new();
    let (mut string, mut escaped) = (false, false);
    for (n, line) in src.lines().enumerate() {
        let mut units = 0;
        for (i, c) in line.char_indices() {
            units += c.len_utf16();
            match c {
                _ if escaped => escaped = false,
                '\\' if string => escaped = true,
                '"' => string = !string,
                ';' if !string => break,
                '{' if string => {
                    let Some(close) = line[i..].find('}') else {
                        continue;
                    };
                    let Some(said) = text(&line[i + 1..i + close]) else {
                        continue;
                    };
                    let shown = match said.chars().count() > HINT {
                        true => format!("{}…", said.chars().take(HINT).collect::<String>()),
                        false => said.clone(),
                    };
                    let end = units + line[i + 1..=i + close].encode_utf16().count();
                    hints.push(InlayHint {
                        position: Position::new(n as u32, end as u32),
                        label: InlayHintLabel::String(shown),
                        kind: None,
                        text_edits: None,
                        tooltip: None,
                        padding_left: Some(true),
                        padding_right: Some(true),
                        data: None,
                    });
                }
                _ => {}
            }
        }
    }
    hints
}

/// The most letters of a const's text an inlay hint shows.
const HINT: usize = 24;

/// "▶ Run Test" and "▶ Play" over each `(test …)` in `src`, the file at
/// `path`: the editor runs the command, `gameScript.runTest` or `playTest`,
/// with the file and the test's name (see `editors/vscode`).
fn lenses(path: &Path, src: &str) -> Vec<CodeLens> {
    let Ok(forms) = script::read(src) else {
        return Vec::new();
    };
    let lines: Vec<&str> = src.lines().collect();
    let tests = forms.iter().filter_map(|form| match form {
        script::Expr::List(parts, pos) if symbol(parts.first()) == Some("test") => {
            match parts.get(1) {
                Some(script::Expr::Str(name, _)) => Some((name, line_column(&lines, *pos))),
                _ => None,
            }
        }
        _ => None,
    });
    tests
        .flat_map(|(name, at)| {
            [
                ("▶ Run Test", "gameScript.runTest"),
                ("▶ Play", "gameScript.playTest"),
            ]
            .map(|(title, command)| CodeLens {
                range: Range::new(at, at),
                command: Some(Command {
                    title: title.into(),
                    command: command.into(),
                    arguments: Some(vec![path.to_string_lossy().into(), name.as_str().into()]),
                }),
                data: None,
            })
        })
        .collect()
}

/// The command `e` is, "" if it isn't one.
fn head(e: &script::Expr) -> &str {
    match e {
        script::Expr::List(parts, _) => symbol(parts.first()).unwrap_or(""),
        _ => "",
    }
}

/// `e`'s name, if it's a symbol.
fn symbol(e: Option<&script::Expr>) -> Option<&str> {
    match e {
        Some(script::Expr::Symbol(s, _)) => Some(s),
        _ => None,
    }
}

/// The symbols among `forms` in `lines`, each to the next form, the last
/// to `until`; only `on` sections if `inner`.
fn symbols(
    forms: &[script::Expr],
    until: Position,
    lines: &[&str],
    inner: bool,
) -> Vec<DocumentSymbol> {
    let at = |pos| line_column(lines, pos);
    let lists: Vec<(&[script::Expr], script::Pos)> = (forms.iter())
        .filter_map(|f| match f {
            script::Expr::List(parts, pos) => Some((parts.as_slice(), *pos)),
            _ => None,
        })
        .collect();
    let mut found = Vec::new();
    for (k, &(parts, pos)) in lists.iter().enumerate() {
        let Some(head) = symbol(parts.first()) else {
            continue;
        };
        if inner && head != "on" {
            continue;
        }
        // What it's named by: past its number, in `saved.lisp`.
        let named = match (head, parts.get(1)) {
            ("removed", _) => parts.get(3),
            (_, Some(script::Expr::Int(..))) => parts.get(2),
            (_, first) => first,
        };
        let named = || symbol(named).unwrap_or(head).to_owned();
        let (name, kind) = match head {
            "on" => {
                let words: Vec<&str> = parts[1..].iter().map_while(|p| symbol(Some(p))).collect();
                (format!("on {}", words.join(" ")), SymbolKind::EVENT)
            }
            "monster" => (named(), SymbolKind::STRUCT),
            "character" => (named(), SymbolKind::CLASS),
            "item" | "card" | "const" => (named(), SymbolKind::CONSTANT),
            // Its file's outline goes in it, see `outline`.
            "include" => match parts.get(1) {
                Some(script::Expr::Str(file, _)) => (file.clone(), SymbolKind::FILE),
                _ => continue,
            },
            // Not a box like the commands: a wrench.
            "test" => match parts.get(1) {
                Some(script::Expr::Str(name, _)) => (name.clone(), SymbolKind::PROPERTY),
                _ => (head.to_owned(), SymbolKind::PROPERTY),
            },
            _ => (named(), SymbolKind::FUNCTION),
        };
        let detail = match (head, parts.get(2)) {
            ("on", _) => None,
            ("test" | "include", _) => Some(head.to_owned()),
            (_, Some(script::Expr::Str(text, _))) => Some(format!("{head} \"{text}\"")),
            _ => Some(head.to_owned()),
        };
        let start = at(pos);
        let range = Range::new(start, lists.get(k + 1).map_or(until, |&(_, p)| at(p)));
        let children = match head {
            "include" => Vec::new(),
            "on" => tree(&parts[1..], lines, In::Commands),
            "test" => tree(parts.get(2..).unwrap_or_default(), lines, In::Commands),
            _ if inner => Vec::new(),
            _ => symbols(&parts[1..], range.end, lines, true),
        };
        #[allow(deprecated)]
        found.push(DocumentSymbol {
            name,
            detail,
            kind,
            tags: None,
            deprecated: None,
            range,
            selection_range: Range::new(start, start),
            children: (!children.is_empty()).then_some(children),
        });
    }
    found
}

/// What a list of lists in a script is, for [`tree`].
#[derive(Clone, Copy, PartialEq)]
enum In {
    Commands,
    /// A branch's or an expect's condition.
    Condition,
    /// A `pick-item`'s branches, each named by its item or items.
    Picks,
}

/// A symbol for each list among `exprs`, and each list in those: a
/// script's commands, named by their first word, with the plain words
/// after it as the detail.
fn tree(exprs: &[script::Expr], lines: &[&str], within: In) -> Vec<DocumentSymbol> {
    let cond = within == In::Condition;
    let mut found = Vec::new();
    for e in exprs {
        let script::Expr::List(parts, pos) = e else {
            continue;
        };
        // What it is shows in its icon: a condition, what branches or
        // loops, a question and its answers, what's said, the rest.
        let head = symbol(parts.first());
        let kind = match head {
            _ if cond => SymbolKind::BOOLEAN,
            Some(
                "if" | "when" | "unless" | "once" | "loop" | "break" | "end" | "do" | "one-of",
            ) => SymbolKind::OPERATOR,
            _ if within == In::Picks => SymbolKind::ENUM_MEMBER,
            Some("ask" | "code" | "pick-item" | "cook") => SymbolKind::ENUM,
            Some("say" | "think" | "page") => SymbolKind::STRING,
            Some("expect") => SymbolKind::KEY,
            None if matches!(parts.first(), Some(script::Expr::Str(..))) => SymbolKind::ENUM_MEMBER,
            _ => SymbolKind::FUNCTION,
        };
        // An answer by its text, an item picked by its name, a pair of
        // them by both.
        let items = |e: &script::Expr| match e {
            script::Expr::List(items, _) => (items.iter())
                .map(|i| symbol(Some(i)).unwrap_or("…"))
                .collect::<Vec<_>>()
                .join(" + "),
            e => symbol(Some(e)).unwrap_or("…").to_owned(),
        };
        let name = match parts.first() {
            Some(script::Expr::Str(text, _)) => format!("{text:?}"),
            Some(first) if within == In::Picks => items(first),
            _ => head.unwrap_or("(…)").to_owned(),
        };
        let words: Vec<String> = (parts.iter().skip(1))
            .filter_map(|p| match p {
                script::Expr::Symbol(s, _) => Some(s.clone()),
                script::Expr::Int(n, _) => Some(n.to_string()),
                script::Expr::Str(s, _) => Some(format!("{s:?}")),
                script::Expr::List(..) => None,
            })
            .collect();
        let mut detail = words.join(" ");
        if let Some((cut, _)) = detail.char_indices().nth(40) {
            detail.truncate(cut);
            detail.push('…');
        }
        let start = line_column(lines, *pos);
        // A branch's or an expect's condition, and what's in it.
        let children = match head {
            _ if cond => tree(parts, lines, In::Condition),
            _ if within == In::Picks => tree(&parts[1..], lines, In::Commands),
            Some("if" | "when" | "unless" | "once" | "expect") if parts.len() > 1 => {
                let mut children = tree(&parts[1..2], lines, In::Condition);
                children.extend(tree(&parts[2..], lines, In::Commands));
                children
            }
            Some("pick-item" | "cook") => tree(&parts[1..], lines, In::Picks),
            _ => tree(parts, lines, In::Commands),
        };
        #[allow(deprecated)]
        found.push(DocumentSymbol {
            name,
            detail: (!detail.is_empty()).then_some(detail),
            kind,
            tags: None,
            deprecated: None,
            range: Range::new(start, close(lines, *pos)),
            selection_range: Range::new(start, start),
            children: (!children.is_empty()).then_some(children),
        });
    }
    found
}

/// Where the reader's `pos` (line and column in characters, from 1) is
/// in `lines`, its column in UTF-16 as LSP counts.
fn line_column(lines: &[&str], pos: script::Pos) -> Position {
    let line = lines.get(pos.line - 1).copied().unwrap_or("");
    let units: usize = line.chars().take(pos.column - 1).map(char::len_utf16).sum();
    Position::new(pos.line as u32 - 1, units as u32)
}

/// The reader's place, see [`line_column`], of `position` in `lines`.
fn pos_at(lines: &[&str], position: Position) -> script::Pos {
    let line = lines.get(position.line as usize).copied().unwrap_or("");
    let mut units = 0;
    let before = line.chars().take_while(|c| {
        let there = units < position.character as usize;
        units += c.len_utf16();
        there
    });
    script::Pos::new(position.line as usize + 1, before.count() + 1)
}

/// Just past the `)` closing the list opened at `pos`, skipping strings
/// and comments; the end of `lines` if it's never closed.
fn close(lines: &[&str], pos: script::Pos) -> Position {
    let (mut depth, mut string, mut escaped) = (0, false, false);
    for (n, line) in lines.iter().enumerate().skip(pos.line - 1) {
        let skip = if n == pos.line - 1 { pos.column - 1 } else { 0 };
        let mut units: usize = line.chars().take(skip).map(char::len_utf16).sum();
        for c in line.chars().skip(skip) {
            units += c.len_utf16();
            match c {
                _ if escaped => escaped = false,
                '\\' if string => escaped = true,
                '"' => string = !string,
                _ if string => {}
                ';' => break,
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        return Position::new(n as u32, units as u32);
                    }
                }
                _ => {}
            }
        }
    }
    Position::new(lines.len() as u32, 0)
}

/// The open files, by path.
fn files(open: &HashMap<Url, String>) -> HashMap<PathBuf, String> {
    (open.iter())
        .filter_map(|(uri, src)| Some((uri.to_file_path().ok()?, src.clone())))
        .collect()
}

/// How many bytes into `src` `position` is, its column counted in UTF-16
/// as LSP does.
fn offset(src: &str, position: Position) -> usize {
    let mut at = 0;
    for (n, line) in src.split_inclusive('\n').enumerate() {
        if n == position.line as usize {
            let mut units = 0;
            for (i, c) in line.char_indices() {
                if units >= position.character as usize {
                    return at + i;
                }
                units += c.len_utf16();
            }
            return at + line.trim_end_matches('\n').len();
        }
        at += line.len();
    }
    src.len()
}

/// The game's data under `root`, for completion: what of it reads.
fn data(root: &Path, open: &HashMap<PathBuf, String>) -> complete::Data {
    let text = |file: &str| {
        included(root, file, open)
            .map(|f| f.src)
            .unwrap_or_default()
    };
    let mut items = script::items(&text("items.lisp")).unwrap_or_default();
    let skills = script::skills(&text("skills.lisp")).unwrap_or_default();
    let _ = script::burn_in(&mut items, &skills);
    complete::add_unknown(&mut items, root, open);
    let cards = script::cards(&text("cards.lisp")).unwrap_or_default();
    let characters = script::characters(&text("party.lisp")).unwrap_or_default();
    let consts = script::consts(&text("consts.lisp")).unwrap_or_default();
    let songs = script::songs(&text("songs.lisp")).unwrap_or_default();
    let sounds = script::sounds();
    let defs = script::Defs {
        items: &items,
        skills: &skills,
        cards: &cards,
        characters: &characters,
        sounds: &sounds,
        songs: &songs,
        consts: &consts,
        ..script::Defs::default()
    };
    let monsters = script::monsters(&text("monsters.lisp"), &mut script::Flags::default(), defs)
        .unwrap_or_default();
    complete::Data {
        monsters,
        consts,
        flags: complete::flags(root),
        music: complete::music(root),
        items,
        skills,
        cards,
        characters,
        sounds,
        songs,
        cast: script::cast(&text("cast.lisp")).unwrap_or_default(),
        saved: saved::entries(root, open),
    }
}

/// `src` formatted, as one edit; `None` if it's formatted already.
fn format(src: &str) -> Option<Vec<TextEdit>> {
    let mut formatted = script::format(src);
    if !formatted.ends_with('\n') {
        formatted.push('\n');
    }
    let lines = src.lines().count() as u32 + 1;
    let all = Range::new(Position::new(0, 0), Position::new(lines, 0));
    (formatted != src).then(|| vec![TextEdit::new(all, formatted)])
}

/// What's wrong in `src`, the file at `path`: the compiler's error, where
/// it says (`line 3:5: …`): the word there, a form's command, the whole
/// line without a column; or its warnings; and flags read that nothing
/// sets, as errors, which they are to the build.
fn diagnostics(path: &Path, src: &str, open: &HashMap<PathBuf, String>) -> Vec<Diagnostic> {
    let mut found = match check(path, src, open) {
        Err(message) => vec![at_line(src, message, DiagnosticSeverity::ERROR)],
        // An included file's are on that file.
        Ok(warnings) => (warnings.iter())
            .filter(|warning| warning.file.is_empty())
            .map(|warning| Diagnostic {
                code: Some(NumberOrString::String(warning.code.into())),
                ..at_line(src, warning.to_string(), DiagnosticSeverity::WARNING)
            })
            .collect(),
    };
    // Flags read that nothing sets: a typo, likely.
    if let Some(root) = path
        .ancestors()
        .find(|dir| dir.join("items.lisp").is_file())
    {
        // Not those of the game's Rust tests, with names of their own.
        if path.starts_with(root.join("src")) {
            return found;
        }
        found.extend((saved::findings(root, path, src, open).iter()).map(|f| f.diagnostic(src)));
        if path.ends_with(saved::FILE) {
            return found;
        }
        let set = complete::set_flags(root, open);
        for complete::Named { at, name, .. } in complete::unset_flags(src, &set) {
            found.push(Diagnostic {
                range: saved::range(src, at, name.len()),
                severity: Some(DiagnosticSeverity::ERROR),
                source: Some("script".into()),
                message: format!("{name} is never set: no (set {name}) anywhere"),
                ..Diagnostic::default()
            });
        }
        for unknown in elsewhere::unknown(root, path, src, open) {
            let severity = match unknown.breaks {
                true => DiagnosticSeverity::ERROR,
                false => DiagnosticSeverity::WARNING,
            };
            let message = format!("line {}: {}", unknown.at, unknown.what);
            found.push(at_line(src, message, severity));
        }
    }
    found
}

/// Where `at` bytes into `src` is, as LSP counts: line, and column in
/// UTF-16.
fn position(src: &str, at: usize) -> Position {
    let before = &src[..at.min(src.len())];
    let line = before.matches('\n').count() as u32;
    let start = before.rfind('\n').map_or(0, |i| i + 1);
    Position::new(line, before[start..].encode_utf16().count() as u32)
}

/// The compiler's `message` about `src` as a diagnostic, see
/// [`diagnostics`].
fn at_line(src: &str, message: String, severity: DiagnosticSeverity) -> Diagnostic {
    // "line 12:5: …", the first a line's named; numbers from 1.
    let number = |s: &str| {
        s.split(|c: char| !c.is_ascii_digit())
            .next()?
            .parse::<usize>()
            .ok()
    };
    let (line, column) = (message.split("line ").skip(1))
        .find_map(|rest| {
            Some((
                number(rest)?,
                rest.split_once(':').and_then(|(_, c)| number(c)),
            ))
        })
        .unwrap_or((1, None));
    let text = src.lines().nth(line.saturating_sub(1)).unwrap_or("");
    let chars: Vec<char> = text.chars().collect();
    let (start, end) = match column.map(|c| c.saturating_sub(1)) {
        Some(at) if at < chars.len() => {
            // A form: its command; a string: to its end; else the word.
            let from = if chars[at] == '(' { at + 1 } else { at };
            let end = match chars.get(from) {
                Some('"') => (from + 1..chars.len())
                    .find(|&i| chars[i] == '"' && chars[i - 1] != '\\')
                    .map_or(chars.len(), |i| i + 1),
                _ => (from..chars.len())
                    .find(|&i| chars[i].is_whitespace() || "()\";".contains(chars[i]))
                    .unwrap_or(chars.len()),
            };
            (at, end.max(at + 1))
        }
        _ => (0, chars.len()),
    };
    // Columns as LSP counts them: UTF-16.
    let utf16 = |n: usize| {
        chars[..n.min(chars.len())]
            .iter()
            .map(|c| c.len_utf16() as u32)
            .sum::<u32>()
    };
    let line = line.saturating_sub(1) as u32;
    Diagnostic {
        range: Range::new(
            Position::new(line, utf16(start)),
            Position::new(line, utf16(end)),
        ),
        severity: Some(severity),
        source: Some("script".into()),
        message,
        ..Diagnostic::default()
    }
}

/// The game's data files, read by `game/build.rs`.
const DATA: [&str; 9] = [
    "items.lisp",
    "skills.lisp",
    "anims.lisp",
    "cards.lisp",
    "party.lisp",
    "consts.lisp",
    "monsters.lisp",
    "songs.lisp",
    "habits.lisp",
];

/// What's still to be written of who's who, a warning on each form.
fn unwritten(cast: &[script::Person]) -> Vec<script::Warning> {
    (cast.iter())
        .filter(|person| !person.unwritten().is_empty())
        .map(|person| script::Warning {
            file: String::new(),
            at: script::Pos::new(person.line, 1),
            code: "unwritten",
            what: format!("still to be written: {}", person.unwritten().join(", ")),
        })
        .collect()
}

/// Data file `file` under `root`, its `(include "file")`s in place: open
/// files as they are in the editor, the rest from disk.
fn included(
    root: &Path,
    file: &str,
    open: &HashMap<PathBuf, String>,
) -> Result<script::Included, String> {
    let read = |path: &Path| match open.iter().find(|(open, _)| same(open, path)) {
        Some((_, src)) => Ok(src.clone()),
        None => disk::read(path).ok_or_else(|| "not there".to_owned()),
    };
    script::include(&read(&root.join(file))?, root, &read)
}

/// Error `e` about data file `file` (its includes in place, `found`), as
/// the file `name` shows it: one in it as is, another's naming it.
fn at(file: &str, name: &str, found: Option<&script::Included>, e: String) -> String {
    let e = found.map_or(e.clone(), |found| found.locate(e));
    match e.strip_prefix(name).and_then(|e| e.strip_prefix(": ")) {
        Some(own) if file != name => own.to_owned(),
        _ if file == name => e,
        _ => format!("{file}: {e}"),
    }
}

/// Compiles `src`, the file at `path`, as `game/build.rs` does, with the
/// game's data: the files open as they are in the editor, the rest from
/// disk. A data file is read as such; any other is an NPC's script. Returns
/// its warnings.
fn check(
    path: &Path,
    src: &str,
    open: &HashMap<PathBuf, String>,
) -> Result<Vec<script::Warning>, String> {
    let Some(root) = path
        .ancestors()
        .find(|dir| dir.join("items.lisp").is_file())
    else {
        return Ok(Vec::new());
    };
    let name = path
        .strip_prefix(root)
        .ok()
        .and_then(Path::to_str)
        .unwrap_or("");
    // Made for the game's Rust tests, which say what's wrong in it.
    if name.starts_with("src/") {
        return Ok(Vec::new());
    }
    if name == "cast.lisp" {
        return Ok(unwritten(&script::cast(src)?));
    }
    if name == saved::FILE {
        return script::saved::saved(src).map(|_| Vec::new());
    }
    let mut open = open.clone();
    open.insert(path.to_path_buf(), src.to_owned());
    // Each data file, its includes in place; this one maybe among them.
    let mut included = HashMap::new();
    for file in DATA {
        let found = self::included(root, file, &open).map_err(|e| at(file, name, None, e))?;
        included.insert(file, found);
    }
    let fragment = (included.values()).any(|found| found.files.iter().any(|f| same(f, path)));
    let text = |file: &str| included[file].src.clone();
    // An error says which file it's in, unless it's this one.
    let at = |file: &'static str| {
        let found = &included[file];
        move |e: String| at(file, name, Some(found), e)
    };
    let mut items = script::items(&text("items.lisp")).map_err(at("items.lisp"))?;
    let skills = script::skills(&text("skills.lisp")).map_err(at("skills.lisp"))?;
    script::burn_in(&mut items, &skills).map_err(at("items.lisp"))?;
    complete::add_unknown(&mut items, root, &open);
    let cards = script::cards(&text("cards.lisp")).map_err(at("cards.lisp"))?;
    let characters = script::characters(&text("party.lisp")).map_err(at("party.lisp"))?;
    let consts = script::consts(&text("consts.lisp")).map_err(at("consts.lisp"))?;
    let songs = script::songs(&text("songs.lisp")).map_err(at("songs.lisp"))?;
    script::habits(&text("habits.lisp")).map_err(at("habits.lisp"))?;
    let sounds = script::sounds();
    let mut flags = script::Flags::default();
    let mut defs = script::Defs {
        items: &items,
        skills: &skills,
        cards: &cards,
        characters: &characters,
        sounds: &sounds,
        songs: &songs,
        monsters: &[],
        consts: &consts,
        dir: path.parent(),
        object: None,
    };
    let monsters =
        script::monsters(&text("monsters.lisp"), &mut flags, defs).map_err(at("monsters.lisp"))?;
    let anims = script::anims(&text("anims.lisp")).map_err(at("anims.lisp"))?;
    // It names the file itself.
    let own = |e: String| match e.strip_prefix(&format!("{name}: ")) {
        Some(e) => e.to_owned(),
        None => e,
    };
    anims.check(&items, &skills, &monsters).map_err(own)?;
    defs.monsters = &monsters;
    let mut scripted = Vec::new();
    for item in &items {
        let script = script::item_script(item, &mut flags, defs).map_err(at("items.lisp"))?;
        scripted.extend(script.map(|script| script.warnings).unwrap_or_default());
    }
    if name == "items.lisp" {
        return Ok(scripted);
    }
    if DATA.contains(&name) || name == "world.lisp" || fragment {
        // Its monsters', those in this file.
        let places = &included["monsters.lisp"];
        let warnings = (monsters.iter()).flat_map(|m| &m.script.warnings);
        let mine = |w: &script::Warning| match w.file.as_str() {
            "" => name == "monsters.lisp",
            file => name == file,
        };
        return Ok((warnings.map(|w| places.warning(w)).filter(mine))
            .map(|warning| script::Warning {
                file: String::new(),
                ..warning
            })
            .collect());
    }
    // For any object that uses it, its prop:names one's.
    let object = script::Object {
        id: String::new(),
        props: complete::props_for(root, path),
    };
    // Included in another, it may say what's in that one's consts.
    let mut named = own_consts(&script_files(root, path, src, &open));
    named.extend(consts.iter().cloned());
    defs.consts = &named;
    defs.object = Some(&object);
    let script = script::compile(src, &mut flags, defs)?;
    // Its tests, as far as they can be checked off the map; a test file at
    // the bottom of a script, as in that script, its `(const …)` named.
    let tests = match includer(root, path, &open) {
        Some((script, text)) => {
            script::tests_as_in(src, path.parent(), &text, script.parent(), defs)?
        }
        None => script::tests(src, path.parent(), defs)?,
    };
    for test in tests {
        test.compile(&mut flags, defs)?;
    }
    Ok(script.warnings)
}

/// The script under `root` that includes the file at `path`, and its text
/// (an open one's as edited): for a test file, the NPC's script it's at
/// the bottom of.
fn includer(
    root: &Path,
    path: &Path,
    open: &HashMap<PathBuf, String>,
) -> Option<(PathBuf, String)> {
    let lisp = |p: &PathBuf| p.extension().is_some_and(|e| e == "lisp") && !same(p, path);
    disk::scripts(root).into_iter().filter(lisp).find_map(|p| {
        let src = text_of(&p, open)?;
        let dir = p.parent()?;
        let included = includes(&src).any(|file| same(&dir.join(file), path));
        included.then_some((p, src))
    })
}

/// The text of `file`: as it's open if it is, else as saved.
fn text_of(file: &Path, open: &HashMap<PathBuf, String>) -> Option<String> {
    let opened = open.get(file).or_else(|| {
        let mut all = open.iter();
        all.find_map(|(path, text)| same(path, file).then_some(text))
    });
    opened.cloned().or_else(|| disk::read(file))
}

/// The files `(include "…")` in `src` names.
fn includes(src: &str) -> impl Iterator<Item = &str> {
    let after = src.split("(include \"").skip(1);
    after.filter_map(|rest| rest.split('"').next())
}

/// The files of the script the file at `path`, `src`, is part of, each
/// with its text (an open one's as edited): the script including it if
/// one does, else it, then what that includes.
fn script_files(
    root: &Path,
    path: &Path,
    src: &str,
    open: &HashMap<PathBuf, String>,
) -> Vec<(PathBuf, String)> {
    let top = includer(root, path, open).unwrap_or_else(|| (path.to_path_buf(), src.to_owned()));
    let mut found = vec![top];
    let mut next = 0;
    // As deep as the compiler goes, and no further on a loop.
    while next < found.len() && found.len() < 16 {
        let (file, text) = found[next].clone();
        next += 1;
        let dir = file.parent().unwrap_or(Path::new(""));
        for name in includes(&text) {
            let file = dir.join(name);
            if found.iter().any(|(f, _)| same(f, &file)) {
                continue;
            }
            let text = match same(&file, path) {
                true => Some(src.to_owned()),
                false => text_of(&file, open),
            };
            found.extend(text.map(|text| (file, text)));
        }
    }
    found
}

/// The `(const …)` of a script's `files`, see [`script_files`].
fn own_consts(files: &[(PathBuf, String)]) -> Vec<(String, String)> {
    (files.iter())
        .flat_map(|(_, text)| complete::own_consts(text))
        .collect()
}

/// "Extract const" on the text `at` in `src`, the file at
/// `path`: a `(const id "text")` at the top of the script it's part of,
/// and `{id}` for the text wherever it's said or a choice in the script's
/// files, its tests too; the const already there if one has the text.
fn extract_const(
    path: &Path,
    src: &str,
    at: Position,
    open: &HashMap<Url, String>,
) -> Option<CodeActionOrCommand> {
    let root = path
        .ancestors()
        .find(|dir| dir.join("items.lisp").is_file())?;
    let (from, to) = complete::text_at(src, offset(src, at))?;
    let text = &src[from..to];
    let opened = files(open);
    let files = script_files(root, path, src, &opened);
    let own = own_consts(&files);
    let data = data(root, &opened);
    let have = own
        .iter()
        .find(|(_, t)| t == text)
        .map(|(id, _)| id.clone());
    let id = have.clone().unwrap_or_else(|| {
        complete::const_id(text, |id| {
            (own.iter().chain(&data.consts)).any(|(n, _)| n == id)
                || data.characters.iter().any(|c| c.id == id)
        })
    });
    let mut changes: HashMap<Url, Vec<TextEdit>> = HashMap::new();
    for (n, (file, content)) in files.iter().enumerate() {
        let mut edits = Vec::new();
        if n == 0 && have.is_none() {
            let (at, line) = complete::add_const(content, &format!("(const {id} \"{text}\")"));
            let at = position(content, at);
            edits.push(TextEdit::new(Range::new(at, at), line));
        }
        let quoted = format!("\"{text}\"");
        for (at, _) in content.match_indices(&quoted) {
            if complete::text_at(content, at + 1) == Some((at + 1, at + quoted.len() - 1)) {
                let range = Range::new(
                    position(content, at + 1),
                    position(content, at + quoted.len() - 1),
                );
                edits.push(TextEdit::new(range, format!("{{{id}}}")));
            }
        }
        // As the editor has it, if it's open.
        let uri = (open.keys())
            .find(|uri| uri.to_file_path().is_ok_and(|p| same(&p, file)))
            .cloned()
            .or_else(|| Url::from_file_path(disk::clean(file)).ok())?;
        if !edits.is_empty() {
            changes.entry(uri).or_default().extend(edits);
        }
    }
    Some(CodeActionOrCommand::CodeAction(CodeAction {
        title: format!("Extract const {id}"),
        kind: Some(CodeActionKind::REFACTOR_EXTRACT),
        edit: Some(WorkspaceEdit::new(changes)),
        ..CodeAction::default()
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `src`'s outline, as of no file.
    fn outline_of(src: &str) -> Vec<DocumentSymbol> {
        outline(src, None, &HashMap::new())
    }

    /// An include's outline is in it, all at the include, the file as
    /// it's open if it is; Ctrl+T finds what's in every script, each where
    /// it is, `on` sections in what's at the top too.
    #[test]
    fn includes_outlined_and_symbols_found() {
        let dir = std::env::temp_dir().join(format!("lsp-outline-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (base, tests) = (dir.join("base.lisp"), dir.join("base.test.lisp"));
        std::fs::write(&tests, "(test \"talks\" (interact))\n").unwrap();
        let src = "(on interact (say \"Hi\"))\n\n(include \"base.test.lisp\")\n";
        std::fs::write(&base, src).unwrap();
        let found = outline(src, Some(&base), &HashMap::new());
        assert_eq!(found[1].name, "base.test.lisp");
        let inside = found[1].children.as_ref().expect("nothing in it");
        assert_eq!(
            (inside[0].name.as_str(), inside[0].range),
            ("talks", found[1].range)
        );
        let open = HashMap::from([(tests.clone(), "(test \"walks\")".to_owned())]);
        let found = outline(src, Some(&base), &open);
        assert_eq!(found[1].children.as_ref().unwrap()[0].name, "walks");

        let names = |query: &str| -> Vec<(String, PathBuf)> {
            (workspace_symbols(&dir, query, &HashMap::new()).into_iter())
                .map(|s| (s.name, s.location.uri.to_file_path().unwrap()))
                .collect()
        };
        assert_eq!(names("TLK"), [("talks".to_owned(), tests.clone())]);
        assert_eq!(
            names("on inter"),
            [("on interact".to_owned(), base.clone())]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A file of the small game made for these tests: the real one can
    /// change without them.
    fn game(file: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("fixtures/game")
            .join(file)
    }

    /// The files of the real game, and of the tests' own, are fine: no
    /// errors, no flags never set. What the compiler warns of doesn't stop
    /// anyone.
    #[test]
    fn the_game_checks() {
        let real = Path::new(env!("CARGO_MANIFEST_DIR")).join("../game");
        for path in [real, game("")]
            .iter()
            .flat_map(|root| disk::scripts(root))
            .filter(|p| p.extension().is_some_and(|e| e == "lisp"))
        {
            let src = std::fs::read_to_string(&path).unwrap();
            let found: Vec<String> = diagnostics(&path, &src, &HashMap::new())
                .into_iter()
                .filter(|d| d.code.is_none() && d.severity != Some(DiagnosticSeverity::HINT))
                .map(|d| d.message)
                .collect();
            assert!(found.is_empty(), "{}: {found:?}", path.display());
        }
    }

    /// A data file's `(include "file")`: errors in that file land there,
    /// as it is in the editor; Ctrl+click on the name opens it.
    #[test]
    fn included_data_files() {
        let root = std::env::temp_dir().join(format!("lsp-include-{}", std::process::id()));
        std::fs::create_dir_all(root.join("monsters")).unwrap();
        for file in DATA {
            std::fs::copy(game(file), root.join(file)).unwrap();
        }
        let monsters = root.join("monsters.lisp");
        let mut src = std::fs::read_to_string(&monsters).unwrap();
        src += "\n(include \"monsters/extra.lisp\")\n";
        std::fs::write(&monsters, &src).unwrap();
        let extra = root.join("monsters/extra.lisp");
        let bad = "; more\n(monster zz \"Zz\" \"Slime\" (hp 5) (speed 1) (nope))\n";
        std::fs::write(&extra, bad).unwrap();
        let found = diagnostics(&extra, bad, &HashMap::new());
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].range.start.line, 1, "{}", found[0].message);
        assert!(
            !found[0].message.contains("extra.lisp"),
            "{}",
            found[0].message
        );
        // Seen from the file including it, named.
        let found = diagnostics(&monsters, &src, &HashMap::new());
        assert!(
            found[0].message.starts_with("monsters/extra.lisp: "),
            "{found:?}"
        );
        // Fixed in the editor, not saved yet.
        let good = "(monster zz \"Zz\" \"Slime\" (hp 5) (speed 1))\n";
        let open = HashMap::from([(extra.clone(), good.to_owned())]);
        assert!(diagnostics(&monsters, &src, &open).is_empty());
        assert!(diagnostics(&extra, good, &open).is_empty());
        // What a monster's warned of, only in the file it's in.
        let slip =
            "\n(monster zz \"Zz\" \"Slime\" (hp 5) (speed 1)\n  (on turn (pass) (say \"Hm.\")))\n";
        let open = HashMap::from([(extra.clone(), slip.to_owned())]);
        assert!(diagnostics(&monsters, &src, &open).is_empty());
        let found = diagnostics(&extra, slip, &open);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].message.contains("never runs"), "{found:?}");
        assert_eq!(found[0].range.start.line, 2);
        // Ctrl+click on the name.
        let line = src.lines().count() - 1;
        let at = Position::new(line as u32, 12);
        let to = definition(&monsters, &src, at, &HashMap::new()).unwrap();
        assert_eq!(
            to.uri.to_file_path().unwrap(),
            extra.canonicalize().unwrap()
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// A test's errors land on its steps: a script command, a skill.
    #[test]
    fn test_errors_land_on_their_step() {
        let path = game("maps/meadow/guard.lisp");
        let src = "(on touch (say \"Hi\"))\n(test \"t\"\n  (interact)\n  (give no-such-thing))\n";
        let found = diagnostics(&path, src, &HashMap::new());
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].range.start.line, 3, "{}", found[0].message);
        let src = "(test \"t\"\n  (cast nope))\n";
        let found = diagnostics(&path, src, &HashMap::new());
        assert!(found[0].message.contains("no skill nope"), "{found:?}");
        assert_eq!(found[0].range.start.line, 1);
    }

    /// An error lands on its line, in the file it's in; an error in a data
    /// file shows in what's open too, named.
    /// A test file at the bottom of a script is checked as in it: the
    /// script's `(const …)` named in its tests.
    #[test]
    fn test_files_name_their_scripts_consts() {
        let path = game("maps/meadow/seller.test.lisp");
        let src = std::fs::read_to_string(&path).unwrap();
        assert!(src.contains("{leave}"), "no const used");
        let found = diagnostics(&path, &src, &HashMap::new());
        assert!(
            found.is_empty(),
            "{:?}",
            found.iter().map(|d| &d.message).collect::<Vec<_>>()
        );
        // What it says too, shared by scripts that each word it their way.
        let wrong = |src: &str| diagnostics(&path, src, &HashMap::new()).len();
        assert_eq!(wrong("(on touch (say \"{leave}\"))"), 0);
        assert_eq!(wrong("(on touch (say \"{nobody}\"))"), 1);
    }

    #[test]
    fn errors_land_on_their_line() {
        let path = game("maps/meadow/guard.lisp");
        let src = "(on touch\n  (say \"Hi\")\n  (give no-such-thing))\n";
        let found = diagnostics(&path, src, &HashMap::new());
        assert_eq!(found.len(), 1);
        // Just its word: "no-such-thing".
        let range = found[0].range;
        assert_eq!(
            (range.start.line, range.start.character, range.end.character),
            (2, 8, 21),
            "{}",
            found[0].message
        );
        // A form: its command.
        let found = diagnostics(&path, "(on touch\n  (dance))", &HashMap::new());
        let range = found[0].range;
        assert_eq!(
            (range.start.character, range.end.character),
            (2, 8),
            "{}",
            found[0].message
        );
        let broken = HashMap::from([(game("items.lisp"), "(item".to_owned())]);
        let found = diagnostics(&path, "(on touch (say \"Hi\"))", &broken);
        assert!(
            found[0].message.starts_with("items.lisp: "),
            "{}",
            found[0].message
        );
    }

    /// Items after `(give `, from the game's own data.
    #[test]
    fn completes_ids() {
        let path = game("maps/new.lisp");
        let src = "(on touch\n  (give ap";
        let found = completions(&path, src, Position::new(1, 10), &HashMap::new());
        let labels: Vec<&str> = found.iter().map(|c| c.label.as_str()).collect();
        assert!(
            labels.contains(&"apple") && labels.contains(&"spring-water"),
            "{labels:?}"
        );
        for (src, label) in [("(kind ", "key"), ("(get apple ", "price")] {
            let end = Position::new(0, src.len() as u32);
            let found = completions(&path, src, end, &HashMap::new());
            assert!(found.iter().any(|c| c.label == label), "{src}: {found:?}");
        }
        let found = completions(
            &path,
            "(on touch (set ",
            Position::new(0, 15),
            &HashMap::new(),
        );
        assert!(found.iter().any(|c| c.label == "guard-moved"));
        let found = completions(&path, "(on touch (", Position::new(0, 11), &HashMap::new());
        assert!(
            found
                .iter()
                .any(|c| c.label == "say" && c.documentation.is_some())
        );
    }

    /// What a hover tells, but for the picture in it.
    fn told(hover: Option<Hover>) -> String {
        let Some(HoverContents::Markup(m)) = hover.map(|h| h.contents) else {
            return String::new();
        };
        let parts = m.value.split("\n\n");
        let told: Vec<&str> = parts.filter(|part| !part.starts_with("![")).collect();
        told.join("\n\n")
    }

    #[test]
    fn hovers() {
        let path = game("maps/new.lisp");
        let shown = |src: &str, column| {
            let found = hover(&path, src, Position::new(0, column), &HashMap::new());
            told(found)
        };
        assert!(shown("(give apple)", 8).starts_with("**Apple** (item)"));
        assert!(shown("(fight villain kagemaru)", 18).contains("a boss"));
        assert!(shown("(skill fire)", 8).contains("Its runes say: fire"));
        assert!(shown("(say \"Hi\")", 2).starts_with("## `say`"));
        assert_eq!(shown("(say \"Hi\")", 6), "");
        // But as a picture.
        let pictured = |src: &str, column| {
            let found = hover(&path, src, Position::new(0, column), &HashMap::new());
            matches!(found.map(|h| h.contents), Some(HoverContents::Markup(said))
                if said.value.starts_with("![") && said.value.contains("data:image/png"))
        };
        assert!(pictured("(say \"Hi\")", 6) && !pictured("(give apple)", 8));
        // Who walks along, as it's chosen, over what the command does.
        assert!(pictured("(choose-party)", 3));
        assert!(shown("(choose-party)", 3).contains("`choose-party`"));
    }

    /// Over a monster, how at home it is called, by the same rule as the
    /// game's: by its id, anywhere, or its name where it's defined.
    #[test]
    fn hovers_over_monsters() {
        let shown = |src: &str, what: &str| {
            let at = position(src, src.find(what).unwrap() + 1);
            let found = hover(&game("monsters.lisp"), src, at, &HashMap::new());
            told(found)
        };
        let flam =
            "(monster flam \"Flam\" \"Flam\" (hp 10) (mp 4) (speed 5) (on turn (skill fire)))";
        let ends = "Called, by a new card to a full one: fire +20 to +35, ice -20 to -35";
        assert!(shown("(fight npc flam)", "flam").ends_with(ends));
        assert!(
            shown(flam, "Flam").ends_with(ends),
            "{}",
            shown(flam, "Flam")
        );
        let says = |word| shown(&format!("(fight npc {word})"), word);
        assert!(says("mimic").ends_with("Called: at home in nothing"));
        assert!(!says("kagemaru").contains("Called"));
    }

    /// Over what's said: the form of whoever says it, by the name before
    /// it, else by the NPC on the map; a word in it means nothing else.
    #[test]
    fn hovers_over_whoever_talks() {
        let shown = |file: &str, src: &str, what: &str| {
            let at = position(src, src.find(what).unwrap() + 1);
            let found = hover(&game(file), src, at, &HashMap::new());
            told(found)
        };
        let seller = "maps/meadow/seller.lisp";
        let src = "(on interact (say \"An apple?\" \"Rin: No.\") (ask \"Hm?\" (\"Yes\")))";
        let form = shown(seller, src, "apple");
        assert!(
            form.contains("**Seller**") && form.contains("Apples, apples."),
            "{form}"
        );
        assert!(shown(seller, src, "Rin: ").contains("**Talks**: Short."));
        assert!(shown(seller, src, "Hm?").contains("**Seller**"));
        assert_eq!(shown(seller, src, "Yes"), "");
        // Nobody wrote a form for the guard.
        let form = shown("maps/meadow/guard.lisp", src, "apple");
        assert!(!form.contains("**Seller**"), "{form}");
    }

    /// What's still to be written of who's who, a warning on the form.
    #[test]
    fn warns_of_forms_not_filled_in() {
        let src = "(cast rin \"Rin\" (talks \"Short.\"))\n(cast hana \"Hana\"\n  (nose \"?\"))\n";
        let found = diagnostics(&game("cast.lisp"), src, &HashMap::new());
        assert!(found[0].message.contains("no field nose"), "{found:?}");
        assert_eq!(found[0].range.start.line, 2);
        let found = diagnostics(&game("cast.lisp"), &src[..34], &HashMap::new());
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].severity, Some(DiagnosticSeverity::WARNING));
        assert!(found[0].message.contains("grew-up"), "{found:?}");
    }

    #[test]
    fn goes_to_definitions() {
        let path = game("maps/new.lisp");
        let found =
            definition(&path, "(give apple)", Position::new(0, 8), &HashMap::new()).unwrap();
        assert!(
            found.uri.path().ends_with("game/items.lisp"),
            "{}",
            found.uri
        );
    }

    /// A flag where it's set, and where a map reads it.
    #[test]
    fn finds_references() {
        let path = game("maps/new.lisp");
        let found = references(
            &path,
            "(set guard-moved)",
            Position::new(0, 8),
            &HashMap::new(),
        );
        let files: Vec<String> = found
            .iter()
            .map(|l| l.uri.path().rsplit('/').next().unwrap().to_owned())
            .collect();
        // In the guard's script, and the map's when and unless.
        let count = |name: &str| files.iter().filter(|f| *f == name).count();
        assert!(
            count("guard.lisp") >= 2 && count("meadow.tmx") == 2,
            "{files:?}"
        );
        assert!(references(&path, "(say \"x\")", Position::new(0, 2), &HashMap::new()).is_empty());
    }

    /// In a test file, `{name}` is the script's own: completed, shown and
    /// found where the script that includes it defines it.
    #[test]
    fn test_files_complete_their_scripts_consts() {
        let path = game("maps/meadow/seller.test.lisp");
        let src = "(test \"x\" (answer \"{le";
        let found = completions(&path, src, Position::new(0, 24), &HashMap::new());
        assert!(found.iter().any(|c| c.label == "leave"), "not completed");
        let src = "(test \"x\" (answer \"{leave}\"))";
        let shown = told(hover(&path, src, Position::new(0, 22), &HashMap::new()));
        assert_eq!(shown, "**Leave** (this script)");
        let found = definition(&path, src, Position::new(0, 22), &HashMap::new()).unwrap();
        assert!(
            found.uri.path().ends_with("meadow/seller.lisp"),
            "{}",
            found.uri
        );
    }

    /// "Extract const" in a test file: the const at the top of its script,
    /// `{id}` for the text there and in the tests; on a name, none.
    #[test]
    fn extracting_a_const() {
        let (script, tests) = (
            game("maps/meadow/seller.lisp"),
            game("maps/meadow/seller.test.lisp"),
        );
        let read = |path: &Path| std::fs::read_to_string(path).unwrap();
        // As if `leave` weren't one yet.
        let in_script = read(&script)
            .replace("(const leave \"Leave\")\n", "")
            .replace("{leave}", "Leave");
        let in_tests = read(&tests).replace("{leave}", "Leave");
        let uri = |path: &Path| Url::from_file_path(path.canonicalize().unwrap()).unwrap();
        let open = HashMap::from([
            (uri(&script), in_script.clone()),
            (uri(&tests), in_tests.clone()),
        ]);
        let at = position(&in_tests, in_tests.find("\"Leave\"").unwrap() + 2);
        let Some(CodeActionOrCommand::CodeAction(action)) =
            extract_const(&tests, &in_tests, at, &open)
        else {
            panic!("no action");
        };
        assert_eq!(action.title, "Extract const leave");
        let changes = action.edit.unwrap().changes.unwrap();
        let apply = |path: &Path, src: &str| {
            let mut edits = changes[&uri(path)].clone();
            edits.sort_by_key(|e| (e.range.start.line, e.range.start.character));
            let mut out = src.to_owned();
            for edit in edits.iter().rev() {
                let range = offset(&out, edit.range.start)..offset(&out, edit.range.end);
                out.replace_range(range, &edit.new_text);
            }
            out
        };
        // The new one after the others.
        let leave = "(const leave \"Leave\")\n";
        let wares = "(const wares \"Wares\")\n";
        let expected =
            (read(&script).replace(leave, "")).replace(wares, &format!("{wares}{leave}"));
        assert_eq!(apply(&script, &in_script), expected);
        assert_eq!(apply(&tests, &in_tests), read(&tests));
        let on_name = position(&in_tests, in_tests.find("apple)").unwrap());
        assert!(extract_const(&tests, &in_tests, on_name, &open).is_none());
    }

    /// `{rin}` in text: the name, from party.lisp.
    #[test]
    fn names_in_text() {
        let path = game("maps/new.lisp");
        let src = "(say \"Hey, {rin}!\")";
        let found = definition(&path, src, Position::new(0, 13), &HashMap::new()).unwrap();
        assert!(
            found.uri.path().ends_with("game/party.lisp"),
            "{}",
            found.uri
        );
        let shown = told(hover(&path, src, Position::new(0, 13), &HashMap::new()));
        assert_eq!(shown, "**Rin** (a character's name)");
        let found = completions(
            &path,
            "(say \"Hey, {r",
            Position::new(0, 13),
            &HashMap::new(),
        );
        assert!(found.iter().any(|c| c.label == "rin"));
        assert!(found.iter().any(|c| c.label == "icon"));
        assert!(found.iter().any(|c| c.label == "highlight"));
        // After that, what has a picture.
        let begun = "(say \"Eat {icon ap";
        let found = completions(&path, begun, Position::new(0, 18), &HashMap::new());
        let has = |label: &str| found.iter().any(|c| c.label == label);
        assert!(has("apple") && has("up") && !has("rin"));
        let found = references(&path, src, Position::new(0, 13), &HashMap::new());
        assert!(found.iter().any(|l| l.uri.path().ends_with("party.lisp")));
    }

    /// A flag read that nothing sets is an error, on it, unless it's allowed.
    #[test]
    fn flags_never_set() {
        let path = game("maps/new.lisp");
        let found = diagnostics(
            &path,
            "(on touch\n  (when met-rinn (say \"Hi\")))",
            &HashMap::new(),
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].severity, Some(DiagnosticSeverity::ERROR));
        let range = found[0].range;
        assert_eq!(
            (range.start.line, range.start.character, range.end.character),
            (1, 8, 16)
        );
        for flag in ["met-rin", "met-lord"] {
            let src = format!("(on touch (when {flag} (say \"Hi\")))");
            let found = diagnostics(&path, &src, &HashMap::new());
            assert!(found.is_empty(), "{found:?}");
        }
    }

    /// A text leaving a word alone in its last box is a warning, on it; one
    /// in an included file only there.
    #[test]
    fn warns_of_words_left_alone() {
        let path = game("maps/meadow/new.lisp");
        let long = "One two three four five six seven eight nine ten eleven";
        let src =
            format!("(const more \"twelve\")\n(on touch\n  (say \"Hi\" \"{long} {{more}}\"))");
        let found = diagnostics(&path, &src, &HashMap::new());
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].severity, Some(DiagnosticSeverity::WARNING));
        assert!(found[0].message.contains("\"eleven twelve\""), "{found:?}");
        let range = found[0].range;
        assert_eq!((range.start.line, range.start.character), (2, 12));
        assert_eq!(
            range.end.character as usize,
            12 + long.len() + "\" {more}\"".len()
        );
        let dir = std::env::temp_dir().join(format!("lsp-alone-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for file in DATA {
            std::fs::copy(game(file), dir.join(file)).unwrap();
        }
        std::fs::write(dir.join("a.lisp"), format!("(on touch (say \"{long}\"))")).unwrap();
        let src = "(include \"a.lisp\")";
        let found = diagnostics(&dir.join("b.lisp"), src, &HashMap::new());
        assert!(found.is_empty(), "{found:?}");
        let warnings = check(&dir.join("b.lisp"), src, &HashMap::new()).unwrap();
        assert!(
            warnings[0].to_string().starts_with("a.lisp: line 1:16: "),
            "{warnings:?}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Names only the maps and other scripts have: wrong ones the build
    /// stops at are errors, events nobody minds warnings.
    #[test]
    fn unknown_names_elsewhere() {
        let path = game("maps/meadow/guard.lisp");
        let found = |src: &str| -> Vec<(String, bool)> {
            (diagnostics(&path, src, &HashMap::new()).into_iter())
                .map(|d| (d.message, d.severity == Some(DiagnosticSeverity::ERROR)))
                .collect()
        };
        for (src, what, error) in [
            ("(warp meadw entrance)", "no map meadw", true),
            ("(warp meadow entrnce)", "meadow has no point entrnce", true),
            ("(warp spot:dock meadow entrnce)", "no point entrnce", true),
            ("(set spot:dock meadw entrance)", "no map meadw", true),
            ("(music \"No Such\")", "no music \"No Such\"", true),
            ("(lead gte)", "nothing on its map is called gte", true),
            ("(camera Gurd)", "nothing on its map is called Gurd", false),
            ("(ride Gurd)", "nothing on its map is called Gurd", false),
            ("(done nosuch)", "no favour nosuch", true),
            ("(trigger step-asde)", "nobody acts on step-asde", false),
        ] {
            let found = found(&format!("(on touch {src})"));
            assert_eq!(found.len(), 1, "{src}: {found:?}");
            assert!(found[0].0.contains(what), "{src}: {found:?}");
            assert_eq!(found[0].1, error, "{src}");
        }
        let never = found("(on event step-asde (hide))");
        assert!(never[0].0.contains("step-asde never happens"), "{never:?}");
        let fine = "(on touch (warp meadow entrance) ) (on event step-aside (lead gate) \
                    (camera Seller) (camera party) (ride Seller) (ride off) (music) (trigger step-aside))";
        assert_eq!(found(fine), []);
        // Triggered by the script it's for, the name at the end of a line.
        let own = "(on touch (trigger knocked))\n(on event knocked\n  (hide))\n";
        let open = HashMap::from([(path.clone(), own.to_owned())]);
        assert!(diagnostics(&path, own, &open).is_empty());
        // An event a shared script has from its objects' properties.
        let (map, seller) = (
            game("maps/meadow/meadow.tmx"),
            game("maps/meadow/seller.lisp"),
        );
        let object = "<property name=\"when\" value=\"guard-moved\"/>";
        let called = format!("<property name=\"called\" value=\"knock\"/>{object}");
        let open = HashMap::from([
            (
                map.clone(),
                std::fs::read_to_string(&map)
                    .unwrap()
                    .replace(object, &called),
            ),
            (seller, "(on event prop:called (hide))".to_owned()),
        ]);
        assert!(diagnostics(&path, "(on touch (trigger knock))", &open).is_empty());
        assert_eq!(
            diagnostics(&path, "(on touch (trigger nock))", &open).len(),
            1
        );
        // The nearest one there is.
        let uri = Url::from_file_path(&path).unwrap();
        let src = "(on touch (warp meadw entrance))";
        let wrong = diagnostics(&path, src, &HashMap::new());
        let fixes = fixes(&path, &uri, src, &wrong, &HashMap::new());
        assert!(
            matches!(&fixes[0], CodeActionOrCommand::CodeAction(a) if a.title == "Did you mean meadow?"),
            "{fixes:?}"
        );
    }

    /// `src` with the edits made that `edits` has for it.
    fn edited(src: &str, edits: &[TextEdit]) -> String {
        let mut out = src.to_owned();
        for edit in edits.iter().rev() {
            let (start, end) = (offset(src, edit.range.start), offset(src, edit.range.end));
            out.replace_range(start..end, &edit.new_text);
        }
        out
    }

    /// What the compiler warns of, put right by its quick fix.
    #[test]
    fn fixes_habits() {
        let path = game("maps/meadow/new.lisp");
        let uri = Url::from_file_path(&path).unwrap();
        for (title, src, fixed) in [
            (
                "Move (set a) down to (give apple)",
                "; Hers.\n(on interact\n  (unless a\n    (set a) ; once\n    (emote star)\n    (say \"Here.\")\n    (give apple)\n    (hide)))\n",
                "; Hers.\n(on interact\n  (unless a ; once\n    (emote star)\n    (say \"Here.\")\n    (set a)\n    (give apple)\n    (hide)))\n",
            ),
            (
                "Move (take apple) down to (give fish)",
                "(on interact\n  (when (has apple)\n    (take apple)\n    (done supper)\n    (say \"Yum!\")\n    (give fish)))\n",
                "(on interact\n  (when (has apple)\n    (say \"Yum!\")\n    (take apple)\n    (done supper)\n    (give fish)))\n",
            ),
            (
                "Move (set a) up to (give apple)",
                "(on interact\n  (unless a\n    (give apple)\n    (say \"Plant it.\")\n    (set a)))\n",
                "(on interact\n  (unless a\n    (give apple)\n    (set a)\n    (say \"Plant it.\")))\n",
            ),
            (
                "Delete what never runs",
                "(on interact\n  (say \"Hi\")\n  (end)\n  (say \"Ho\")\n  (hide))\n",
                "(on interact\n  (say \"Hi\")\n  (end))\n",
            ),
            (
                "Move \"No\" last",
                "(on interact\n  (ask \"Well?\"\n    (\"No\")\n    (\"Rest\" (sleep))))\n",
                "(on interact\n  (ask \"Well?\"\n    (\"Rest\" (sleep))\n    (\"No\")))\n",
            ),
            (
                "Add \"No\" last",
                "(on interact\n  (ask \"Well?\"\n    (\"Leave\" (warp meadow entrance))\n    (\"Rest\" (sleep))))\n",
                "(on interact\n  (ask \"Well?\"\n    (\"Leave\" (warp meadow entrance))\n    (\"Rest\" (sleep))\n    (\"No\")))\n",
            ),
            (
                "Let B close it",
                "(on interact\n  (ask \"\"\n    (\"Up\" (sleep))\n    (\"Down\" (sleep))\n    (\"Left\" (sleep))\n    (\"Right\" (sleep))))\n",
                "(on interact\n  (ask \"\"\n    (\"Up\" (sleep))\n    (\"Down\" (sleep))\n    (\"Left\" (sleep))\n    (\"Right\" (sleep))\n    (else)))\n",
            ),
            (
                "Put (say \"A bed behind the well.\") before",
                "(on interact\n  (ask \"A bed behind the well. Rest a while?\"\n    (\"Yes\" (sleep))\n    (\"Later\")\n    (\"No\")))\n",
                "(on interact\n  (say \"A bed behind the well.\")\n  (ask \"Rest a while?\"\n    (\"Yes\" (sleep))\n    (\"Later\")\n    (\"No\")))\n",
            ),
            (
                "Put (say \"What next?\") before",
                "(on interact\n  (if a\n    (ask \"What next?\"\n      (\"Up\")\n      (\"Down\")\n      (\"Left\")\n      (\"Right\"))\n    (hide)))\n",
                "(on interact\n  (if a\n    (do (say \"What next?\")\n      (ask \"\"\n        (\"Up\")\n        (\"Down\")\n        (\"Left\")\n        (\"Right\")))\n    (hide)))\n",
            ),
            (
                "Add a (break) to \"No\"",
                "(on interact\n  (loop\n    (ask \"Well?\"\n      (\"Hum\" (notes))\n      (\"No\"))))\n",
                "(on interact\n  (loop\n    (ask \"Well?\"\n      (\"Hum\" (notes))\n      (\"No\" (break)))))\n",
            ),
            (
                "Write \"To {rin}, or the sea?\"",
                "(on interact (say \"To {rin},or the the  sea?\"))\n",
                "(on interact (say \"To {rin}, or the sea?\"))\n",
            ),
            (
                "Add (fade in) at the end",
                "(on interact\n  (fade out)\n  (heal))\n",
                "(on interact\n  (fade out)\n  (heal)\n  (fade in))\n",
            ),
            (
                "Write only (say \"Hi\")",
                "(on interact (one-of (say \"Hi\")))\n",
                "(on interact (say \"Hi\"))\n",
            ),
            (
                "Delete it",
                "(on interact\n  (say \"Hi\")\n  (when met-rin))\n",
                "(on interact\n  (say \"Hi\"))\n",
            ),
            (
                "Only if there's enough: (when (has apple 2) …)",
                "(on interact\n  (say \"Two!\")\n  (take apple 2)\n  (give fish))\n",
                "(on interact\n  (say \"Two!\")\n  (when (has apple 2)\n    (take apple 2)\n    (give fish)))\n",
            ),
            (
                "Only if there's enough: (when (>= (money) 5) …)",
                "(on interact\n  (if met-rin\n    (take-money 5)\n    (hide)))\n",
                "(on interact\n  (if met-rin\n    (when (>= (money) 5)\n      (take-money 5))\n    (hide)))\n",
            ),
            (
                "Only with the Cards: (when (has card-case) …)",
                "(on interact\n  (unless a\n    (emote star)\n    (set a)\n    (give rin-card)))\n",
                "(on interact\n  (unless a\n    (emote star)\n    (when (has card-case)\n      (set a)\n      (give rin-card))))\n",
            ),
            (
                "Add a (wait 30)",
                "(on start\n  (loop\n    (face left)\n    (face right)))\n",
                "(on start\n  (loop\n    (face left)\n    (face right)\n    (wait 30)))\n",
            ),
            (
                "Delete it",
                "(const yes \"Yes\")\n\n(on interact\n  (hide))\n",
                "(on interact\n  (hide))\n",
            ),
        ] {
            let found = diagnostics(&path, src, &HashMap::new());
            let offered = fixes(&path, &uri, src, &found, &HashMap::new());
            let Some(CodeActionOrCommand::CodeAction(action)) = offered.first() else {
                panic!("{title}: nothing for {found:?}");
            };
            assert_eq!(action.title, title);
            let changes = action.edit.as_ref().unwrap().changes.as_ref().unwrap();
            let after = edited(src, &changes[&uri]);
            assert_eq!(after, fixed, "{title}");
            let left = diagnostics(&path, &after, &HashMap::new());
            assert!(left.iter().all(|d| d.code.is_none()), "{title}: {left:?}");
        }
        // Or in a (once …), whole.
        let src = "(on interact\n  (unless met-rin\n    (set met-rin)\n    (say \"Here.\")\n    (give apple)))\n";
        let found = diagnostics(&path, src, &HashMap::new());
        let offered = fixes(&path, &uri, src, &found, &HashMap::new());
        let Some(CodeActionOrCommand::CodeAction(action)) = offered.get(1) else {
            panic!("nothing for {found:?}");
        };
        let changes = action.edit.as_ref().unwrap().changes.as_ref().unwrap();
        let after = edited(src, &changes[&uri]);
        assert_eq!(
            after,
            "(on interact\n  (once met-rin\n    (say \"Here.\")\n    (give apple)))\n"
        );
        assert!(diagnostics(&path, &after, &HashMap::new()).is_empty());
    }

    /// Hiding at the start becomes the object's property, in its map.
    #[test]
    fn moves_hiding_to_the_map() {
        let root = std::env::temp_dir().join(format!("lsp-hides-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        for file in DATA {
            std::fs::copy(game(file), root.join(file)).unwrap();
        }
        let map = |more: &str| {
            format!(
                "<map>\n  <object id=\"1\" name=\"a\" x=\"1\">\n   <properties>\n    <property name=\"script\" \
                 type=\"file\" value=\"door.lisp\"/>\n{more}   </properties>\n  </object>\n  <object \
                 id=\"2\" name=\"b\"/>\n</map>\n"
            )
        };
        std::fs::write(root.join("cave.tmx"), map("")).unwrap();
        let door = root.join("door.lisp");
        let src =
            "; A door.\n(on start\n  (when open (hide)))\n\n(on touch\n  (set open)\n  (hide))\n";
        std::fs::write(&door, src).unwrap();
        let uri = Url::from_file_path(&door).unwrap();
        let offered = |src: &str| {
            let found = diagnostics(&door, src, &HashMap::new());
            fixes(&door, &uri, src, &found, &HashMap::new())
        };
        let found = offered(src);
        let Some(CodeActionOrCommand::CodeAction(action)) = found.first() else {
            panic!("nothing");
        };
        assert_eq!(action.title, "Give the object unless open instead");
        let changes = action.edit.as_ref().unwrap().changes.as_ref().unwrap();
        assert_eq!(
            edited(src, &changes[&uri]),
            "; A door.\n\n(on touch\n  (set open)\n  (hide))\n"
        );
        let cave = Url::from_file_path(root.join("cave.tmx")).unwrap();
        assert_eq!(
            edited(&map(""), &changes[&cave]),
            map("    <property name=\"unless\" value=\"open\"/>\n")
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// An unknown item and a flag never set: the nearest real ones.
    #[test]
    fn suggests_fixes() {
        let path = game("maps/new.lisp");
        let uri = Url::from_file_path(&path).unwrap();
        let titles = |src: &str| {
            let found = diagnostics(&path, src, &HashMap::new());
            let fixes = fixes(&path, &uri, src, &found, &HashMap::new());
            let titles: Vec<String> = (fixes.into_iter())
                .filter_map(|f| match f {
                    CodeActionOrCommand::CodeAction(a) => Some(a.title),
                    _ => None,
                })
                .collect();
            titles
        };
        assert!(titles("(on touch (give aple))").contains(&"Did you mean apple?".to_owned()));
        assert!(
            titles("(on touch (when guard-move (say \"a\")))")
                .contains(&"Did you mean guard-moved?".to_owned())
        );
        assert!(titles("(on touch (sya \"a\"))").contains(&"Did you mean say?".to_owned()));
    }

    #[test]
    fn helps_with_signatures() {
        let help = signature("(on touch (fight villain ", Position::new(0, 25)).unwrap();
        assert_eq!(help.signatures[0].label, "(fight npc monster)");
        assert_eq!(help.active_parameter, Some(1));
        assert!(signature("(on touch (twirl ", Position::new(0, 17)).is_none());
    }

    #[test]
    fn outlines() {
        let names =
            |symbols: &[DocumentSymbol]| symbols.iter().map(|s| s.name.clone()).collect::<Vec<_>>();
        let found = outline_of(
            "(on start (hide))\n(on cast fire (say \"a\"))\n(on event chase (run right 3))\n",
        );
        assert_eq!(
            names(&found),
            ["on start", "on cast fire", "on event chase"]
        );
        assert_eq!(found[1].range.start.line, 1);
        // Down to every command.
        let found = outline_of("(on touch\n  (when talked (say \"a ) b\") ; (\n  (heal 3)))\n");
        let when = &found[0].children.as_deref().unwrap()[0];
        assert_eq!(
            (when.name.as_str(), when.detail.as_deref()),
            ("when", Some("talked"))
        );
        assert_eq!(when.range.end, Position::new(2, 11));
        let inside: Vec<_> = when
            .children
            .iter()
            .flatten()
            .map(|s| (s.name.as_str(), s.detail.as_deref()))
            .collect();
        assert_eq!(inside, [("say", Some("\"a ) b\"")), ("heal", Some("3"))]);
        // A question's answers by their text; a branch's condition apart.
        let src = "(on interact (ask \"Go?\" (\"Yes\" (when (has key) (say \"Ok\"))) (\"No\")))";
        let found = outline_of(src);
        let ask = &found[0].children.as_deref().unwrap()[0];
        assert_eq!(ask.kind, SymbolKind::ENUM);
        let answers = ask.children.as_deref().unwrap();
        assert_eq!(names(answers), ["\"Yes\"", "\"No\""]);
        let when = &answers[0].children.as_deref().unwrap()[0];
        let kinds: Vec<_> = when
            .children
            .iter()
            .flatten()
            .map(|s| (s.name.as_str(), s.kind))
            .collect();
        assert_eq!(
            kinds,
            [("has", SymbolKind::BOOLEAN), ("say", SymbolKind::STRING)]
        );
        assert_eq!(when.kind, SymbolKind::OPERATOR);
        // A const's text after its name, cut short.
        let data = complete::Data {
            consts: vec![("town".into(), "Ashby".into())],
            ..complete::Data::default()
        };
        let src = "(const hi \"Welcome, welcome, welcome to here\")\n(on talk (say \"{hi} {town}! {rin}\"))";
        let hints: Vec<(u32, u32, String)> = (inlay_hints(src, &data).into_iter())
            .map(|h| match h.label {
                InlayHintLabel::String(s) => (h.position.line, h.position.character, s),
                _ => unreachable!(),
            })
            .collect();
        assert_eq!(
            hints,
            [
                (1, 19, "Welcome, welcome, welcom…".into()),
                (1, 26, "Ashby".into())
            ]
        );
        // A pick's branches by their items.
        let src =
            "(on interact (pick-item \"What?\" (apple (say \"a\")) ((rice fish) (heal 1)) (else)))";
        let found = outline_of(src);
        let pick = &found[0].children.as_deref().unwrap()[0];
        assert_eq!(pick.kind, SymbolKind::ENUM);
        let picks = pick.children.as_deref().unwrap();
        assert_eq!(names(picks), ["apple", "rice + fish", "else"]);
        assert_eq!(picks[0].kind, SymbolKind::ENUM_MEMBER);
        assert_eq!(names(picks[1].children.as_deref().unwrap()), ["heal"]);
        // A test by its name, its steps in it.
        let found = outline_of("(test \"walks\" (walk-to orb) (interact))");
        let test = &found[0];
        assert_eq!(
            (test.name.as_str(), names(test.children.as_deref().unwrap())),
            ("walks", vec!["walk-to".to_owned(), "interact".to_owned()])
        );
        assert_eq!(test.kind, SymbolKind::PROPERTY);
        // Run Test and Play over it.
        let lenses = lenses(
            Path::new("/game/maps/orb.lisp"),
            "(test \"walks\" (interact))",
        );
        let commands = lenses.iter().map(|lens| lens.command.as_ref().unwrap());
        for (command, runs) in commands.zip(["gameScript.runTest", "gameScript.playTest"]) {
            assert_eq!(command.command, runs);
            assert_eq!(
                command.arguments.as_deref(),
                Some(&["/game/maps/orb.lisp".into(), "walks".into()][..])
            );
        }
        assert_eq!(lenses.len(), 2);
        let monsters = std::fs::read_to_string(game("monsters.lisp")).unwrap();
        let found = outline_of(&monsters);
        let kagemaru = found.iter().find(|s| s.name == "kagemaru").unwrap();
        assert_eq!(kagemaru.detail.as_deref(), Some("monster \"Kagemaru\""));
        let inside = names(kagemaru.children.as_deref().unwrap_or_default());
        assert!(
            inside.contains(&"on turn".to_owned()) && inside.contains(&"on dead".to_owned()),
            "{inside:?}"
        );
    }

    #[test]
    fn formats() {
        assert_eq!(format("(on touch (say \"Hi\"))\n"), None);
        let edits = format("(on touch\n(say \"Hi\"))").unwrap();
        assert_eq!(
            edits[0].new_text,
            script::format("(on touch\n(say \"Hi\"))") + "\n"
        );
    }
}
