//! libobs 33.0.3 C API. The structures below correspond to libobs/obs.h.
use std::ffi::{c_char, c_void};
pub type Handle = *mut c_void;
pub type StopFn = unsafe extern "C" fn(Handle, Handle);

#[repr(C)]
pub struct Video {
    pub graphics_module: *const c_char,
    pub fps_num: u32,
    pub fps_den: u32,
    pub base_width: u32,
    pub base_height: u32,
    pub output_width: u32,
    pub output_height: u32,
    pub output_format: i32,
    pub adapter: u32,
    pub gpu_conversion: bool,
    pub colorspace: i32,
    pub range: i32,
    pub scale_type: i32,
}
#[repr(C)]
pub struct Audio {
    pub samples_per_sec: u32,
    pub speakers: i32,
}

#[link(name = "obs", kind = "raw-dylib")]
extern "C" {
    pub fn obs_startup(locale: *const c_char, config: *const c_char, profiler: Handle) -> bool;
    pub fn obs_shutdown();
    pub fn obs_reset_video(info: *mut Video) -> i32;
    pub fn obs_reset_audio(info: *const Audio) -> bool;
    pub fn obs_open_module(module: *mut Handle, path: *const c_char, data: *const c_char) -> i32;
    pub fn obs_init_module(module: Handle) -> bool;
    pub fn obs_post_load_modules();
    pub fn obs_data_create() -> Handle;
    pub fn obs_data_release(data: Handle);
    pub fn obs_data_set_string(data: Handle, key: *const c_char, value: *const c_char);
    pub fn obs_data_set_int(data: Handle, key: *const c_char, value: i64);
    pub fn obs_scene_create_private(name: *const c_char) -> Handle;
    pub fn obs_scene_release(scene: Handle);
    pub fn obs_scene_get_source(scene: Handle) -> Handle;
    pub fn obs_scene_add(scene: Handle, source: Handle) -> Handle;
    pub fn obs_sceneitem_set_bounds_type(item: Handle, kind: i32);
    pub fn obs_sceneitem_set_bounds(item: Handle, size: *const [f32; 2]);
    pub fn obs_source_create(
        id: *const c_char,
        name: *const c_char,
        settings: Handle,
        hotkeys: Handle,
    ) -> Handle;
    pub fn obs_source_release(source: Handle);
    pub fn obs_source_get_width(source: Handle) -> u32;
    pub fn obs_set_output_source(channel: u32, source: Handle);
    pub fn obs_get_video() -> Handle;
    pub fn obs_get_audio() -> Handle;
    pub fn obs_video_encoder_create(
        id: *const c_char,
        name: *const c_char,
        settings: Handle,
        hotkeys: Handle,
    ) -> Handle;
    pub fn obs_audio_encoder_create(
        id: *const c_char,
        name: *const c_char,
        settings: Handle,
        index: usize,
        hotkeys: Handle,
    ) -> Handle;
    pub fn obs_encoder_set_video(encoder: Handle, video: Handle);
    pub fn obs_encoder_set_audio(encoder: Handle, audio: Handle);
    pub fn obs_encoder_release(encoder: Handle);
    pub fn obs_output_create(
        id: *const c_char,
        name: *const c_char,
        settings: Handle,
        hotkeys: Handle,
    ) -> Handle;
    pub fn obs_output_release(output: Handle);
    pub fn obs_output_set_video_encoder(output: Handle, encoder: Handle);
    pub fn obs_output_set_audio_encoder(output: Handle, encoder: Handle, index: usize);
    pub fn obs_output_start(output: Handle) -> bool;
    pub fn obs_output_stop(output: Handle);
    pub fn obs_output_force_stop(output: Handle);
    pub fn obs_output_get_last_error(output: Handle) -> *const c_char;
    pub fn obs_output_get_total_frames(output: Handle) -> i32;
    pub fn obs_output_get_signal_handler(output: Handle) -> Handle;
    pub fn signal_handler_connect(
        handler: Handle,
        signal: *const c_char,
        cb: StopFn,
        param: Handle,
    );
    pub fn signal_handler_disconnect(
        handler: Handle,
        signal: *const c_char,
        cb: StopFn,
        param: Handle,
    );
    pub fn calldata_get_data(data: Handle, key: *const c_char, value: Handle, size: usize) -> bool;
}
