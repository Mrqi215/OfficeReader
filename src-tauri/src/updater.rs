use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::time::{Duration, Instant};
use std::{env, fs, path::PathBuf, process::Command};
use tauri::{
    ipc::{Channel, JavaScriptChannelId},
    AppHandle, Manager, Webview,
};

const UPDATE_MANIFEST_URL: &str =
    "https://github.com/Mrqi215/OfficeReader/releases/latest/download/latest.json";
const UPDATE_ORIGIN: &str = "https://github.com/Mrqi215/OfficeReader/releases/download";

#[derive(Debug, Deserialize)]
struct UpdateManifest {
    version: String,
    sha256: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    current_version: String,
    latest_version: String,
    available: bool,
    can_install: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum UpdatePhase {
    Connecting,
    Downloading,
    Retrying,
    Verifying,
    Restarting,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgress {
    phase: UpdatePhase,
    downloaded_bytes: u64,
    total_bytes: Option<u64>,
    attempt: u8,
}

#[derive(Debug)]
enum DownloadError {
    Network(reqwest::Error),
    Rejected(String),
}

fn network_error_detail(error: &reqwest::Error) -> String {
    let mut detail = error.to_string();
    let mut source = std::error::Error::source(error);
    while let Some(cause) = source {
        detail.push_str("；");
        detail.push_str(&cause.to_string());
        source = cause.source();
    }
    detail
}

impl std::fmt::Display for DownloadError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Network(error) => write!(
                formatter,
                "下载连接失败或文件未接收完整：{}",
                network_error_detail(error)
            ),
            Self::Rejected(message) => formatter.write_str(message),
        }
    }
}

async fn fetch_update(
    client: &reqwest::Client,
    url: &str,
    expected_sha256: &str,
    mut on_progress: impl FnMut(UpdateProgress),
) -> Result<Vec<u8>, String> {
    const MAX_ATTEMPTS: u8 = 3;
    let mut progress = UpdateProgress {
        phase: UpdatePhase::Connecting,
        downloaded_bytes: 0,
        total_bytes: None,
        attempt: 1,
    };
    for attempt in 1..=MAX_ATTEMPTS {
        if attempt > 1 {
            progress.phase = UpdatePhase::Retrying;
            progress.attempt = attempt;
            on_progress(progress.clone());
            tokio::time::sleep(Duration::from_secs(u64::from(attempt - 1))).await;
        } else {
            on_progress(progress.clone());
        }
        let result = match client
            .get(url)
            .send()
            .await
            .and_then(|response| response.error_for_status())
        {
            Ok(response) => {
                download_update(response, expected_sha256, |mut event| {
                    event.attempt = attempt;
                    progress = event.clone();
                    on_progress(event);
                })
                .await
            }
            Err(error) => Err(DownloadError::Network(error)),
        };
        match result {
            Ok(bytes) => return Ok(bytes),
            Err(DownloadError::Rejected(message)) => return Err(message),
            Err(DownloadError::Network(error)) => {
                let retryable = error.status().map_or_else(
                    || {
                        error.is_request()
                            || error.is_timeout()
                            || error.is_body()
                            || error.is_decode()
                    },
                    |status| {
                        status.is_server_error() || status == reqwest::StatusCode::REQUEST_TIMEOUT
                    },
                );
                if !retryable || attempt == MAX_ATTEMPTS {
                    return Err(format!(
                        "更新下载失败（已尝试 {attempt} 次）：{}。请检查网络后重试，或手动下载 EXE。",
                        DownloadError::Network(error)
                    ));
                }
            }
        }
    }
    unreachable!("download attempts always return on the final attempt")
}

