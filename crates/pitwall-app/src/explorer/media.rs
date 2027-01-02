//! Local media streaming. Each preview owns one already-open file and an
//! unguessable loopback URL; seeking reads byte ranges, never the whole file.
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};

pub fn format(path: &str) -> Option<(&'static str, &'static str)> {
    let ext = Path::new(path).extension()?.to_str()?.to_ascii_lowercase();
    Some(match ext.as_str() {
        "mp4" | "m4v" => ("video", "video/mp4"),
        "mov" => ("video", "video/quicktime"),
        "webm" => ("video", "video/webm"),
        "ogv" => ("video", "video/ogg"),
        "mp3" => ("audio", "audio/mpeg"),
        "m4a" | "aac" => (
            "audio",
            if ext == "aac" {
                "audio/aac"
            } else {
                "audio/mp4"
            },
        ),
        "wav" => ("audio", "audio/wav"),
        "flac" => ("audio", "audio/flac"),
        "ogg" | "opus" => ("audio", "audio/ogg"),
        _ => return None,
    })
}

pub struct Stream {
    pub url: String,
    pub port: u16,
    address: SocketAddr,
    stopped: Arc<AtomicBool>,
}
impl Stream {
    pub fn open(path: &Path) -> Result<Self, String> {
        let (tag, mime) = format(&path.to_string_lossy()).ok_or("Unsupported media format")?;
        let file = File::open(path).map_err(|e| e.to_string())?;
        let meta = file.metadata().map_err(|e| e.to_string())?;
        if !meta.is_file() {
            return Err("This isn't a regular media file".into());
        }
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
        let address = listener.local_addr().map_err(|e| e.to_string())?;
        let token = uuid::Uuid::new_v4().simple().to_string();
        let origin = format!("http://{address}");
        let url = format!("{origin}/{token}/");
        let document = format!(
            r#"<!doctype html><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1">
<style>html,body{{margin:0;width:100%;height:100%;background:#16181c;color:#ddd;font:14px system-ui}}body{{display:flex;align-items:center;justify-content:center;flex-direction:column;gap:16px}}video{{width:100%;height:100%;object-fit:contain}}audio{{width:min(90%,520px)}}#error{{padding:20px;text-align:center}}[hidden]{{display:none}}</style>
<{tag} controls playsinline preload=metadata src="/{token}/media"></{tag}><p id=error hidden></p>
<script>const m=document.querySelector('{tag}');m.addEventListener('error',()=>{{const e=document.getElementById('error');e.hidden=false;e.textContent='This file could not be played. Its codec may not be supported on this computer. Try Open in default app.';}});</script>"#
        );
        let stopped = Arc::new(AtomicBool::new(false));
        let stop = stopped.clone();
        std::thread::Builder::new()
            .name("file-media".into())
            .spawn(move || {
                for connection in listener.incoming() {
                    if stop.load(Ordering::Acquire) {
                        break;
                    }
                    let Ok(mut connection) = connection else {
                        break;
                    };
                    let _ = serve(
                        &mut connection,
                        (&file, meta.len()),
                        &token,
                        mime,
                        &origin,
                        document.as_bytes(),
                        &stop,
                    );
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            url,
            port: address.port(),
            address,
            stopped,
        })
    }
}
impl Drop for Stream {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Release);
        // Wake accept without waiting for a serving thread on the UI thread.
        let _ = TcpStream::connect_timeout(&self.address, Duration::from_millis(20));
    }
}

fn range(value: &str, len: u64) -> Option<(u64, u64)> {
    let (start, end) = value.strip_prefix("bytes=")?.split_once('-')?;
    if len == 0 {
        return None;
    }
    if start.is_empty() {
        let suffix: u64 = end.parse().ok()?;
        return (suffix > 0).then_some((len.saturating_sub(suffix), len - 1));
    }
    let start: u64 = start.parse().ok()?;
    let end = if end.is_empty() {
        len - 1
    } else {
        end.parse::<u64>().ok()?.min(len - 1)
    };
    (start < len && start <= end).then_some((start, end))
}
fn reply(
    stream: &mut TcpStream,
    status: &str,
    mime: &str,
    len: u64,
    extra: &str,
) -> std::io::Result<()> {
    write!(stream, "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nContent-Length: {len}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nCross-Origin-Resource-Policy: same-origin\r\nContent-Security-Policy: default-src 'none'; media-src 'self'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'\r\n{extra}\r\n")
}
fn serve(
    stream: &mut TcpStream,
    file: (&File, u64),
    token: &str,
    mime: &str,
    origin: &str,
    document: &[u8],
    stopped: &AtomicBool,
) -> std::io::Result<()> {
    let (file, len) = file;
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    let mut request = Vec::new();
    let mut byte = [0];
    while request.len() < 8192 && !request.ends_with(b"\r\n\r\n") {
        if stopped.load(Ordering::Acquire) || std::time::Instant::now() > deadline {
            return Ok(());
        }
        if stream.read(&mut byte)? == 0 {
            return Ok(());
        }
        request.push(byte[0]);
    }
    if !request.ends_with(b"\r\n\r\n") {
        return reply(
            stream,
            "431 Request Header Fields Too Large",
            "text/plain",
            0,
            "",
        );
    }
    let text = String::from_utf8_lossy(&request);
    let mut lines = text.split("\r\n");
    let mut first = lines.next().unwrap_or_default().split_whitespace();
    let method = first.next().unwrap_or_default();
    let path = first.next().unwrap_or_default();
    let headers: Vec<_> = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim(), v.trim()))
        .collect();
    let header = |key: &str| {
        headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| *v)
    };
    if header("host") != origin.strip_prefix("http://")
        || header("origin").is_some_and(|o| o != origin)
    {
        return reply(stream, "403 Forbidden", "text/plain", 0, "");
    }
    if method != "GET" && method != "HEAD" {
        return reply(
            stream,
            "405 Method Not Allowed",
            "text/plain",
            0,
            "Allow: GET, HEAD\r\n",
        );
    }
    if path == format!("/{token}/") {
        reply(
            stream,
            "200 OK",
            "text/html; charset=utf-8",
            document.len() as u64,
            "",
        )?;
        if method == "GET" {
            stream.write_all(document)?;
        }
    } else if path == format!("/{token}/media") {
        let (start, count, status, extra) = if let Some(r) = header("range") {
            let Some((start, end)) = range(r, len) else {
                return reply(
                    stream,
                    "416 Range Not Satisfiable",
                    mime,
                    0,
                    &format!("Content-Range: bytes */{len}\r\n"),
                );
            };
            (
                start,
                end - start + 1,
                "206 Partial Content",
                format!("Content-Range: bytes {start}-{end}/{len}\r\n"),
            )
        } else {
            (0, len, "200 OK", String::new())
        };
        reply(
            stream,
            status,
            mime,
            count,
            &format!("Accept-Ranges: bytes\r\n{extra}"),
        )?;
        if method == "GET" {
            let mut file = file.try_clone()?;
            file.seek(SeekFrom::Start(start))?;
            let mut reader = file.take(count);
            let mut buffer = [0u8; 64 * 1024];
            while !stopped.load(Ordering::Acquire) {
                let n = reader.read(&mut buffer)?;
                if n == 0 {
                    break;
                }
                stream.write_all(&buffer[..n])?;
            }
        }
    } else {
        reply(stream, "404 Not Found", "text/plain", 0, "")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn request(server: &Stream, method: &str, path: &str, extra: &str) -> String {
        let mut s = TcpStream::connect(server.address).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        write!(
            s,
            "{method} {path} HTTP/1.1\r\nHost: {}\r\n{extra}\r\n",
            server.address
        )
        .unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        out
    }
    #[test]
    fn streaming_supports_seeking_and_confines_requests_to_one_file() {
        let dir = std::env::temp_dir().join(format!("pw-media-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("clip.MP4");
        std::fs::write(&path, b"0123456789").unwrap();
        let server = Stream::open(&path).unwrap();
        let page = url::Url::parse(&server.url).unwrap();
        let media = format!("{}media", page.path());
        let partial = request(&server, "GET", &media, "Range: bytes=2-5\r\n");
        assert!(partial.starts_with("HTTP/1.1 206"));
        assert!(partial.ends_with("2345"));
        assert!(partial.contains("Content-Range: bytes 2-5/10"));
        assert!(request(&server, "GET", &media, "Range: bytes=-3\r\n").ends_with("789"));
        assert!(request(&server, "GET", &media, "Range: bytes=20-\r\n").starts_with("HTTP/1.1 416"));
        let head = request(&server, "HEAD", &media, "");
        assert!(head.ends_with("\r\n\r\n"));
        assert!(head.contains("Content-Length: 10"));
        assert!(request(&server, "GET", "/etc/passwd", "").starts_with("HTTP/1.1 404"));
        assert!(
            request(&server, "GET", &media, "Origin: https://example.com\r\n")
                .starts_with("HTTP/1.1 403")
        );
        let address = server.address;
        drop(server);
        // Drop signals shutdown; no UI-thread join or retained file handle.
        for _ in 0..100 {
            if TcpStream::connect(address).is_err() {
                std::fs::remove_dir_all(dir).unwrap();
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("media server did not stop");
    }
    #[gpui::test]
    fn hidden_media_drops_the_native_player(cx: &mut gpui::TestAppContext) {
        use crate::preview::fake::{self, Log};
        use crate::web::page::{Host, HostKind, WebPage};
        use gpui::Context;
        cx.executor().allow_parking();
        let log = cx.update(|cx| {
            cx.set_global(crate::theme::Theme::dark());
            crate::kit::init(cx);
            crate::ui_state::init(None, cx);
            fake::install(cx)
        });
        let (page, cx) = cx.add_window_view(|_, cx: &mut Context<WebPage>| {
            WebPage::new_media("media-test", "http://127.0.0.1:43210/token/", 43210, cx)
        });
        let bounds = gpui::bounds(
            gpui::point(gpui::px(0.), gpui::px(0.)),
            gpui::size(gpui::px(480.), gpui::px(320.)),
        );
        cx.update(|window, cx| {
            page.update(cx, |p, cx| {
                p.set_host(
                    Host {
                        window: window.window_handle(),
                        focus: p.focus_handle().clone(),
                        kind: HostKind::Tile,
                    },
                    window,
                    cx,
                );
                p.frame(Some((bounds, false)), false, window, cx);
            })
        });
        assert!(Log::take(&log).iter().any(|c| c == "show"));
        cx.update(|window, cx| {
            page.update(cx, |p, cx| {
                p.frame(None, false, window, cx);
            })
        });
        assert!(
            Log::take(&log).iter().any(|c| c == "drop"),
            "hidden audio/video must stop, not just become invisible"
        );
        cx.update(|window, cx| {
            page.update(cx, |p, cx| {
                p.frame(Some((bounds, false)), false, window, cx);
            })
        });
        assert!(Log::take(&log).iter().any(|c| c.starts_with("create ")));
    }

    #[test]
    fn range_boundaries() {
        assert_eq!(range("bytes=0-99", 10), Some((0, 9)));
        assert_eq!(range("bytes=-99", 10), Some((0, 9)));
        for invalid in ["bytes=-0", "bytes=2-1", "bytes=1-2,4-5", "items=0-1"] {
            assert!(range(invalid, 10).is_none());
        }
        assert!(range("bytes=0-", 0).is_none());
    }
}
