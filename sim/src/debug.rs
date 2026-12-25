//! `--debug`: an editor's debugger, over the Debug Adapter Protocol on
//! standard input and output, for the scripts: breakpoints, a line at a
//! time, and the flags, the bag and the gold. Only in dev builds.
//!
//! All scripts are one thread to it. Its stack is the line it's stopped
//! before, whose it is by its name, then what others are in the middle of,
//! then the map.

use std::{
    io::{BufReader, BufWriter, Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, TryRecvError, channel},
    },
    thread,
};

use dap::{
    base_message::Sendable,
    errors::ServerError,
    events::{Event, OutputEventBody, StoppedEventBody},
    requests::{Command, Request},
    responses::{
        ContinueResponse, EvaluateResponse, ResponseBody, ScopesResponse, SetBreakpointsResponse,
        StackTraceResponse, ThreadsResponse, VariablesResponse,
    },
    server::{Server, ServerOutput},
    types::{
        Breakpoint, Capabilities, OutputEventCategory, Scope, Source, SourceBreakpoint, StackFrame,
        StoppedEventReason, Thread, Variable,
    },
};
use game::{
    Game,
    trace::{Line, Ran},
};

use crate::watch::Watch;

/// The one thread there is.
const SCRIPTS: i64 = 1;
/// What there is to look at, each under its number.
const GAME: i64 = 1;
const FLAGS: i64 = 2;
const BAG: i64 = 3;

/// The folder scripts' files are named from.
fn game_dir() -> PathBuf {
    let sim = Path::new(env!("CARGO_MANIFEST_DIR"));
    sim.parent().unwrap_or(sim).join("game")
}

type Output = Box<dyn Write + Send>;

pub struct Debugger {
    requests: Receiver<Request>,
    output: Arc<Mutex<ServerOutput<Output>>>,
    /// The editor's still setting its breakpoints, or it asked to wait.
    paused: bool,
    /// It last asked for the next line, not for the next breakpoint.
    stepping: bool,
}

impl Debugger {
    /// For the editor at the other end of `input` and `output`.
    pub fn new(input: impl Read + Send + 'static, output: Output) -> Self {
        let mut server = Server::new(BufReader::new(input), BufWriter::new(output));
        let output = server.output.clone();
        let (sender, requests) = channel();
        // Waits for requests, till there's no one left to ask or to answer.
        thread::spawn(move || {
            loop {
                let request = match server.poll_request() {
                    Ok(Some(request)) => request,
                    // One it doesn't know: nothing we said we could do.
                    Err(ServerError::ParseError(e)) => {
                        eprintln!("debugger: {e}");
                        continue;
                    }
                    _ => return,
                };
                if sender.send(request).is_err() {
                    return;
                }
            }
        });
        Self {
            requests,
            output,
            paused: true,
            stepping: false,
        }
    }

    fn send(&self, message: Sendable) {
        // The editor's gone if it can't be told.
        let _ = self.output.lock().unwrap().send(message);
    }

    /// Prints `text` in the editor's console, and where it's from.
    fn print(&self, text: &str, from: Option<&Line>, category: OutputEventCategory) {
        self.send(Sendable::Event(Event::Output(OutputEventBody {
            category: Some(category),
            output: format!("{text}\n"),
            source: from.and_then(source),
            line: from.map(|line| line.line.into()),
            column: from.map(|line| line.column.into()),
            ..Default::default()
        })));
    }

    fn say_stopped(&self, reason: StoppedEventReason) {
        self.send(Sendable::Event(Event::Stopped(StoppedEventBody {
            reason,
            description: None,
            thread_id: Some(SCRIPTS),
            preserve_focus_hint: None,
            text: None,
            all_threads_stopped: Some(true),
            hit_breakpoint_ids: None,
        })));
    }

    fn go_on(&mut self, game: &mut Game, step: bool) {
        (self.paused, self.stepping) = (false, step);
        game.go_on(step);
    }