async fn download_update(
    mut response: reqwest::Response,
    expected_sha256: &str,
    mut on_progress: impl FnMut(UpdateProgress),
) -> Result<Vec<u8>, DownloadError> {
    const MAX_UPDATE_SIZE: usize = 256 * 1024 * 1024;
    let total_bytes = response.content_length();
    if total_bytes.is_some_and(|total| total > MAX_UPDATE_SIZE as u64) {
        return Err(DownloadError::Rejected(
            "更新文件超过 256 MB，已取消下载。".to_string(),
        ));
    }
    on_progress(UpdateProgress {
        phase: UpdatePhase::Downloading,
        downloaded_bytes: 0,
        total_bytes,
        attempt: 1,
    });
    let mut bytes = Vec::new();
    let mut last_report = None::<Instant>;
    while let Some(chunk) = response.chunk().await.map_err(DownloadError::Network)? {
        if bytes.len() + chunk.len() > MAX_UPDATE_SIZE {
            return Err(DownloadError::Rejected(
                "更新文件超过 256 MB，已取消下载。".to_string(),
            ));
        }
        bytes.extend_from_slice(&chunk);
        if last_report.is_none_or(|last| last.elapsed() >= Duration::from_millis(100)) {
            on_progress(UpdateProgress {
                phase: UpdatePhase::Downloading,
                downloaded_bytes: bytes.len() as u64,
                total_bytes,
                attempt: 1,
            });
            last_report = Some(Instant::now());
        }
    }
    on_progress(UpdateProgress {
        phase: UpdatePhase::Verifying,
        downloaded_bytes: bytes.len() as u64,
        total_bytes: Some(bytes.len() as u64),
        attempt: 1,
    });
    let actual_sha256 = Sha256::digest(&bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    if !actual_sha256.eq_ignore_ascii_case(expected_sha256) {
        return Err(DownloadError::Rejected(
            "更新文件校验失败，已取消替换。".to_string(),
        ));
    }
    if bytes.len() < 2 || &bytes[..2] != b"MZ" {
        return Err(DownloadError::Rejected(
            "下载的文件不是 Windows EXE，已取消替换。".to_string(),
        ));
    }
    Ok(bytes)
}

fn update_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(300))
        .https_only(true)
        .build()
        .map_err(|error| format!("无法初始化更新连接：{error}"))
}

async fn latest_manifest() -> Result<UpdateManifest, String> {
    let response = update_client()?
        .get(UPDATE_MANIFEST_URL)
        .timeout(Duration::from_secs(20))
        .header(reqwest::header::CACHE_CONTROL, "no-cache")
        .send()
        .await
        .map_err(|error| format!("连接更新服务失败：{}", network_error_detail(&error)))?
        .error_for_status()
        .map_err(|error| format!("更新服务返回错误：{error}"))?;
    let manifest = response
        .json::<UpdateManifest>()
        .await
        .map_err(|error| format!("读取更新清单失败：{}", network_error_detail(&error)))?;
    semver::Version::parse(&manifest.version)
        .map_err(|error| format!("更新服务提供的版本号无效：{error}"))?;
    if manifest.sha256.len() != 64 || !manifest.sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Err("更新清单缺少有效的文件校验值。".to_string());
    }
    Ok(manifest)
}

#[tauri::command]
pub async fn check_update() -> Result<UpdateInfo, String> {
    let current = semver::Version::parse(env!("CARGO_PKG_VERSION"))
        .map_err(|error| format!("当前软件版本配置无效：{error}"))?;
    let manifest = latest_manifest().await?;
    let latest = semver::Version::parse(&manifest.version)
        .map_err(|error| format!("更新服务提供的版本号无效：{error}"))?;

    Ok(UpdateInfo {
        current_version: current.to_string(),
        latest_version: latest.to_string(),
        available: latest > current,
        can_install: cfg!(windows) && env::var_os("OFFICE_READER_PORTABLE_PATH").is_some(),
    })
}

