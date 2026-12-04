//! Transport to the Docker engine: Unix socket (macOS/Linux), TCP, or a
//! Windows named pipe, behind one `Conn` type.

use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Clone, Debug)]
pub enum Endpoint {
    #[allow(dead_code)]
    Unix(PathBuf),
    Tcp(String),
    #[allow(dead_code)]
    Pipe(String),
}

impl Endpoint {
    /// Parses a DOCKER_HOST value (unix://, tcp://, npipe://).
    pub fn from_docker_host(host: &str) -> Option<Endpoint> {
        if let Some(p) = host.strip_prefix("unix://") {
            return Some(Endpoint::Unix(PathBuf::from(p)));
        }
        if let Some(a) = host.strip_prefix("tcp://") {
            return Some(Endpoint::Tcp(a.trim_end_matches('/').to_string()));
        }
        if let Some(p) = host.strip_prefix("npipe://") {
            // npipe:////./pipe/docker_engine -> \\.\pipe\docker_engine
            let p = p.trim_start_matches('/').replace('/', "\\");
            return Some(Endpoint::Pipe(format!("\\\\{p}")));
        }
        None
    }

    /// The DOCKER_HOST value that points the docker CLI at this endpoint.
    pub fn to_docker_host(&self) -> String {
        match self {
            Endpoint::Unix(p) => format!("unix://{}", p.display()),
            Endpoint::Tcp(a) => format!("tcp://{a}"),
            Endpoint::Pipe(p) => format!("npipe://{}", p.replace('\\', "/")),
        }
    }

    pub fn exists(&self) -> bool {
        match self {
            Endpoint::Unix(p) => p.exists(),
            Endpoint::Tcp(_) => true,
            Endpoint::Pipe(p) => std::path::Path::new(p).exists(),
        }
    }

    pub fn display(&self) -> String {
        match self {
            Endpoint::Unix(p) => p.display().to_string(),
            Endpoint::Tcp(a) => format!("tcp://{a}"),
            Endpoint::Pipe(p) => p.clone(),
        }
    }

    pub fn connect(&self) -> io::Result<Conn> {
        match self {
            #[cfg(unix)]
            Endpoint::Unix(p) => Ok(Conn::Unix(std::os::unix::net::UnixStream::connect(p)?)),
            #[cfg(not(unix))]
            Endpoint::Unix(_) => Err(io::Error::new(io::ErrorKind::Unsupported, "unix sockets are not supported here")),
            Endpoint::Tcp(a) => Ok(Conn::Tcp(TcpStream::connect(a)?)),
            #[cfg(windows)]
            Endpoint::Pipe(p) => Ok(Conn::Pipe(pipe::PipeConn::open(p)?)),
            #[cfg(not(windows))]
            Endpoint::Pipe(_) => Err(io::Error::new(io::ErrorKind::Unsupported, "named pipes are Windows-only")),
        }
    }
}

pub enum Conn {
    #[cfg(unix)]
    Unix(std::os::unix::net::UnixStream),
    Tcp(TcpStream),
    #[cfg(windows)]
    Pipe(pipe::PipeConn),
}

impl Conn {
    pub fn try_clone(&self) -> io::Result<Conn> {
        Ok(match self {
            #[cfg(unix)]
            Conn::Unix(s) => Conn::Unix(s.try_clone()?),
            Conn::Tcp(s) => Conn::Tcp(s.try_clone()?),
            #[cfg(windows)]
            Conn::Pipe(p) => Conn::Pipe(p.clone()),
        })
    }

    /// Closes the connection so blocked readers return.
    pub fn shutdown(&self) {
        match self {
            #[cfg(unix)]
            Conn::Unix(s) => {
                let _ = s.shutdown(std::net::Shutdown::Both);
            }
            Conn::Tcp(s) => {
                let _ = s.shutdown(std::net::Shutdown::Both);
            }
            #[cfg(windows)]
            Conn::Pipe(p) => p.close(),
        }
    }