    fn answer(&mut self, game: &mut Game, request: Request) {
        let body = match &request.command {
            Command::Initialize(_) => ResponseBody::Initialize(Capabilities {
                supports_configuration_done_request: Some(true),
                supports_evaluate_for_hovers: Some(true),
                ..Default::default()
            }),
            Command::Launch(_) => ResponseBody::Launch,
            Command::ConfigurationDone => ResponseBody::ConfigurationDone,
            Command::SetExceptionBreakpoints(_) => {
                ResponseBody::SetExceptionBreakpoints(Default::default())
            }
            Command::SetBreakpoints(asked) => {
                let wanted = asked.breakpoints.as_deref().unwrap_or_default();
                let path = asked.source.path.as_deref().unwrap_or_default();
                ResponseBody::SetBreakpoints(SetBreakpointsResponse {
                    breakpoints: set_breakpoints(game, path, wanted),
                })
            }
            Command::Threads => ResponseBody::Threads(ThreadsResponse {
                threads: vec![Thread {
                    id: SCRIPTS,
                    name: "Scripts".into(),
                }],
            }),
            Command::StackTrace(_) => ResponseBody::StackTrace(StackTraceResponse {
                stack_frames: frames(game),
                total_frames: None,
            }),
            Command::Scopes(_) => ResponseBody::Scopes(ScopesResponse {
                scopes: [("Game", GAME), ("Flags set", FLAGS), ("Bag", BAG)]
                    .map(|(name, variables_reference)| Scope {
                        name: name.into(),
                        variables_reference,
                        ..Default::default()
                    })
                    .into(),
            }),
            Command::Variables(of) => ResponseBody::Variables(VariablesResponse {
                variables: variables(game, of.variables_reference),
            }),
            Command::Evaluate(asked) => match value(game, asked.expression.trim()) {
                Some(result) => ResponseBody::Evaluate(EvaluateResponse {
                    result,
                    ..Default::default()
                }),
                None => {
                    let unknown = "not a flag, an item, gold or map";
                    return self.send(Sendable::Response(request.error(unknown)));
                }
            },
            Command::Pause(_) => ResponseBody::Pause,
            Command::Continue(_) => ResponseBody::Continue(ContinueResponse {
                all_threads_continued: Some(true),
            }),
            Command::Next(_) => ResponseBody::Next,
            Command::StepIn(_) => ResponseBody::StepIn,
            Command::StepOut(_) => ResponseBody::StepOut,
            Command::Disconnect(_) => ResponseBody::Disconnect,
            _ => return self.send(Sendable::Response(request.error("not supported"))),
        };
        // Answered first, then done: what's done has news of its own.
        let command = request.command.clone();
        self.send(Sendable::Response(request.success(body)));
        match command {
            // Now it may set its breakpoints; till then the game waits.
            Command::Initialize(_) => self.send(Sendable::Event(Event::Initialized)),
            Command::ConfigurationDone | Command::Continue(_) => self.go_on(game, false),
            Command::Next(_) | Command::StepIn(_) | Command::StepOut(_) => self.go_on(game, true),
            Command::Pause(_) => {
                self.paused = true;
                self.say_stopped(StoppedEventReason::Pause);
            }
            Command::Disconnect(_) => std::process::exit(0),
            _ => {}
        }
    }
}

impl Watch for Debugger {
    fn listen(&mut self, game: &mut Game) {
        loop {
            match self.requests.try_recv() {
                Ok(request) => self.answer(game, request),
                Err(TryRecvError::Empty) => return,
                // The editor's gone.
                Err(TryRecvError::Disconnected) => std::process::exit(0),
            }
        }
    }

    fn holds(&self, game: &Game) -> bool {
        self.paused || game.stopped().is_some()
    }

    fn show(&mut self, game: &mut Game) {
        let stopped = game.stopped();
        for Ran { who, line } in game.take_ran().into_iter().chain(stopped) {
            let text = format!("{who}: {}", line.text);
            self.print(&text, Some(line), OutputEventCategory::Stdout);
        }
        if stopped.is_some() {
            self.say_stopped(match self.stepping {
                true => StoppedEventReason::Step,
                false => StoppedEventReason::Breakpoint,
            });
        }
    }

    fn tell(&mut self, text: &str) {
        self.print(text, None, OutputEventCategory::Stderr);
    }
}

/// The window's closed: the editor's told it's over.
impl Drop for Debugger {
    fn drop(&mut self) {
        self.send(Sendable::Event(Event::Terminated(None)));
    }
}

/// Puts the breakpoints `wanted` in the file at `path`, in place of those
/// there; which of them there are, and on which lines.
fn set_breakpoints(game: &mut Game, path: &str, wanted: &[SourceBreakpoint]) -> Vec<Breakpoint> {
    let full = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_owned());
    let (path, root) = (full(Path::new(path)), full(&game_dir()));
    let file = path.strip_prefix(root).unwrap_or(&path);
    let file = file.to_string_lossy().replace('\\', "/");
    game.clear_breakpoints(&file);
    (wanted.iter())
        .map(|wanted| {
            let line = u16::try_from(wanted.line).unwrap_or(u16::MAX);
            let put = game.add_breakpoint(&file, line);
            Breakpoint {
                verified: put.is_some(),
                line: put.map(|line| line.line.into()),
                message: (put.is_none()).then(|| "no NPC does anything here".into()),
                ..Default::default()
            }
        })
        .collect()
}

/// The file `line` is in, unless that's a map's.
fn source(line: &Line) -> Option<Source> {
    let path = game_dir().join(line.file);
    path.is_file().then(|| Source {
        name: Some(path.file_name().unwrap().to_string_lossy().into()),
        path: Some(path.to_string_lossy().into()),
        ..Default::default()
    })
}

