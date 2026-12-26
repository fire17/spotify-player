//! Versioned interface for native shells, desktop sidecars and non-Rust clients.
use crate::{
    history::{self, Listen, Summary},
    library::{self, Plan, Rules, Selection, SyncMode, Track},
    playback::{Seek, Snapshot},
};
use serde::{Deserialize, Serialize};
use std::io::{self, BufRead, Write};

pub const VERSION: u8 = 1;
pub const MAX_FRAME: usize = 32 * 1024 * 1024;

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub version: u8,
    pub id: u32,
    pub command: Command,
}

#[derive(Deserialize, Debug)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Project {
        state: Snapshot,
        elapsed_ms: u64,
    },
    Seek {
        state: Snapshot,
        target: Seek,
    },
    Select {
        tracks: Vec<Track>,
        #[serde(default)]
        rules: Rules,
    },
    Preview {
        before: Vec<String>,
        desired: Vec<String>,
        mode: SyncMode,
    },
    Csv {
        tracks: Vec<Track>,
    },
    History {
        events: Vec<Listen>,
    },
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "snake_case", tag = "type", content = "value")]
pub enum Output {
    Position(Option<u64>),
    SeekTarget(u64),
    Selection(Selection),
    Plan(Plan),
    Csv(String),
    History(Summary),
}

impl Command {
    pub fn run(self) -> Result<Output, &'static str> {
        Ok(match self {
            Self::Project { state, elapsed_ms } => Output::Position(state.position_at(elapsed_ms)),
            Self::Seek { state, target } => Output::SeekTarget(state.seek(target)?),
            Self::Select { tracks, rules } => Output::Selection(library::select(&tracks, &rules)?),
            Self::Preview {
                before,
                desired,
                mode,
            } => Output::Plan(library::preview(&before, &desired, mode)?),
            Self::Csv { tracks } => Output::Csv(library::csv(&tracks)),
            Self::History { events } => Output::History(history::summarize(events)?),
        })
    }
}

#[derive(Serialize, Debug)]
pub struct Response {
    pub version: u8,
    pub id: Option<u32>,
    #[serde(flatten)]
    pub result: Outcome,
}
#[derive(Serialize, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Ok(Output),
    Error(&'static str),
}

#[must_use]
pub fn handle(frame: &[u8]) -> Response {
    let failure = |code| Response {
        version: VERSION,
        id: None,
        result: Outcome::Error(code),
    };
    if frame.len() > MAX_FRAME {
        return failure("frame_too_large");
    }
    let Ok(request) = serde_json::from_slice::<Request>(frame) else {
        return failure("invalid_request");
    };
    let result = if request.version == VERSION {
        request
            .command
            .run()
            .map_or_else(Outcome::Error, Outcome::Ok)
    } else {
        Outcome::Error("unsupported_version")
    };
    Response {
        version: VERSION,
        id: Some(request.id),
        result,
    }
}

/// One response per newline. Consume oversize frames through their delimiter so
/// that a later, independent request on the same connection is still usable.
pub fn serve(mut input: impl BufRead, mut output: impl Write) -> io::Result<()> {
    let mut frame = Vec::new();
    loop {
        let buf = input.fill_buf()?;
        let eof = buf.is_empty();
        if eof && frame.is_empty() {
            break;
        }
        let end = buf.iter().position(|&b| b == b'\n');
        let used = end.unwrap_or(buf.len());
        let keep = used.min((MAX_FRAME + 1).saturating_sub(frame.len()));
        frame.extend_from_slice(&buf[..keep]);
        input.consume(used + usize::from(end.is_some()));
        if end.is_some() || eof {
            serde_json::to_writer(&mut output, &handle(&frame))?;
            output.write_all(b"\n")?;
            output.flush()?;
            frame.clear();
        }
    }
    Ok(())
}