    pub fn set_read_timeout(&self, t: Option<Duration>) -> io::Result<()> {
        match self {
            #[cfg(unix)]
            Conn::Unix(s) => s.set_read_timeout(t),
            Conn::Tcp(s) => s.set_read_timeout(t),
            #[cfg(windows)]
            Conn::Pipe(p) => {
                p.set_timeout(t);
                Ok(())
            }
        }
    }
}

impl Read for Conn {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            #[cfg(unix)]
            Conn::Unix(s) => s.read(buf),
            Conn::Tcp(s) => s.read(buf),
            #[cfg(windows)]
            Conn::Pipe(p) => p.read(buf),
        }
    }
}

impl Write for Conn {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            #[cfg(unix)]
            Conn::Unix(s) => s.write(buf),
            Conn::Tcp(s) => s.write(buf),
            #[cfg(windows)]
            Conn::Pipe(p) => p.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            #[cfg(unix)]
            Conn::Unix(s) => s.flush(),
            Conn::Tcp(s) => s.flush(),
            #[cfg(windows)]
            Conn::Pipe(p) => p.flush(),
        }
    }
}

#[cfg(windows)]
mod pipe {
    //! Named-pipe client. Synchronous I/O on one pipe handle is serialized by
    //! Windows, so a blocking read would stall writes (e.g. typing in the
    //! terminal). Reads therefore poll with PeekNamedPipe and never block.
    use std::fs::{File, OpenOptions};
    use std::io::{self, Read, Write};
    use std::os::windows::io::AsRawHandle;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};
    use windows_sys::Win32::System::Pipes::PeekNamedPipe;

    #[derive(Clone)]
    pub struct PipeConn {
        file: Arc<File>,
        closed: Arc<AtomicBool>,
        timeout: Arc<Mutex<Option<Duration>>>,
    }

    impl PipeConn {
        pub fn open(path: &str) -> io::Result<Self> {
            let mut last = None;
            for _ in 0..20 {
                match OpenOptions::new().read(true).write(true).open(path) {
                    Ok(f) => {
                        return Ok(Self {
                            file: Arc::new(f),
                            closed: Arc::new(AtomicBool::new(false)),
                            timeout: Arc::new(Mutex::new(None)),
                        })
                    }
                    // ERROR_PIPE_BUSY (231): all instances busy, retry.
                    Err(e) if e.raw_os_error() == Some(231) => {
                        last = Some(e);
                        std::thread::sleep(Duration::from_millis(50));
                    }
                    Err(e) => return Err(e),
                }
            }
            Err(last.unwrap_or_else(|| io::Error::new(io::ErrorKind::Other, "pipe busy")))
        }

        pub fn close(&self) {
            self.closed.store(true, Ordering::SeqCst);
        }

        pub fn set_timeout(&self, t: Option<Duration>) {
            *self.timeout.lock().unwrap() = t;
        }

        pub fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let deadline = self.timeout.lock().unwrap().map(|t| Instant::now() + t);
            loop {
                if self.closed.load(Ordering::SeqCst) {
                    return Ok(0);
                }
                let mut avail: u32 = 0;
                let ok = unsafe {
                    PeekNamedPipe(
                        self.file.as_raw_handle() as _,
                        std::ptr::null_mut(),
                        0,
                        std::ptr::null_mut(),
                        &mut avail,
                        std::ptr::null_mut(),
                    )
                };
                if ok == 0 {
                    // Broken pipe: the engine closed the connection.
                    return Ok(0);
                }
                if avail > 0 {
                    let n = (avail as usize).min(buf.len());
                    return (&*self.file).read(&mut buf[..n]);
                }
                if let Some(d) = deadline {
                    if Instant::now() >= d {
                        return Err(io::Error::new(io::ErrorKind::TimedOut, "read timed out"));
                    }
                }
                std::thread::sleep(Duration::from_millis(4));
            }
        }

        pub fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            (&*self.file).write(buf)
        }

        pub fn flush(&mut self) -> io::Result<()> {
            (&*self.file).flush()
        }
    }
}