/// What it's in the middle of: the line stopped before, those the others
/// are at, and the map.
fn frames(game: &Game) -> Vec<StackFrame> {
    let stopped = game.stopped();
    let others = game.acting().filter(|ran| Some(*ran) != stopped);
    let lines = stopped.into_iter().chain(others).map(|Ran { who, line }| {
        (
            format!("{who}: {}", line.text),
            source(line),
            line.line.into(),
            line.column.into(),
        )
    });
    (lines.chain([(game.map_id().into(), None, 0, 0)]))
        .zip(1..)
        .map(|((name, source, line, column), id)| StackFrame {
            id,
            name,
            source,
            line,
            column,
            ..Default::default()
        })
        .collect()
}

/// What's in the scope `of`.
fn variables(game: &Game, of: i64) -> Vec<Variable> {
    let named = |name: &str, value: String| Variable {
        name: name.into(),
        value,
        evaluate_name: Some(name.into()),
        ..Default::default()
    };
    match of {
        GAME => (["gold", "map"].into_iter())
            .filter_map(|name| Some(named(name, value(game, name)?)))
            .collect(),
        FLAGS => (game.flags())
            .filter(|&(_, set)| set)
            .map(|(name, set)| named(name, set.to_string()))
            .collect(),
        BAG => (game.bag())
            .filter(|&(_, count)| count > 0)
            .map(|(name, count)| named(name, count.to_string()))
            .collect(),
        _ => Vec::new(),
    }
}

/// What `name` is now: a flag, an item, how many there are of it, `gold` or
/// `map`.
fn value(game: &Game, name: &str) -> Option<String> {
    let flag = || game.flags().find(|&(flag, _)| flag == name);
    let item = || game.bag().find(|&(item, _)| item == name);
    match name {
        "gold" => Some(game.gold().to_string()),
        "map" => Some(game.map_id().into()),
        _ => (flag().map(|(_, set)| set.to_string()))
            .or_else(|| item().map(|(_, count)| count.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use std::{io::pipe, sync::mpsc::Sender};

    use dap::requests::Command;
    use serde_json::{Value, json};

    use super::*;

    /// Keeps what's written, a message at a time.
    struct Kept(Sender<Value>);

    impl Write for Kept {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            let text = str::from_utf8(bytes).unwrap();
            let body = text.split_once("\r\n\r\n").unwrap().1;
            self.0.send(serde_json::from_str(body).unwrap()).unwrap();
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// An editor's session: it says hello, sets a breakpoint where a script
    /// does something and one where none is, starts the game, looks around
    /// and pauses it.
    #[test]
    fn a_session() {
        let mut game = Game::boot([&[]; game::SLOTS]);
        game.trace("");
        let (input, _editor) = pipe().unwrap();
        let (sender, said) = channel();
        let mut debugger = Debugger::new(input, Box::new(Kept(sender)));
        let mut ask = |game: &mut Game, command: Value| {
            let command: Command = serde_json::from_value(command).unwrap();
            debugger.answer(game, Request { seq: 1, command });
            (said.try_iter().collect::<Vec<_>>(), debugger.holds(game))
        };
        let hello = json!({"command": "initialize", "arguments": {"adapterID": "gameScript"}});
        let (said, _) = ask(&mut game, hello);
        assert_eq!(said[0]["body"]["supportsConfigurationDoneRequest"], true);
        assert_eq!(said[1]["event"], "initialized");

        let runs = |file: &PathBuf| {
            let name = file.strip_prefix(game_dir()).unwrap().to_string_lossy();
            game.add_breakpoint(&name, 1).is_some()
        };
        let script = std::fs::read_dir(game_dir().join("maps/village"))
            .unwrap()
            .map(|file| file.unwrap().path())
            .find(runs)
            .expect("a script someone in the village runs");
        let breakpoints = json!({"command": "setBreakpoints", "arguments": {
            "source": {"path": script},
            "breakpoints": [{"line": 1}, {"line": 9999}],
        }});
        let (said, waits) = ask(&mut game, breakpoints);
        let put = &said[0]["body"]["breakpoints"];
        assert_eq!(
            (&put[0]["verified"], &put[1]["verified"]),
            (&json!(true), &json!(false))
        );
        assert!(put[0]["line"].as_i64() >= Some(1));
        assert!(waits);

        let (_, waits) = ask(&mut game, json!({"command": "configurationDone"}));
        assert!(!waits);
        let pause = json!({"command": "pause", "arguments": {"threadId": SCRIPTS}});
        let (said, waits) = ask(&mut game, pause);
        assert_eq!(said[1]["body"]["reason"], "pause");
        assert!(waits);
        let stack = json!({"command": "stackTrace", "arguments": {"threadId": SCRIPTS}});
        let (said, _) = ask(&mut game, stack);
        assert_eq!(said[0]["body"]["stackFrames"][0]["name"], game.map_id());
        let gold = json!({"command": "evaluate", "arguments": {"expression": "gold"}});
        let (said, _) = ask(&mut game, gold);
        assert_eq!(said[0]["body"]["result"], game.gold().to_string());
        let step = json!({"command": "next", "arguments": {"threadId": SCRIPTS}});
        assert!(!ask(&mut game, step).1);
    }
}
