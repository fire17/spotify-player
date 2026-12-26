// Import player_bindings/include/spotify_player.h in the bridging header.
// Keep the request and the copy on one thread, away from the UI render loop.
enum CoreError: Error { case invalidLength, missingReply }

func callPlayerCore(_ json: String) throws -> String {
    let bytes = Array(json.utf8)
    defer { spotify_player_v1_clear() }
    guard let input = spotify_player_v1_prepare(bytes.count) else {
        throw CoreError.invalidLength
    }
    bytes.withUnsafeBufferPointer { source in
        if let base = source.baseAddress {
            input.update(from: base, count: source.count)
        }
    }
    let count = spotify_player_v1_run()
    guard count > 0, let output = spotify_player_v1_output() else {
        throw CoreError.missingReply
    }
    return String(decoding: UnsafeBufferPointer(start: output, count: count), as: UTF8.self)
}

while let line = readLine() {
    print(try callPlayerCore(line))
}
