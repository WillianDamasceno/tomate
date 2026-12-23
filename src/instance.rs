use crate::cli::Cli;
use clap::Parser;
use std::{
    fs::{self, File},
    io::{self, Read},
    net::Shutdown,
    os::unix::{
        fs::DirBuilderExt,
        net::{UnixListener, UnixStream},
    },
    time::Duration,
};

pub struct Request {
    pub cli: Cli,
    stream: UnixStream,
}

impl Request {
    pub fn reply(self, result: io::Result<String>) {
        let _ = serde_json::to_writer(self.stream, &result.map_err(|e| e.to_string()));
    }
}

fn print_result(output: String) {
    if !output.is_empty() {
        println!("{output}");
    }
}

// Serialize startup until the first process has bound its socket. Later commands
// can connect while GPUI is still starting, and the OS queues their requests.
pub fn start(cli: &Cli) -> io::Result<Option<async_channel::Receiver<Request>>> {
    let dir = dirs::runtime_dir()
        .or_else(dirs::config_dir)
        .ok_or_else(|| io::Error::other("No per-user directory for Tomate"))?
        .join("tomate");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)?;
    let lock = File::options()
        .create(true)
        .write(true)
        .truncate(false)
        .open(dir.join("startup.lock"))?;
    lock.lock()?;
    let path = dir.join("instance.sock");
    match UnixStream::connect(&path) {
        Ok(mut stream) => {
            drop(lock);
            stream.set_read_timeout(Some(Duration::from_secs(15)))?;
            serde_json::to_writer(&mut stream, &std::env::args().collect::<Vec<_>>())?;
            stream.shutdown(Shutdown::Write)?;
            let response: Result<String, String> = serde_json::from_reader(stream)?;
            print_result(response.map_err(io::Error::other)?);
            return Ok(None);
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) if e.kind() == io::ErrorKind::ConnectionRefused => fs::remove_file(&path)?,
        Err(e) => return Err(e),
    }
    if !cli.needs_app() {
        print_result(cli.offline()?);
        return Ok(None);
    }
    let listener = UnixListener::bind(path)?;
    let (tx, rx) = async_channel::unbounded();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
            let _ = stream.set_write_timeout(Some(Duration::from_secs(1)));
            let args = serde_json::from_reader::<_, Vec<String>>((&stream).take(65536));
            let Ok(args) = args else { continue };
            let Ok(cli) = Cli::try_parse_from(args) else {
                continue;
            };
            if tx.send_blocking(Request { cli, stream }).is_err() {
                break;
            }
        }
    });
    Ok(Some(rx))
}
