use crate::ffi::*;
use std::{
    ffi::{CStr, CString},
    fs::{self, OpenOptions},
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicI32, Ordering},
        mpsc::{Receiver, Sender, TryRecvError},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::{
    Foundation::POINT,
    Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFOEXW, MONITOR_DEFAULTTOPRIMARY},
};

const WIDTH: u32 = 832;
const HEIGHT: u32 = 468;
const RUNNING: i32 = i32::MIN;
type Result<T> = std::result::Result<T, String>;

struct Ref(Handle, unsafe extern "C" fn(Handle));
impl Ref {
    fn new(raw: Handle, release: unsafe extern "C" fn(Handle), name: &str) -> Result<Self> {
        if raw.is_null() {
            Err(format!("Не удалось создать {name}."))
        } else {
            Ok(Self(raw, release))
        }
    }
}
impl Drop for Ref {
    fn drop(&mut self) {
        unsafe { (self.1)(self.0) }
    }
}

fn settings() -> Result<Ref> {
    Ref::new(
        unsafe { obs_data_create() },
        obs_data_release,
        "настройки OBS",
    )
}
struct Context;
impl Drop for Context {
    fn drop(&mut self) {
        unsafe {
            for channel in 0..3 {
                obs_set_output_source(channel, null_mut());
            }
            obs_shutdown();
        }
    }
}

fn load_module(name: &str) -> Result<()> {
    let path = CString::new(format!("../../core/{name}/{name}.dll")).unwrap();
    let data = CString::new(format!("../../core/{name}/data")).unwrap();
    let mut module = null_mut();
    unsafe {
        if obs_open_module(&mut module, path.as_ptr(), data.as_ptr()) != 0
            || !obs_init_module(module)
        {
            return Err(format!("Не удалось загрузить модуль {name}."));
        }
    }
    Ok(())
}

fn initialize(microphone: bool, test_pattern: bool) -> Result<(Context, Ref)> {
    unsafe {
        if !obs_startup(c"en-US".as_ptr(), null(), null_mut()) {
            return Err("Не удалось запустить libobs.".into());
        }
        let context = Context;
        let mut video = Video {
            graphics_module: c"libobs-d3d11".as_ptr(),
            fps_num: 24,
            fps_den: 1,
            base_width: WIDTH,
            base_height: HEIGHT,
            output_width: WIDTH,
            output_height: HEIGHT,
            output_format: 2,
            adapter: 0,
            gpu_conversion: true,
            colorspace: 2,
            range: 1,
            scale_type: 3,
        }; // NV12, Rec.709, limited range, bilinear
        let status = obs_reset_video(&mut video);
        if status != 0 {
            return Err(format!(
                "Direct3D 11 не запустился (код {status}). Проверьте драйвер графики."
            ));
        }
        if !obs_reset_audio(&Audio {
            samples_per_sec: 48000,
            speakers: 2,
        }) {
            return Err("Не удалось настроить звук 48 кГц.".into());
        }
        for module in [
            "obs-ffmpeg",
            "obs-x264",
            "win-wasapi",
            if test_pattern {
                "image-source"
            } else {
                "win-capture"
            },
        ] {
            load_module(module)?;
        }
        let _ = load_module("obs-qsv11"); // Optional on machines without a supported Intel GPU.
        obs_post_load_modules();

        let scene = Ref::new(
            obs_scene_create_private(c"Tiny".as_ptr()),
            obs_scene_release,
            "сцену",
        )?;
        let data = settings()?;
        let id = if test_pattern {
            obs_data_set_int(data.0, c"color".as_ptr(), 0xff627acc);
            c"color_source_v3"
        } else {
            let primary = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
            let mut monitor: MONITORINFOEXW = std::mem::zeroed();
            monitor.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(primary, &mut monitor.monitorInfo) == 0 {
                return Err("Основной экран недоступен.".into());
            }
            let end = monitor
                .szDevice
                .iter()
                .position(|&w| w == 0)
                .unwrap_or(monitor.szDevice.len());
            let name = CString::new(String::from_utf16_lossy(&monitor.szDevice[..end])).unwrap();
            obs_data_set_string(data.0, c"monitor_id".as_ptr(), name.as_ptr());
            c"monitor_capture"
        };
        let capture = Ref::new(
            obs_source_create(id.as_ptr(), c"Screen".as_ptr(), data.0, null_mut()),
            obs_source_release,
            "захват экрана",
        )?;
        let item = obs_scene_add(scene.0, capture.0);
        if item.is_null() {
            return Err("Не удалось добавить экран в сцену.".into());
        }
        obs_sceneitem_set_bounds_type(item, 2); // OBS_BOUNDS_SCALE_INNER preserves aspect ratio.
        obs_sceneitem_set_bounds(item, &[WIDTH as f32, HEIGHT as f32]);
        obs_set_output_source(0, obs_scene_get_source(scene.0));

        let audio_settings = settings()?;
        obs_data_set_string(audio_settings.0, c"device_id".as_ptr(), c"default".as_ptr());
        let sources = [
            (1, c"wasapi_output_capture", c"Desktop"),
            (2, c"wasapi_input_capture", c"Mic"),
        ];
        for (channel, id, name) in sources.into_iter().take(if microphone { 2 } else { 1 }) {
            let source = Ref::new(
                obs_source_create(id.as_ptr(), name.as_ptr(), audio_settings.0, null_mut()),
                obs_source_release,
                "аудиоустройство",
            )?;
            obs_set_output_source(channel, source.0);
        }
        // The channel owns the scene. The scene owns the capture source.
        Ok((context, capture))
    }
}

