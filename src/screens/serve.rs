//! A web server for a folder, which answers as GitHub Pages does.
use crate::live::Live;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// What is served, and how. It can change while the server runs.
pub struct How {
    pub folder: PathBuf,
    /// The folder's own address, such as speak-engineer/.
    pub under: &'static str,
    /// For how many seconds a browser may keep a file without asking again.
    pub keep: u32,
    /// When false, it hangs up without an answer.
    pub online: bool,
    /// The server has trouble with every address that has this in it.
    pub trouble: String,
    /// The answer to every address that has this in it does not come, until this is empty again.
    pub stuck: String,
    /// Something on the way adds a script to every page, as some virus scanners and company networks do.
    pub meddled: bool,
    pub asked: Vec<String>,
    /// With it, every page follows the files that are saved (live.rs).
    pub live: Option<Arc<Live>>,
}
impl How {
    pub fn of(folder: &Path) -> How {
        How { folder: folder.into(), under: "", keep: 0, online: true, trouble: String::new(), stuck: String::new(), meddled: false, asked: vec![], live: None }
    }
}

fn kind(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "webmanifest" => "application/manifest+json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "woff2" => "font/woff2",
        "xml" => "application/xml",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// The file for an address, such as words/index.html for /words/.
pub fn file(folder: &Path, url: &str) -> PathBuf {
    let path = url.split(['?', '#']).next().unwrap().trim_start_matches('/');
    let at = folder.join(path);
    if path.is_empty() || path.ends_with('/') { at.join("index.html") } else { at }
}

fn talk(stream: TcpStream, how: &Mutex<How>) -> std::io::Result<()> {
    stream.set_nodelay(true)?;
    let (mut from, mut to) = (BufReader::new(stream.try_clone()?), stream);
    loop {
        let (mut first, mut same) = (String::new(), String::new());
        if from.read_line(&mut first)? == 0 {
            return Ok(());
        }
        loop {
            let mut line = String::new();
            from.read_line(&mut line)?;
            let line = line.trim();
            if line.is_empty() {
                break;
            }
            if let Some((k, v)) = line.split_once(':')
                && k.eq_ignore_ascii_case("if-none-match")
            {
                same = v.trim().into();
            }
        }
        let (folder, under, keep, live, trouble, meddled) = {
            let mut h = how.lock().unwrap();
            if !h.online {
                return Ok(());
            }
            let url = first.split(' ').nth(1).unwrap_or("/").to_string();
            let trouble = !h.trouble.is_empty() && url.contains(&h.trouble);
            h.asked.push(url);
            (h.folder.clone(), h.under, h.keep, h.live.clone(), trouble, h.meddled)
        };
        let url = first.split(' ').nth(1).unwrap_or("/");
        if url == "/__live"
            && let Some(live) = &live
        {
            return live.talk(&mut to);
        }
        while { let h = how.lock().unwrap(); !h.stuck.is_empty() && url.contains(&h.stuck) } {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        if trouble {
            write!(to, "HTTP/1.1 503 Service Unavailable\r\nContent-Type: text/html\r\nContent-Length: 7\r\nCache-Control: no-store\r\n\r\nTrouble")?;
            continue;
        }
        let inside = url.strip_prefix('/').unwrap_or(url);
        let path = file(&folder, inside.strip_prefix(under).unwrap_or(inside));
        if path.is_dir() {
            write!(to, "HTTP/1.1 301 Moved Permanently\r\nLocation: {}/\r\nContent-Length: 0\r\n\r\n", url.split('?').next().unwrap())?;
            continue;
        }
        // `speak serve` shows what you saved just now, so there nothing may be kept
        let (status, body, kind) = match std::fs::read(&path).and_then(|b| if live.is_some() && path.ends_with("sw.js") { Err(std::io::ErrorKind::NotFound.into()) } else { Ok(b) }) {
            Ok(body) => ("200 OK", body, kind(&path)),
            Err(_) => {
                let page = std::fs::read_to_string(folder.join("404.html")).unwrap_or_default().replace(r#"<base href="/speak-engineer/">"#, &format!(r#"<base href="/{under}">"#));
                ("404 Not Found", page.into_bytes(), "text/html; charset=utf-8")
            }
        };
        let body = if live.is_some() && kind.starts_with("text/html") { Live::page(body) } else { body };
        let body = if meddled && kind.starts_with("text/html") { [&body[..], b"<script>1</script>"].concat() } else { body };
        let tag = format!("\"{}\"", crate::text::fingerprint(&body));
        let head = format!("ETag: {tag}\r\nCache-Control: max-age={keep}\r\n");
        if same == tag {
            write!(to, "HTTP/1.1 304 Not Modified\r\n{head}\r\n")?;
            continue;
        }
        write!(to, "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n{head}\r\n", body.len())?;
        to.write_all(&body)?;
    }
}

/// Serves until the program ends, and gives its address.
pub fn serve(how: How) -> (String, Arc<Mutex<How>>) {
    at(how, 0).unwrap_or_else(|e| panic!("no address is free: {e}"))
}
/// At a port of your choice, or at any free one (0).
pub fn at(how: How, port: u16) -> std::io::Result<(String, Arc<Mutex<How>>)> {
    let all = TcpListener::bind(("127.0.0.1", port))?;
    let address = format!("http://127.0.0.1:{}/{}", all.local_addr().unwrap().port(), how.under);
    let how = Arc::new(Mutex::new(how));
    let shared = how.clone();
    std::thread::spawn(move || {
        for stream in all.incoming().flatten() {
            let how = shared.clone();
            std::thread::spawn(move || talk(stream, &how)); // a browser that hangs up is fine
        }
    });
    Ok((address, how))
}
pub fn folder(folder: &Path) -> String {
    serve(How::of(folder)).0
}
