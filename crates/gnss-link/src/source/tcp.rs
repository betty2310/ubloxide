//! A receiver behind a TCP socket, such as a serial-to-network bridge.

use std::io::{self, Read as _, Write as _};
use std::net::{TcpStream, ToSocketAddrs as _};
use std::time::Duration;

use super::{ByteSource, Chunk, READ_WAIT, now};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);

pub struct TcpSource {
    stream: TcpStream,
}

impl TcpSource {
    pub fn connect(address: &str) -> io::Result<Self> {
        let mut last_error = io::Error::new(io::ErrorKind::NotFound, "the address has no IP");
        for address in address.to_socket_addrs()? {
            match TcpStream::connect_timeout(&address, CONNECT_TIMEOUT) {
                Ok(stream) => {
                    stream.set_read_timeout(Some(READ_WAIT))?;
                    stream.set_nodelay(true)?;
                    return Ok(Self { stream });
                }
                Err(error) => last_error = error,
            }
        }
        Err(last_error)
    }
}

impl ByteSource for TcpSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<Chunk> {
        match self.stream.read(buf) {
            Ok(0) => Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "the other side closed the connection",
            )),
            Ok(len) => Ok(Chunk::Data { len, time: now() }),
            // A read timeout is WouldBlock on Unix and TimedOut on Windows.
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::TimedOut
                        | io::ErrorKind::Interrupted
                ) =>
            {
                Ok(Chunk::Idle)
            }
            Err(error) => Err(error),
        }
    }

    fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.stream.write_all(bytes)
    }
}