#[tauri::command]
pub async fn apply_update(
    app: AppHandle,
    webview: Webview,
    expected_version: String,
    on_progress: Option<JavaScriptChannelId>,
) -> Result<(), String> {
    if !cfg!(windows) {
        return Err("自动更新适用于 Windows 单文件便携版。".to_string());
    }
    let on_progress: Option<Channel<UpdateProgress>> =
        on_progress.map(|channel| channel.channel_on(webview));
    let report = |progress: UpdateProgress| {
        if let Some(channel) = &on_progress {
            let _ = channel.send(progress);
        }
    };
    report(UpdateProgress {
        phase: UpdatePhase::Connecting,
        downloaded_bytes: 0,
        total_bytes: None,
        attempt: 1,
    });
    let manifest = latest_manifest().await?;
    let current = semver::Version::parse(env!("CARGO_PKG_VERSION"))
        .map_err(|error| format!("当前软件版本配置无效：{error}"))?;
    let latest = semver::Version::parse(&manifest.version)
        .map_err(|error| format!("更新服务提供的版本号无效：{error}"))?;
    if latest.to_string() != expected_version {
        return Err("可用版本已变化，请重新检查更新后重试。".to_string());
    }
    if latest <= current {
        return Err("当前已经是最新版本。".to_string());
    }

    let portable_path = env::var_os("OFFICE_READER_PORTABLE_PATH")
        .map(PathBuf::from)
        .ok_or_else(|| "更新只适用于 OfficeReader 单文件便携版。".to_string())?;
    let parent = portable_path
        .parent()
        .ok_or_else(|| "无法确定便携版所在目录。".to_string())?;
    let portable_pid = env::var("OFFICE_READER_PORTABLE_PID")
        .ok()
        .and_then(|value| value.parse::<u32>().ok())
        .ok_or_else(|| "无法定位便携版进程，无法安全替换文件。".to_string())?;
    let staged_path = parent.join(format!(".OfficeReader-{}.download.exe", std::process::id()));

    let asset_url = format!("{UPDATE_ORIGIN}/v{latest}/OfficeReader.exe");
    let mut attempt = 1;
    let bytes = fetch_update(
        &update_client()?,
        &asset_url,
        &manifest.sha256,
        |progress| {
            attempt = progress.attempt;
            report(progress);
        },
    )
    .await?;
    fs::write(&staged_path, &bytes).map_err(|error| {
        let _ = fs::remove_file(&staged_path);
        format!("无法在应用目录保存更新文件，请将 OfficeReader.exe 移到可写目录后重试：{error}")
    })?;

    let script_path =
        env::temp_dir().join(format!("office-reader-update-{}.ps1", std::process::id()));
    fs::write(
        &script_path,
        [b"\xef\xbb\xbf".as_slice(), UPDATE_SCRIPT.as_bytes()].concat(),
    )
    .map_err(|error| {
        let _ = fs::remove_file(&staged_path);
        format!("无法准备更新程序：{error}")
    })?;
    let powershell = env::var_os("WINDIR")
        .map(PathBuf::from)
        .map(|path| path.join(r"System32\WindowsPowerShell\v1.0\powershell.exe"))
        .unwrap_or_else(|| PathBuf::from("powershell.exe"));
    let mut command = Command::new(powershell);
    command
        .current_dir(parent)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(&script_path)
        .arg(&portable_path)
        .arg(&staged_path)
        .arg(portable_pid.to_string());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    report(UpdateProgress {
        phase: UpdatePhase::Restarting,
        downloaded_bytes: bytes.len() as u64,
        total_bytes: Some(bytes.len() as u64),
        attempt,
    });
    command.spawn().map_err(|error| {
        let _ = fs::remove_file(&staged_path);
        let _ = fs::remove_file(&script_path);
        format!("无法启动更新程序：{error}")
    })?;
    crate::commands::finalize_exit(app.clone(), app.state())
}

