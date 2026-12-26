//! Local stdin/stdout transport. This program never opens a socket or starts Spotify.
use std::io;
fn main() -> io::Result<()> {
    spotify_player_core::protocol::serve(
        io::stdin().lock(),
        io::BufWriter::new(io::stdout().lock()),
    )
}
