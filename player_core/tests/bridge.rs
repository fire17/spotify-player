use serde_json::{json, Value};
use spotify_player_core::protocol::{serve, MAX_FRAME};
use std::{
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
};

#[test]
fn oversize_frame_is_rejected_then_input_resynchronizes() {
    let mut data = vec![b'x'; MAX_FRAME + 1];
    data.extend_from_slice(
        b"\n{\"version\":1,\"id\":12,\"command\":{\"op\":\"history\",\"events\":[]}}\n",
    );
    let mut out = Vec::new();
    serve(BufReader::with_capacity(127, &data[..]), &mut out).unwrap();
    let lines: Vec<Value> = String::from_utf8(out)
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["error"], "frame_too_large");
    assert_eq!(lines[1]["ok"]["value"]["ms_played"], 0);
}

#[test]
fn actual_process_flushes_each_request_including_unicode_and_errors() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_spotify-player-bridge"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let track = json!({"uri":"spotify:track:0000000000000000000001","title":"☀\nשיר","artists":["Demo"],"album":null,"duration_ms":50,"explicit":false});
    let requests = [
        json!({"op":"select","tracks":[track,track],"rules":{"deduplicate":true}}),
        json!({"op":"preview","before":[],"desired":[track["uri"]],"mode":"archive"}),
        json!({"op":"csv","tracks":[track]}),
        json!({"op":"history","events":[{"spotify_track_uri":track["uri"],"ms_played":25,"unexpected":"discard me"}]}),
        json!({"op":"csv","tracks":[],"apply":true}),
    ];
    for (id, command) in requests.into_iter().enumerate() {
        writeln!(input, "{}", json!({"version":1,"id":id,"command":command})).unwrap();
        let mut line = String::new();
        output.read_line(&mut line).unwrap();
        let response: Value = serde_json::from_str(&line).unwrap();
        if id < 4 {
            assert_eq!(response["id"], id);
        }
        assert_eq!(response["version"], 1);
        let value = &response["ok"]["value"];
        match id {
            0 => assert_eq!(value["duplicate_indices"], json!([1])),
            1 => assert_eq!(value["after"], json!([track["uri"]])),
            2 => assert!(value.as_str().unwrap().contains("☀\nשיר")),
            3 => {
                assert_eq!(value["ms_played"], 25);
                assert!(!line.contains("discard me"));
            }
            _ => assert_eq!(response["error"], "invalid_request"),
        }
    }
    drop(input);
    assert!(child.wait().unwrap().success());
}
