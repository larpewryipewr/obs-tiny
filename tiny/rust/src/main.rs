#![windows_subsystem = "windows"]
mod ffi;
mod recorder;

use std::{
    env,
    ffi::{OsStr, OsString},
    fs,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::PathBuf,
    ptr::{null, null_mut},
    sync::mpsc::{self, Receiver, Sender},
    thread::{self, JoinHandle},
};
use windows_sys::Win32::{
    Foundation::*,
    System::{Com::CoTaskMemFree, LibraryLoader::GetModuleHandleW},
    UI::{
        Controls::{IsDlgButtonChecked, BST_CHECKED},
        Input::KeyboardAndMouse::EnableWindow,
        Shell::{FOLDERID_Videos, SHGetKnownFolderPath, ShellExecuteW},
        WindowsAndMessaging::*,
    },
};

fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}

fn videos() -> Result<PathBuf, String> {
    unsafe {
        let mut path = null_mut();
        if SHGetKnownFolderPath(&FOLDERID_Videos, 0x4000, null_mut(), &mut path) < 0 {
            return Err("Не удалось открыть системную папку видео.".into());
        }
        let mut len = 0;
        while *path.add(len) != 0 {
            len += 1;
        }
        let dir = PathBuf::from(OsString::from_wide(std::slice::from_raw_parts(path, len)));
        CoTaskMemFree(path.cast());
        Ok(dir.join("OBS Tiny"))
    }
}

struct Job {
    stop: Sender<()>,
    messages: Receiver<String>,
    task: JoinHandle<Result<PathBuf, String>>,
}
struct App {
    dir: PathBuf,
    job: Option<Job>,
    closing: bool,
}
impl App {
    unsafe fn start(&mut self, win: HWND) {
        let (stop, requests) = mpsc::channel();
        let (notify, messages) = mpsc::channel();
        let dir = self.dir.clone();
        let mic = IsDlgButtonChecked(win, 104) == BST_CHECKED;
        let task = thread::spawn(move || recorder::record(&dir, mic, false, requests, notify));
        self.job = Some(Job {
            stop,
            messages,
            task,
        });
        SetDlgItemTextW(win, 103, wide("Подготовка записи…").as_ptr());
        SetDlgItemTextW(win, 1001, wide("Остановить").as_ptr());
        EnableWindow(GetDlgItem(win, 104), 0);
    }
    unsafe fn stop(&self, win: HWND) {
        if let Some(job) = &self.job {
            let _ = job.stop.send(());
            EnableWindow(GetDlgItem(win, 1001), 0);
            SetDlgItemTextW(win, 103, wide("Завершение записи…").as_ptr());
        }
    }
    unsafe fn poll(&mut self, win: HWND) {
        let Some(job) = &self.job else { return };
        for msg in job.messages.try_iter() {
            SetDlgItemTextW(win, 103, wide(msg).as_ptr());
        }
        if !job.task.is_finished() {
            return;
        }
        let job = self.job.take().unwrap();
        match job
            .task
            .join()
            .unwrap_or_else(|_| Err("Запись прервана.".into()))
        {
            Ok(p) => {
                SetDlgItemTextW(
                    win,
                    103,
                    wide(format!(
                        "Сохранено   ·   {}",
                        p.file_name().unwrap().to_string_lossy()
                    ))
                    .as_ptr(),
                );
            }
            Err(e) => {
                SetDlgItemTextW(win, 103, wide("Запись остановлена").as_ptr());
                MessageBoxW(
                    win,
                    wide(e).as_ptr(),
                    wide("OBS Tiny Rust").as_ptr(),
                    MB_ICONERROR,
                );
            }
        }
        if self.closing {
            EndDialog(win, 0);
            return;
        }
        SetDlgItemTextW(win, 1001, wide("Начать запись").as_ptr());
        EnableWindow(GetDlgItem(win, 1001), 1);
        EnableWindow(GetDlgItem(win, 104), 1);
    }
}
unsafe extern "system" fn dialog(win: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> isize {
    if msg == WM_INITDIALOG {
        SetWindowLongPtrW(win, GWLP_USERDATA, lp);
        SetTimer(win, 1, 150, None);
        return 1;
    }
    let app = GetWindowLongPtrW(win, GWLP_USERDATA) as *mut App;
    if app.is_null() {
        return 0;
    }
    match (msg, (wp & 0xffff) as i32) {
        (WM_COMMAND, 1001) => {
            if (*app).job.is_none() {
                (*app).start(win);
            } else {
                (*app).stop(win);
            }
        }
        (WM_COMMAND, 1002) => {
            let path = &(*app).dir;
            if fs::create_dir_all(path).is_err()
                || ShellExecuteW(
                    win,
                    wide("open").as_ptr(),
                    wide(path).as_ptr(),
                    null(),
                    null(),
                    SW_SHOWNORMAL,
                ) as usize
                    <= 32
            {
                MessageBoxW(
                    win,
                    wide(path).as_ptr(),
                    wide("Папка записей").as_ptr(),
                    MB_ICONINFORMATION,
                );
            }
        }
        (WM_TIMER, _) => (*app).poll(win),
        (WM_CLOSE, _) | (WM_COMMAND, IDCANCEL) => {
            if (*app).job.is_some() {
                (*app).closing = true;
                (*app).stop(win);
            } else {
                EndDialog(win, 0);
            }
        }
        _ => return 0,
    }
    1
}
fn run() -> Result<(), String> {
    let exe = env::current_exe().map_err(|e| e.to_string())?;
    let smoke = env::args_os().nth(1).as_deref() == Some(OsStr::new("--self-test"));
    let dir = if smoke {
        env::args_os()
            .nth(2)
            .map(PathBuf::from)
            .map(std::path::absolute)
            .transpose()
            .map_err(|e| e.to_string())?
    } else {
        None
    };
    env::set_current_dir(exe.parent().unwrap()).map_err(|e| e.to_string())?;
    if smoke {
        let (keep_alive, stop) = mpsc::channel();
        let (status, messages) = mpsc::channel();
        let result = recorder::record(&dir.unwrap_or(videos()?), false, true, stop, status);
        drop(keep_alive);
        for msg in messages {
            println!("{msg}");
        }
        println!("{}", result?.display());
    } else {
        let mut app = App {
            dir: videos()?,
            job: None,
            closing: false,
        };
        let res = unsafe {
            DialogBoxParamW(
                GetModuleHandleW(null()),
                101usize as *const u16,
                null_mut(),
                Some(dialog),
                (&mut app as *mut App) as isize,
            )
        };
        if res == -1 {
            return Err(std::io::Error::last_os_error().to_string());
        }
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        if !env::args_os().any(|a| a == "--self-test") {
            unsafe {
                MessageBoxW(
                    null_mut(),
                    wide(e).as_ptr(),
                    wide("OBS Tiny Rust").as_ptr(),
                    MB_ICONERROR,
                );
            }
        }
        std::process::exit(1);
    }
}