const UPDATE_SCRIPT: &str = r#"param([string]$Target, [string]$Staged, [int]$ParentPid)
$ErrorActionPreference = 'Stop'
try {
    $Running = Get-Process -Id $ParentPid -ErrorAction SilentlyContinue
    if ($Running) { $Running | Wait-Process -Timeout 60 }
    Start-Sleep -Milliseconds 500
    $Backup = "$Target.previous"
    Move-Item -LiteralPath $Target -Destination $Backup -Force
    try {
        Move-Item -LiteralPath $Staged -Destination $Target -Force
        Start-Process -FilePath $Target -WorkingDirectory (Split-Path -LiteralPath $Target)
    } catch {
        if (Test-Path -LiteralPath $Target) { Remove-Item -LiteralPath $Target -Force }
        Move-Item -LiteralPath $Backup -Destination $Target -Force
        Start-Process -FilePath $Target -WorkingDirectory (Split-Path -LiteralPath $Target)
        throw
    }
    Remove-Item -LiteralPath $Backup -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $PSCommandPath -Force -ErrorAction SilentlyContinue
} catch {
    Add-Type -AssemblyName System.Windows.Forms
    [System.Windows.Forms.MessageBox]::Show("更新没有完成：$($_.Exception.Message)", 'Office Reader', 'OK', 'Error') | Out-Null
}
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;

    const PAYLOAD: &[u8] = b"MZupdate-progress-fixture";

    fn checksum(bytes: &[u8]) -> String {
        Sha256::digest(bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    fn serve(body: Vec<u8>, headers: String) -> (String, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/update.exe", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut request = [0; 4096];
            stream.read(&mut request).unwrap();
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\n{headers}Connection: close\r\n\r\n"
            );
            let _ = stream.write_all(&body);
        });
        (url, server)
    }

    async fn response(url: &str) -> reqwest::Response {
        reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap()
            .get(url)
            .send()
            .await
            .unwrap()
    }

    #[test]
    fn reports_received_bytes_before_download_finishes() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/update.exe", listener.local_addr().unwrap());
        let (resume, paused) = mpsc::channel();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut request = [0; 4096];
            stream.read(&mut request).unwrap();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                PAYLOAD.len()
            )
            .unwrap();
            stream.write_all(&PAYLOAD[..2]).unwrap();
            paused.recv_timeout(Duration::from_secs(5)).unwrap();
            stream.write_all(&PAYLOAD[2..]).unwrap();
        });
        let mut events = Vec::new();
        let bytes = tauri::async_runtime::block_on(async {
            download_update(response(&url).await, &checksum(PAYLOAD), |event| {
                if event.downloaded_bytes == 2 {
                    resume.send(()).unwrap();
                }
                events.push(event);
            })
            .await
            .unwrap()
        });
        server.join().unwrap();
        assert_eq!(bytes, PAYLOAD);
        assert_eq!(events.first().unwrap().downloaded_bytes, 0);
        assert!(events
            .iter()
            .any(|event| event.downloaded_bytes == 2
                && event.total_bytes == Some(PAYLOAD.len() as u64)));
        assert!(events
            .windows(2)
            .all(|pair| pair[0].downloaded_bytes <= pair[1].downloaded_bytes));
        let last = events.last().unwrap();
        assert!(matches!(last.phase, UpdatePhase::Verifying));
        assert_eq!(last.downloaded_bytes, PAYLOAD.len() as u64);
        let json = serde_json::to_value(last).unwrap();
        assert_eq!(json["phase"], "verifying");
        assert_eq!(json["downloadedBytes"], PAYLOAD.len());
        assert_eq!(json["totalBytes"], PAYLOAD.len());
    }

    #[test]
    fn chunked_download_reports_unknown_total_until_body_is_complete() {
        let body = format!(
            "{:X}\r\n{}\r\n0\r\n\r\n",
            PAYLOAD.len(),
            String::from_utf8_lossy(PAYLOAD)
        );
        let (url, server) = serve(body.into_bytes(), "Transfer-Encoding: chunked\r\n".into());
        let mut events = Vec::new();
        tauri::async_runtime::block_on(async {
            let bytes = download_update(response(&url).await, &checksum(PAYLOAD), |event| {
                events.push(event)
            })
            .await
            .unwrap();
            assert_eq!(bytes, PAYLOAD);
        });
        server.join().unwrap();
        for event in &events[..events.len() - 1] {
            assert!(event.total_bytes.is_none());
        }
        let last = events.last().unwrap();
        assert!(matches!(last.phase, UpdatePhase::Verifying));
        assert_eq!(last.total_bytes, Some(PAYLOAD.len() as u64));
    }

    #[test]
    fn interrupted_download_does_not_reach_verification() {
        let (url, server) = serve(
            PAYLOAD[..2].to_vec(),
            format!("Content-Length: {}\r\n", PAYLOAD.len()),
        );
        let mut events = Vec::new();
        let result = tauri::async_runtime::block_on(async {
            download_update(response(&url).await, &checksum(PAYLOAD), |event| {
                events.push(event)
            })
            .await
        });
        server.join().unwrap();
        let error = result.unwrap_err();
        let DownloadError::Network(source) = &error else {
            panic!("expected an interrupted response, got {error}");
        };
        assert!(error.to_string().contains("文件未接收完整"));
        assert!(network_error_detail(source).len() > source.to_string().len());
        assert!(events
            .iter()
            .all(|event| matches!(event.phase, UpdatePhase::Downloading)));
    }

    #[test]
    fn corrupted_or_non_executable_downloads_are_rejected() {
        for (body, digest, expected) in [
            (PAYLOAD.to_vec(), "0".repeat(64), "更新文件校验失败"),
            (
                b"not an executable".to_vec(),
                checksum(b"not an executable"),
                "不是 Windows EXE",
            ),
        ] {
            let headers = format!("Content-Length: {}\r\n", body.len());
            let (url, server) = serve(body, headers);
            let result = tauri::async_runtime::block_on(async {
                download_update(response(&url).await, &digest, |_| {}).await
            });
            server.join().unwrap();
            assert!(result.unwrap_err().to_string().contains(expected));
        }
    }

    fn serve_attempts(responses: Vec<(u16, Vec<u8>)>) -> (String, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}/update.exe", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            for (status, body) in responses {
                let deadline = Instant::now() + Duration::from_secs(10);
                let mut stream = loop {
                    match listener.accept() {
                        Ok((stream, _)) => break stream,
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            assert!(
                                Instant::now() < deadline,
                                "expected another download attempt"
                            );
                            std::thread::sleep(Duration::from_millis(10));
                        }
                        Err(error) => panic!("accept failed: {error}"),
                    }
                };
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut request = [0; 4096];
                stream.read(&mut request).unwrap();
                write!(
                    stream,
                    "HTTP/1.1 {status} Test\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    PAYLOAD.len()
                )
                .unwrap();
                stream.write_all(&body).unwrap();
            }
        });
        (url, server)
    }

    fn fetch_fixture(
        url: &str,
        digest: &str,
        events: &mut Vec<UpdateProgress>,
    ) -> Result<Vec<u8>, String> {
        tauri::async_runtime::block_on(async {
            let client = reqwest::Client::builder()
                .no_proxy()
                .timeout(Duration::from_secs(5))
                .build()
                .unwrap();
            fetch_update(&client, url, digest, |event| events.push(event)).await
        })
    }

    #[test]
    fn interrupted_download_retries_from_zero_then_verifies() {
        let (url, server) =
            serve_attempts(vec![(200, PAYLOAD[..2].to_vec()), (200, PAYLOAD.to_vec())]);
        let mut events = Vec::new();
        let bytes = fetch_fixture(&url, &checksum(PAYLOAD), &mut events).unwrap();
        server.join().unwrap();
        assert_eq!(bytes, PAYLOAD);
        let retry = events
            .iter()
            .position(|event| matches!(event.phase, UpdatePhase::Retrying))
            .unwrap();
        assert_eq!(events[retry].attempt, 2);
        assert_eq!(events[retry].downloaded_bytes, 2);
        assert_eq!(events[retry + 1].downloaded_bytes, 0);
        assert!(events[..retry]
            .iter()
            .all(|event| !matches!(event.phase, UpdatePhase::Verifying)));
        let last = events.last().unwrap();
        assert!(matches!(last.phase, UpdatePhase::Verifying));
        assert_eq!(last.attempt, 2);
        assert_eq!(last.downloaded_bytes, PAYLOAD.len() as u64);
    }

    #[test]
    fn repeated_interruptions_stop_after_three_attempts_with_details() {
        let (url, server) = serve_attempts(vec![(200, PAYLOAD[..2].to_vec()); 3]);
        let mut events = Vec::new();
        let error = fetch_fixture(&url, &checksum(PAYLOAD), &mut events).unwrap_err();
        server.join().unwrap();
        assert!(error.contains("已尝试 3 次"), "{error}");
        assert!(
            error.contains("end of file") || error.contains("incomplete"),
            "{error}"
        );
        assert_eq!(
            events
                .iter()
                .filter(|event| matches!(event.phase, UpdatePhase::Retrying))
                .count(),
            2
        );
        assert!(events
            .iter()
            .all(|event| !matches!(event.phase, UpdatePhase::Verifying)));
    }

    #[test]
    fn temporary_server_error_retries_but_missing_asset_does_not() {
        let (url, server) = serve_attempts(vec![(503, PAYLOAD.to_vec()), (200, PAYLOAD.to_vec())]);
        let mut events = Vec::new();
        assert_eq!(
            fetch_fixture(&url, &checksum(PAYLOAD), &mut events).unwrap(),
            PAYLOAD
        );
        server.join().unwrap();
        assert_eq!(events.last().unwrap().attempt, 2);

        let (url, server) = serve_attempts(vec![(404, PAYLOAD.to_vec())]);
        let mut events = Vec::new();
        let error = fetch_fixture(&url, &checksum(PAYLOAD), &mut events).unwrap_err();
        server.join().unwrap();
        assert!(error.contains("404"), "{error}");
        assert!(error.contains("已尝试 1 次"), "{error}");
        assert!(events
            .iter()
            .all(|event| !matches!(event.phase, UpdatePhase::Retrying)));
    }

    #[test]
    fn integrity_failures_are_not_retried() {
        let (url, server) = serve_attempts(vec![(200, PAYLOAD.to_vec())]);
        let mut events = Vec::new();
        let error = fetch_fixture(&url, &"0".repeat(64), &mut events).unwrap_err();
        server.join().unwrap();
        assert!(error.contains("校验失败"), "{error}");
        assert!(events
            .iter()
            .all(|event| !matches!(event.phase, UpdatePhase::Retrying)));
    }

    #[test]
    #[ignore = "requires the published update service and external network"]
    fn public_update_download_matches_manifest() {
        tauri::async_runtime::block_on(async {
            let manifest = latest_manifest().await.unwrap();
            let url = format!("{UPDATE_ORIGIN}/v{}/OfficeReader.exe", manifest.version);
            let bytes = fetch_update(&update_client().unwrap(), &url, &manifest.sha256, |event| {
                eprintln!("{}", serde_json::to_string(&event).unwrap());
            })
            .await
            .unwrap();
            assert!(bytes.starts_with(b"MZ"));
            eprintln!(
                "Verified public v{} download: {} bytes",
                manifest.version,
                bytes.len()
            );
        });
    }
}