unsafe extern "C" fn stopped(param: Handle, data: Handle) {
    let mut code: i64 = -1;
    calldata_get_data(
        data,
        c"code".as_ptr(),
        (&mut code as *mut i64).cast(),
        size_of::<i64>(),
    );
    (*(param as *const AtomicI32)).store(code as i32, Ordering::Release);
}

struct Recording {
    output: Ref,
    stop_code: Box<AtomicI32>,
}
impl Recording {
    fn start(path: &Path, qsv: bool) -> Result<Self> {
        unsafe {
            let video_cfg = settings()?;
            if qsv {
                obs_data_set_string(video_cfg.0, c"rate_control".as_ptr(), c"CBR".as_ptr());
                obs_data_set_int(video_cfg.0, c"bitrate".as_ptr(), 1800);
            } else {
                obs_data_set_string(video_cfg.0, c"rate_control".as_ptr(), c"CRF".as_ptr());
                obs_data_set_string(video_cfg.0, c"preset".as_ptr(), c"ultrafast".as_ptr());
                obs_data_set_int(video_cfg.0, c"crf".as_ptr(), 26);
            }
            let id = if qsv { c"obs_qsv11_v2" } else { c"obs_x264" };
            let video = Ref::new(
                obs_video_encoder_create(id.as_ptr(), c"Video".as_ptr(), video_cfg.0, null_mut()),
                obs_encoder_release,
                "видеокодировщик",
            )?;
            let audio_cfg = settings()?;
            obs_data_set_int(audio_cfg.0, c"bitrate".as_ptr(), 96);
            let audio = Ref::new(
                obs_audio_encoder_create(
                    c"ffmpeg_aac".as_ptr(),
                    c"Audio".as_ptr(),
                    audio_cfg.0,
                    0,
                    null_mut(),
                ),
                obs_encoder_release,
                "AAC",
            )?;
            let out_cfg = settings()?;
            let path =
                CString::new(path.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
            obs_data_set_string(out_cfg.0, c"path".as_ptr(), path.as_ptr());
            let output = Ref::new(
                obs_output_create(
                    c"ffmpeg_muxer".as_ptr(),
                    c"MKV".as_ptr(),
                    out_cfg.0,
                    null_mut(),
                ),
                obs_output_release,
                "запись MKV",
            )?;
            obs_encoder_set_video(video.0, obs_get_video());
            obs_encoder_set_audio(audio.0, obs_get_audio());
            obs_output_set_video_encoder(output.0, video.0);
            obs_output_set_audio_encoder(output.0, audio.0, 0);
            let rec = Recording {
                output,
                stop_code: Box::new(AtomicI32::new(RUNNING)),
            };
            signal_handler_connect(
                obs_output_get_signal_handler(rec.output.0),
                c"stop".as_ptr(),
                stopped,
                rec.param(),
            );
            if !obs_output_start(rec.output.0) {
                return Err(rec.error());
            }
            Ok(rec)
        }
    }
    fn param(&self) -> Handle {
        (&*self.stop_code as *const AtomicI32).cast_mut().cast()
    }
    fn code(&self) -> i32 {
        self.stop_code.load(Ordering::Acquire)
    }
    fn error(&self) -> String {
        let err = unsafe { obs_output_get_last_error(self.output.0) };
        if !err.is_null() {
            let msg = unsafe { CStr::from_ptr(err) }.to_string_lossy();
            if !msg.is_empty() {
                return msg.into_owned();
            }
        }
        "Не удалось записать файл. Проверьте свободное место и доступ к папке.".into()
    }
}
impl Drop for Recording {
    fn drop(&mut self) {
        unsafe {
            signal_handler_disconnect(
                obs_output_get_signal_handler(self.output.0),
                c"stop".as_ptr(),
                stopped,
                self.param(),
            );
        }
    }
}

fn new_file(dir: &Path) -> Result<PathBuf> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_millis();
    for suffix in 0..100 {
        let p = dir.join(format!("OBS-Tiny-{time}-{suffix}.mkv"));
        match OpenOptions::new().create_new(true).write(true).open(&p) {
            Ok(_) => return Ok(p),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("Не удалось выбрать свободное имя файла.".into())
}

pub fn record(
    dir: &Path,
    microphone: bool,
    test: bool,
    stop: Receiver<()>,
    status: Sender<String>,
) -> Result<PathBuf> {
    let (_context, capture) = initialize(microphone, test)?;
    let ready = Instant::now();
    while unsafe { obs_source_get_width(capture.0) } == 0 {
        if ready.elapsed() > Duration::from_secs(8) {
            return Err("Нет кадров с основного экрана. Проверьте драйвер или выберите другой метод захвата в Classic.".into());
        }
        thread::sleep(Duration::from_millis(80));
    }
    let path = new_file(dir)?;
    let (rec, encoder) = match Recording::start(&path, true) {
        Ok(rec) => (rec, "Intel Quick Sync"),
        Err(_) => match Recording::start(&path, false) {
            Ok(rec) => (rec, "x264"),
            Err(e) => {
                if fs::metadata(&path).is_ok_and(|m| m.len() == 0) {
                    let _ = fs::remove_file(&path);
                }
                return Err(e);
            }
        },
    };
    let _ = status.send(format!("Идёт запись   ·   {encoder}"));
    let start = Instant::now();
    let mut stop_time = None;
    while rec.code() == RUNNING {
        if stop_time.is_none()
            && (!matches!(stop.try_recv(), Err(TryRecvError::Empty))
                || (test && start.elapsed() >= Duration::from_secs(3)))
        {
            unsafe { obs_output_stop(rec.output.0) };
            stop_time = Some(Instant::now());
        }
        if stop_time.is_some_and(|t| t.elapsed() > Duration::from_secs(8)) {
            unsafe { obs_output_force_stop(rec.output.0) };
            stop_time = Some(Instant::now());
        }
        thread::sleep(Duration::from_millis(50));
    }
    if rec.code() != 0 || unsafe { obs_output_get_total_frames(rec.output.0) } == 0 {
        return Err(rec.error());
    }
    if !fs::metadata(&path).is_ok_and(|m| m.len() > 0) {
        return Err("Файл записи пуст.".into());
    }
    Ok(path)
}
