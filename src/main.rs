use std::{
    env,
    io::{self, Read, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
    process::Command,
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
type Result<T> = io::Result<T>;
const TIMEOUT: Duration = Duration::from_secs(60);
fn studio() -> Result<bool> {
    let out = Command::new("flatpak")
        .args(["ps", "--columns=application"])
        .output()?;
    if !out.status.success() {
        return Err(io::Error::other("flatpak ps failed"));
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .any(|s| s.trim() == "com.google.AndroidStudio"))
}
fn socket() -> Result<UnixStream> {
    let dir = PathBuf::from(
        env::var_os("XDG_RUNTIME_DIR").ok_or_else(|| io::Error::other("No session runtime"))?,
    );
    for base in [
        dir.join("app/com.discordapp.Discord"),
        dir.join("app/dev.vencord.Vesktop"),
        dir,
    ] {
        for n in 0..10 {
            if let Ok(s) = UnixStream::connect(base.join(format!("discord-ipc-{n}"))) {
                s.set_read_timeout(Some(TIMEOUT))?;
                s.set_write_timeout(Some(TIMEOUT))?;
                return Ok(s);
            }
        }
    }
    Err(io::Error::other("Waiting for Discord desktop"))
}
fn send(s: &mut UnixStream, op: u32, msg: &[u8]) -> Result<()> {
    s.write_all(&op.to_le_bytes())?;
    s.write_all(&(msg.len() as u32).to_le_bytes())?;
    s.write_all(msg)
}
fn read(s: &mut UnixStream) -> Result<(u32, Vec<u8>)> {
    let mut h = [0; 8];
    s.read_exact(&mut h)?;
    let size = u32::from_le_bytes(h[4..].try_into().unwrap()) as usize;
    if size > 1024 * 1024 {
        return Err(io::Error::other("Frame too large"));
    }
    let mut data = vec![0; size];
    s.read_exact(&mut data)?;
    Ok((u32::from_le_bytes(h[..4].try_into().unwrap()), data))
}
fn receive(s: &mut UnixStream, expected: &str) -> Result<()> {
    loop {
        let (op, body) = read(s)?;
        match op {
            3 => send(s, 4, &body)?,
            1 => {
                let msg = String::from_utf8_lossy(&body);
                if msg.contains("\"ERROR\"") {
                    return Err(io::Error::other("Discord rejected activity"));
                }
                if msg.contains(expected) {
                    if expected.contains("studio-") {
                        eprintln!(
                            "Activity response contains large image: {}",
                            msg.contains("\"large_image\"")
                        );
                    }
                    return Ok(());
                }
            }
            2 => return Err(io::Error::other("Discord closed IPC. Check application ID")),
            _ => (),
        }
    }
}
fn activity(s: &mut UnixStream, start: u64) -> Result<()> {
    let pid = std::process::id();
    let a = if start == 0 {
        "null".to_string()
    } else {
        format!(
            r#"{{"assets":{{"large_image":"android_studio","large_text":"Android Studio"}},"details":"Developing for Android","state":"Android Studio on Fedora","timestamps":{{"start":{start}}}}}"#
        )
    };
    let req = format!(
        r#"{{"cmd":"SET_ACTIVITY","args":{{"pid":{pid},"activity":{a}}},"nonce":"studio-{start}"}}"#
    );
    send(s, 1, req.as_bytes())?;
    receive(s, &format!("\"studio-{start}\""))
}
fn connect(mut s: UnixStream, id: u64, start: u64) -> Result<UnixStream> {
    send(
        &mut s,
        0,
        format!(r#"{{"v":1,"client_id":"{id}"}}"#).as_bytes(),
    )?;
    receive(&mut s, "\"READY\"")?;
    activity(&mut s, start)?;
    Ok(s)
}
fn main() -> Result<()> {
    let arg = env::args().nth(1).unwrap_or_default();
    if arg == "--check" {
        println!("Android Studio running: {}", studio()?);
        println!("Discord IPC reachable: {}", socket().is_ok());
        return Ok(());
    }
    let id = arg
        .parse::<u64>()
        .ok()
        .filter(|n| *n >= 10000000000000000)
        .ok_or_else(|| io::Error::other("Enter the numeric Discord Application ID"))?;
    let mut start = 0;
    loop {
        if studio()? {
            if start == 0 {
                start = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_secs()
            }
            match socket().and_then(|s| connect(s, id, start)) {
                Ok(mut s) => {
                    eprintln!("Discord activity acknowledged");
                    s.set_read_timeout(Some(Duration::from_secs(3)))?;
                    while studio()? {
                        match read(&mut s) {
                            Err(e)
                                if matches!(
                                    e.kind(),
                                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                                ) =>
                            {
                                continue;
                            }
                            Ok((3, data)) => send(&mut s, 4, &data)?,
                            Ok((2, _)) | Err(_) => break,
                            _ => (),
                        }
                    }
                    if !studio()? {
                        let _ = activity(&mut s, 0);
                        start = 0;
                    }
                }
                Err(e) => {
                    eprintln!("{e}");
                    thread::sleep(Duration::from_secs(12))
                }
            }
        } else {
            start = 0
        }
        thread::sleep(Duration::from_secs(4));
    }
}
#[test]
fn discord_session() {
    let (c, mut server) = UnixStream::pair().unwrap();
    let t = thread::spawn(move || {
        assert_eq!(
            read(&mut server).unwrap(),
            (0, br#"{"v":1,"client_id":"12345"}"#.to_vec())
        );
        send(&mut server, 3, b"ping").unwrap();
        assert_eq!(read(&mut server).unwrap(), (4, b"ping".to_vec()));
        send(&mut server, 1, br#"{"evt":"READY"}"#).unwrap();
        for n in [123, 0] {
            let (op, b) = read(&mut server).unwrap();
            assert_eq!(op, 1);
            let msg = String::from_utf8(b).unwrap();
            if n != 0 {
                assert!(msg.contains(r#""large_image":"android_studio""#));
            }
            assert!(msg.contains(if n == 0 {
                r#""activity":null"#
            } else {
                r#""start":123"#
            }));
            send(
                &mut server,
                1,
                format!(r#"{{"nonce":"studio-{n}"}}"#).as_bytes(),
            )
            .unwrap();
        }
    });
    let mut c = connect(c, 12345, 123).unwrap();
    activity(&mut c, 0).unwrap();
    t.join().unwrap()
}
