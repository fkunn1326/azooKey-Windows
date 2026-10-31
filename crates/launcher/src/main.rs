// The startup task runs the launcher directly, so release builds must not open a console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use shared::AppConfig;
use std::io::{BufRead, BufReader};
use std::os::windows::process::CommandExt as _;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::{env, thread};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::{
    Foundation::{CloseHandle, HANDLE},
    System::Threading::{WaitForSingleObject, INFINITE},
    UI::{
        Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW},
        WindowsAndMessaging::SW_SHOWNORMAL,
    },
};

const CREATE_NO_WINDOW: u32 = 0x08000000;

/// Launch the engine and candidate UI from the installation directory and supervise them.
fn main() -> anyhow::Result<()> {
    let config = AppConfig::new();

    let exe_path = env::current_exe()?
        .parent()
        .ok_or_else(|| anyhow::anyhow!("Failed to resolve launcher directory"))?
        .to_path_buf();
    let mut server_command =
        shared::server_process::server_command(&exe_path, &config.zenzai.backend)?;
    server_command.creation_flags(CREATE_NO_WINDOW);
    let mut server_process = start_command(&mut server_command, "[server]")?;
    let ui_process = match start_ui(&exe_path) {
        Ok(process) => process,
        Err(error) => {
            let _ = server_process.kill();
            let _ = server_process.wait();
            return Err(error);
        }
    };

    let mut server = server_process;
    let ui = ui_process;
    let server_handle = thread::spawn(move || server.wait());
    let ui_handle = thread::spawn(move || ui.wait());

    let _ = server_handle.join();
    let _ = ui_handle.join();

    Ok(())
}

/// The candidate UI process, started through the shell so Windows can grant UIAccess.
struct UiProcess(HANDLE);

// The handle is only waited on and closed by the thread that owns this value.
unsafe impl Send for UiProcess {}

impl UiProcess {
    fn wait(self) {
        unsafe {
            WaitForSingleObject(self.0, INFINITE);
        }
    }
}

impl Drop for UiProcess {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// CreateProcess refuses executables whose manifest requests UIAccess; ShellExecuteEx lets the
/// AppInfo service validate the signature and install location and start ui.exe with UIAccess.
fn start_ui(exe_dir: &Path) -> anyhow::Result<UiProcess> {
    let file = HSTRING::from(exe_dir.join("ui.exe").as_os_str());
    let directory = HSTRING::from(exe_dir.as_os_str());
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("open"),
        lpFile: PCWSTR(file.as_ptr()),
        lpDirectory: PCWSTR(directory.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut info) }
        .map_err(|error| anyhow::anyhow!("Failed to start {}: {}", file, error))?;
    if info.hProcess.is_invalid() {
        anyhow::bail!("Failed to obtain the process handle of {}", file);
    }
    Ok(UiProcess(info.hProcess))
}

/// Spawn a prepared command and forward its stdout and stderr with a component prefix.
fn start_command(command: &mut Command, prefix: &str) -> anyhow::Result<Child> {
    let exe = command.get_program().to_string_lossy().into_owned();
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| anyhow::anyhow!("Failed to start {}: {}", exe, error))?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| anyhow::anyhow!("Failed to capture stdout for {}", exe))?;
    let stdout_reader = BufReader::new(stdout);
    let prefix_stdout = prefix.to_string();
    thread::spawn(move || {
        for line in stdout_reader.lines().map_while(Result::ok) {
            println!("{}: {}", prefix_stdout, line);
        }
    });

    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| anyhow::anyhow!("Failed to capture stderr for {}", exe))?;
    let stderr_reader = BufReader::new(stderr);
    let prefix_stderr = prefix.to_string();
    thread::spawn(move || {
        for line in stderr_reader.lines().map_while(Result::ok) {
            eprintln!("{}: {}", prefix_stderr, line);
        }
    });

    Ok(child)
}
