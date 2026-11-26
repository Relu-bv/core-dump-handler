use std::fs;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

// Read one HTTP request (headers and a Content-Length body) and return its
// request line.
fn read_request(stream: &TcpStream) -> Option<String> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut request_line = String::new();
    reader.read_line(&mut request_line).ok()?;
    let mut content_length = 0;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).ok()? == 0 || line == "\r\n" {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                content_length = value.trim().parse().unwrap_or(0);
            }
        }
    }
    let mut body = vec![0; content_length];
    reader.read_exact(&mut body).ok()?;
    Some(request_line.trim_end().to_string())
}

// A stand-in for S3 that answers the first `failures` requests with a 500
// and every later one with a 200.
fn start_fake_s3(failures: usize) -> (u16, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let requests = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&requests);
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let Some(request_line) = read_request(&stream) else {
                continue;
            };
            let mut seen = seen.lock().unwrap();
            seen.push(request_line);
            let response = if seen.len() <= failures {
                "HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            } else {
                "HTTP/1.1 200 OK\r\nETag: \"etag\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            };
            let _ = stream.write_all(response.as_bytes());
        }
    });
    (port, requests)
}

// Kills the agent however the test ends, so it can't outlive the test and
// hold the test runner's output open.
struct KillOnDrop(Child);

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn wait_for(timeout: Duration, mut condition: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < timeout {
        if condition() {
            return true;
        }
        thread::sleep(Duration::from_millis(250));
    }
    condition()
}

#[test]
fn failed_upload_is_kept_and_retried() -> Result<(), std::io::Error> {
    // Short, because core_pattern contains these paths and must fit in the
    // kernel's 127 bytes; CARGO_TARGET_TMPDIR can be long on CI runners.
    let root = PathBuf::from(format!("/tmp/cdh-upload-retry-{}", std::process::id()));
    if root.exists() {
        fs::remove_dir_all(&root)?;
    }
    let home = root.join("home");
    let cores = root.join("cores");
    fs::create_dir_all(&home)?;
    fs::create_dir_all(&cores)?;
    fs::create_dir_all(root.join("vendor/default"))?;
    fs::copy("mocks/vendor/default/cdc", root.join("vendor/default/cdc"))?;
    fs::copy("mocks/sysctl", home.join("sysctl"))?;

    let (port, requests) = start_fake_s3(1);
    let log_path = root.join("agent.log");
    let agent = Command::new(env!("CARGO_BIN_EXE_core-dump-agent"))
        .current_dir(&root)
        .env_remove("AWS_WEB_IDENTITY_TOKEN_FILE")
        .env("HOST_DIR", &home)
        .env("CORE_DIR", &cores)
        .env("LOCAL_BIN", &home)
        .env("DEPLOY_CRIO_EXE", "false")
        .env("SUID_DUMPABLE", "2")
        .env("USE_INOTIFY", "true")
        .env("S3_BUCKET_NAME", "bucket")
        .env("S3_REGION", "us-east-1")
        .env("S3_ENDPOINT", format!("http://127.0.0.1:{port}"))
        .env("S3_ACCESS_KEY", "access")
        .env("S3_SECRET", "secret")
        .stdout(Stdio::null())
        .stderr(File::create(&log_path)?)
        .spawn()?;
    let agent = KillOnDrop(agent);
    let log = || fs::read_to_string(&log_path).unwrap_or_default();

    let ready = wait_for(Duration::from_secs(20), || {
        log().contains("INotify watching")
    });
    assert!(ready, "agent did not start watching:\n{}", log());

    let zip = cores.join("retry-test.zip");
    fs::write(&zip, b"not really a zip")?;

    let first_attempt = wait_for(Duration::from_secs(10), || {
        requests.lock().unwrap().len() == 1 && log().contains("Retrying upload of")
    });
    assert!(first_attempt, "first upload attempt not seen:\n{}", log());
    assert!(
        Path::new(&zip).exists(),
        "zip was deleted after a failed upload"
    );

    // The first retry runs 30 seconds after the failure.
    let uploaded = wait_for(Duration::from_secs(45), || !zip.exists());
    drop(agent);
    assert!(uploaded, "zip was not uploaded on retry:\n{}", log());

    let requests = requests.lock().unwrap();
    assert_eq!(requests.len(), 2, "requests: {:?}", requests);
    for request in requests.iter() {
        assert!(
            request.starts_with("PUT /bucket/retry-test.zip"),
            "unexpected request: {}",
            request
        );
    }
    fs::remove_dir_all(&root)?;
    Ok(())
}
