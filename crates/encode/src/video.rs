use std::ffi::{c_void, CString};
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use ffmpeg_sys_next as ff;
use hindsight_capture::GpuDevice;
use windows::core::Interface;
use windows::Win32::Graphics::Direct3D11::{ID3D11Texture2D, D3D11_BIND_RENDER_TARGET};

use crate::{check, drain, ffi, Converter, Packet, StreamParams};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Codec {
    Av1,
    Hevc,
    H264,
}

#[derive(Clone, Debug)]
pub struct EncoderConfig {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub codec: Codec,
    /// Constant-quality target (lower = better). ~19-23 is visually transparent for games.
    pub cq: u32,
    /// Peak bitrate cap so fast motion can't blow up the buffer.
    pub max_kbps: u32,
    /// Keyframe interval in frames; 0 = one per second. 1 = all-intra (scrub proxy).
    pub gop: u32,
}

/// Constant-frame-rate hardware encoder. Frames are addressed by slot number
/// (pts in units of 1/fps); gaps are filled by re-sending the last frame.
pub struct VideoEncoder {
    ctx: *mut ff::AVCodecContext,
    frames_ref: *mut ff::AVBufferRef,
    device_ref: *mut ff::AVBufferRef,
    frame: *mut ff::AVFrame,
    last: *mut ff::AVFrame,
    has_last: bool,
    pkt: *mut ff::AVPacket,
    gpu: GpuDevice,
    cfg: EncoderConfig,
    pub encoder_name: &'static str,
    progress: Arc<EncoderProgress>,
}

// All FFmpeg/D3D state is only touched by whichever thread owns the encoder.
unsafe impl Send for VideoEncoder {}

/// An encoder counts as working once it has returned this many packets. One
/// that doesn't work may still return one before it stalls.
const STARTED_PACKETS: u64 = 10;

/// How long an encoder gets to start working, counted from its first frame.
/// Frames keep coming at the full rate from then on, and lookahead and
/// B-frames hold packets back by a few dozen of them at most.
const START_WAIT: Duration = Duration::from_secs(4);

/// Encoders that opened on a GPU and then never worked, as (adapter,
/// encoder). Some drivers offer an encoder the hardware doesn't have: Intel's
/// registers an AV1 one on GPUs without AV1 encoding. It opens and takes a
/// few frames. Then it returns nothing, or a single packet that isn't an AV1
/// frame, and the next call fails seconds later or never returns. Opening
/// can't tell, so whoever watches an encoder reports it with
/// `EncoderProgress::distrust`, and `open_best` prefers the others for as
/// long as the process runs.
static DISTRUSTED: Mutex<Vec<(String, &'static str)>> = Mutex::new(Vec::new());

fn is_distrusted(adapter: &str, name: &str) -> bool {
    DISTRUSTED.lock().unwrap().iter().any(|(a, n)| a == adapter && *n == name)
}

/// `prefs` with the codecs that are `distrusted` moved to the end; the order
/// is otherwise kept.
fn trusted_first(prefs: &[Codec], distrusted: impl Fn(Codec) -> bool) -> Vec<Codec> {
    let (bad, good): (Vec<Codec>, Vec<Codec>) = prefs.iter().partition(|&&c| distrusted(c));
    good.into_iter().chain(bad).collect()
}

/// Whether an encoder that has returned `delivered` packets is never going
/// to work: it hasn't started, and it has either failed or had `waited`
/// since its first frame (None before that frame), which is long enough.
fn never_started(delivered: u64, waited: Option<Duration>, failed: bool) -> bool {
    delivered < STARTED_PACKETS && (failed || waited.is_some_and(|w| w >= START_WAIT))
}

/// What an encoder has done since it opened. It is shared with whoever
/// watches the encoder, because the thread that feeds it can't always look
/// for itself: a driver that isn't going to deliver may never return from
/// the call.
pub struct EncoderProgress {
    adapter: String,
    encoder_name: &'static str,
    trusted: bool,
    first_frame: OnceLock<Instant>,
    delivered: AtomicU64,
    failed: AtomicBool,
}

impl EncoderProgress {
    fn new(adapter: &str, encoder_name: &'static str) -> Self {
        Self {
            adapter: adapter.into(),
            encoder_name,
            trusted: !is_distrusted(adapter, encoder_name),
            first_frame: OnceLock::new(),
            delivered: AtomicU64::new(0),
            failed: AtomicBool::new(false),
        }
    }

    pub fn encoder_name(&self) -> &'static str {
        self.encoder_name
    }

    /// False if this encoder had already been reported with `distrust` when
    /// it was opened. It is then the last resort, with nothing to switch to.
    pub fn trusted(&self) -> bool {
        self.trusted
    }

    /// Whether the encoder has returned enough packets to count as working.
    pub fn started(&self) -> bool {
        self.delivered.load(Ordering::Relaxed) >= STARTED_PACKETS
    }

    /// Whether to give up on this encoder: it hasn't started, and it has
    /// either failed or had frames for long enough. Never true once it has
    /// started; when it fails after that, it is an ordinary error.
    pub fn never_started(&self) -> bool {
        let waited = self.first_frame.get().map(|t| t.elapsed());
        never_started(self.delivered.load(Ordering::Relaxed), waited, self.failed.load(Ordering::Relaxed))
    }

    /// Report that this encoder never worked, so `open_best` prefers the
    /// others from now on.
    pub fn distrust(&self) {
        let mut distrusted = DISTRUSTED.lock().unwrap();
        if !distrusted.iter().any(|(a, n)| *a == self.adapter && *n == self.encoder_name) {
            distrusted.push((self.adapter.clone(), self.encoder_name));
        }
    }
}

fn encoder_name(vendor_id: u32, codec: Codec) -> &'static str {
    match (vendor_id, codec) {
        (0x10DE, Codec::Av1) => "av1_nvenc",
        (0x10DE, Codec::Hevc) => "hevc_nvenc",
        (0x10DE, Codec::H264) => "h264_nvenc",
        (0x1002, Codec::Av1) => "av1_amf",
        (0x1002, Codec::Hevc) => "hevc_amf",
        (0x1002, Codec::H264) => "h264_amf",
        // Intel and anything else: Media Foundation hardware MFTs.
        (_, Codec::Av1) => "av1_mf",
        (_, Codec::Hevc) => "hevc_mf",
        (_, Codec::H264) => "h264_mf",
    }
}

impl VideoEncoder {
    /// Try codecs best-first and return the first that opens on this GPU.
    /// Encoders reported with `distrust` come last: still better than not
    /// recording at all, and it gives one another go if nothing else opens.
    pub fn open_best(gpu: &GpuDevice, cfg: &EncoderConfig, prefs: &[Codec]) -> Result<Self> {
        let mut errors = Vec::new();
        for codec in trusted_first(prefs, |c| is_distrusted(&gpu.adapter_name, encoder_name(gpu.vendor_id, c))) {
            match Self::new(gpu, EncoderConfig { codec, ..cfg.clone() }) {
                Ok(e) => return Ok(e),
                Err(e) => errors.push(format!("{codec:?}: {e:#}")),
            }
        }
        bail!("no hardware encoder could be opened: {}", errors.join("; "))
    }

    pub fn new(gpu: &GpuDevice, cfg: EncoderConfig) -> Result<Self> {
        let name = encoder_name(gpu.vendor_id, cfg.codec);
        unsafe {
            let mut enc = Self {
                ctx: ptr::null_mut(),
                frames_ref: ptr::null_mut(),
                device_ref: ptr::null_mut(),
                frame: ff::av_frame_alloc(),
                last: ff::av_frame_alloc(),
                has_last: false,
                pkt: ff::av_packet_alloc(),
                gpu: gpu.clone(),
                cfg: cfg.clone(),
                encoder_name: name,
                progress: Arc::new(EncoderProgress::new(&gpu.adapter_name, name)),
            };

            // Hand our D3D11 device to FFmpeg so its frames live on the same GPU
            // as the capture textures.
            enc.device_ref = ff::av_hwdevice_ctx_alloc(ff::AVHWDeviceType::AV_HWDEVICE_TYPE_D3D11VA);
            let devctx = (*enc.device_ref).data as *mut ff::AVHWDeviceContext;
            let d3d = (*devctx).hwctx as *mut ffi::AVD3D11VADeviceContext;
            (*d3d).device = gpu.device.clone().into_raw();
            check(ff::av_hwdevice_ctx_init(enc.device_ref), "av_hwdevice_ctx_init")?;

            enc.frames_ref = ff::av_hwframe_ctx_alloc(enc.device_ref);
            let fc = (*enc.frames_ref).data as *mut ff::AVHWFramesContext;
            (*fc).format = ff::AVPixelFormat::AV_PIX_FMT_D3D11;
            (*fc).sw_format = ff::AVPixelFormat::AV_PIX_FMT_NV12;
            (*fc).width = cfg.width as i32;
            (*fc).height = cfg.height as i32;
            (*fc).initial_pool_size = 0; // pooled individual textures, recycled
            let fh = (*fc).hwctx as *mut ffi::AVD3D11VAFramesContext;
            (*fh).BindFlags = D3D11_BIND_RENDER_TARGET.0 as u32; // video processor output
            check(ff::av_hwframe_ctx_init(enc.frames_ref), "av_hwframe_ctx_init")?;

            let cname = CString::new(name)?;
            let codec = ff::avcodec_find_encoder_by_name(cname.as_ptr());
            if codec.is_null() {
                bail!("{name} not available in this FFmpeg build");
            }
            enc.ctx = ff::avcodec_alloc_context3(codec);
            let c = &mut *enc.ctx;
            c.width = cfg.width as i32;
            c.height = cfg.height as i32;
            c.pix_fmt = ff::AVPixelFormat::AV_PIX_FMT_D3D11;
            c.sw_pix_fmt = ff::AVPixelFormat::AV_PIX_FMT_NV12;
            c.time_base = ff::AVRational { num: 1, den: cfg.fps as i32 };
            c.framerate = ff::AVRational { num: cfg.fps as i32, den: 1 };
            // 1 s keyframes => precise, instant clip cuts.
            c.gop_size = if cfg.gop > 0 { cfg.gop as i32 } else { cfg.fps as i32 };
            c.max_b_frames = if cfg.gop == 1 { 0 } else { 2 };
            c.bit_rate = 0;
            c.rc_max_rate = cfg.max_kbps as i64 * 1000;
            c.rc_buffer_size = (cfg.max_kbps as i64 * 1000 * 2) as i32;
            c.color_range = ff::AVColorRange::AVCOL_RANGE_MPEG;
            c.color_primaries = ff::AVColorPrimaries::AVCOL_PRI_BT709;
            c.color_trc = ff::AVColorTransferCharacteristic::AVCOL_TRC_BT709;
            c.colorspace = ff::AVColorSpace::AVCOL_SPC_BT709;
            c.flags |= ff::AV_CODEC_FLAG_GLOBAL_HEADER as i32;
            c.hw_frames_ctx = ff::av_buffer_ref(enc.frames_ref);

            // Pixels per second decides how much encoder effort fits in real time
            // (p5 handles ~4K60; 4K240 needs p1).
            let pixel_rate = cfg.width as f64 * cfg.height as f64 * cfg.fps as f64;
            let preset = if cfg.gop == 1 {
                "p1"
            } else if pixel_rate <= 5.5e8 {
                "p5"
            } else if pixel_rate <= 1.1e9 {
                "p3"
            } else if pixel_rate <= 1.5e9 {
                "p2"
            } else {
                "p1"
            };
            let opts: Vec<(&str, String)> = if name.ends_with("_nvenc") {
                vec![
                    ("preset", preset.into()),
                    ("tune", "hq".into()),
                    ("rc", "vbr".into()),
                    ("cq", cfg.cq.to_string()),
                    ("spatial-aq", "1".into()),
                    ("b_ref_mode", if cfg.gop == 1 { "disabled" } else { "middle" }.into()),
                    ("forced-idr", "1".into()),
                ]
            } else if name.ends_with("_amf") {
                vec![
                    ("quality", "quality".into()),
                    ("rc", "qvbr".into()),
                    ("qvbr_quality_level", cfg.cq.to_string()),
                ]
            } else {
                vec![("hw_encoding", "1".into()), ("rate_control", "quality".into())]
            };
            let mut opts = opts;
            if let Ok(extra) = std::env::var("HINDSIGHT_ENC_OPTS") {
                for kv in extra.split(',').filter(|s| !s.is_empty()) {
                    if let Some((k, v)) = kv.split_once('=') {
                        opts.push((Box::leak(k.to_string().into_boxed_str()), v.to_string()));
                    }
                }
            }
            for (k, v) in &opts {
                let (k, v) = (CString::new(*k)?, CString::new(v.as_str())?);
                ff::av_opt_set(c.priv_data, k.as_ptr(), v.as_ptr(), 0);
            }

            check(ff::avcodec_open2(enc.ctx, codec, ptr::null_mut()), name)?;
            Ok(enc)
        }
    }

    pub fn config(&self) -> &EncoderConfig {
        &self.cfg
    }

    pub fn params(&self) -> Result<StreamParams> {
        unsafe { StreamParams::from_ctx(self.ctx, "Video") }
    }

    pub fn has_frame(&self) -> bool {
        self.has_last
    }

    /// For watching this encoder from another thread.
    pub fn progress(&self) -> Arc<EncoderProgress> {
        self.progress.clone()
    }

    /// A converter that turns capture textures into encoder-ready frames. Lives
    /// on the capture thread so the encoder thread never shares a lock with it.
    pub fn frame_source(&self) -> FrameSource {
        FrameSource {
            frames_ref: unsafe { ff::av_buffer_ref(self.frames_ref) },
            gpu: self.gpu.clone(),
            cfg: self.cfg.clone(),
            converter: None,
        }
    }

    /// Encode a converted frame as frame `slot`.
    pub fn encode(&mut self, frame: HwFrame, slot: i64, out: &mut dyn FnMut(Packet)) -> Result<()> {
        unsafe {
            ff::av_frame_unref(self.last);
            ff::av_frame_ref(self.last, frame.0);
            self.has_last = true;
            ff::av_frame_move_ref(self.frame, frame.0);
            self.send(slot, out)
        }
    }

    /// Re-send the previous frame as frame `slot` (screen didn't change).
    pub fn repeat(&mut self, slot: i64, out: &mut dyn FnMut(Packet)) -> Result<()> {
        if !self.has_last {
            return Ok(());
        }
        unsafe {
            ff::av_frame_ref(self.frame, self.last);
            self.send(slot, out)
        }
    }

    unsafe fn send(&mut self, slot: i64, out: &mut dyn FnMut(Packet)) -> Result<()> {
        (*self.frame).pts = slot;
        // Noted before the call, which may not come back.
        let progress = &*self.progress;
        progress.first_frame.get_or_init(Instant::now);
        let r = ff::avcodec_send_frame(self.ctx, self.frame);
        ff::av_frame_unref(self.frame);
        let r = check(r, "avcodec_send_frame").and_then(|()| {
            drain(self.ctx, self.pkt, &mut |p| {
                progress.delivered.fetch_add(1, Ordering::Relaxed);
                out(p)
            })
        });
        if r.is_err() {
            progress.failed.store(true, Ordering::Relaxed);
        }
        r
    }

    pub fn flush(&mut self, out: &mut dyn FnMut(Packet)) -> Result<()> {
        unsafe {
            ff::avcodec_send_frame(self.ctx, ptr::null());
            drain(self.ctx, self.pkt, out)
        }
    }
}

/// An NV12 D3D11 frame from the encoder's pool, ready for `VideoEncoder::encode`.
pub struct HwFrame(*mut ff::AVFrame);

unsafe impl Send for HwFrame {}

impl Drop for HwFrame {
    fn drop(&mut self) {
        unsafe { ff::av_frame_free(&mut self.0) }
    }
}

pub struct FrameSource {
    frames_ref: *mut ff::AVBufferRef,
    gpu: GpuDevice,
    cfg: EncoderConfig,
    converter: Option<Converter>,
}

unsafe impl Send for FrameSource {}

impl Clone for FrameSource {
    fn clone(&self) -> Self {
        Self {
            frames_ref: unsafe { ff::av_buffer_ref(self.frames_ref) },
            gpu: self.gpu.clone(),
            cfg: self.cfg.clone(),
            converter: None,
        }
    }
}

impl FrameSource {
    /// GPU-convert (BGRA -> NV12, scaled to the encoder size) one captured texture.
    pub fn convert(&mut self, src: &ID3D11Texture2D, src_w: u32, src_h: u32) -> Result<HwFrame> {
        unsafe {
            if self.converter.as_ref().map(|c| c.input_size()) != Some((src_w, src_h)) {
                self.converter = Some(Converter::new(
                    &self.gpu.device, &self.gpu.context, src_w, src_h, self.cfg.width, self.cfg.height, self.cfg.fps,
                )?);
            }
            let frame = HwFrame(ff::av_frame_alloc());
            check(ff::av_hwframe_get_buffer(self.frames_ref, frame.0, 0), "av_hwframe_get_buffer")?;
            let raw = (*frame.0).data[0] as *mut c_void;
            let index = (*frame.0).data[1] as usize as u32;
            let dst = ID3D11Texture2D::from_raw_borrowed(&raw).context("null hw frame texture")?;
            self.converter.as_mut().unwrap().convert(src, dst, index)?;
            Ok(frame)
        }
    }
}

impl Drop for FrameSource {
    fn drop(&mut self) {
        self.converter = None;
        unsafe { ff::av_buffer_unref(&mut self.frames_ref) }
    }
}

impl Drop for VideoEncoder {
    fn drop(&mut self) {
        unsafe {
            ff::avcodec_free_context(&mut self.ctx);
            ff::av_frame_free(&mut self.frame);
            ff::av_frame_free(&mut self.last);
            ff::av_packet_free(&mut self.pkt);
            ff::av_buffer_unref(&mut self.frames_ref);
            ff::av_buffer_unref(&mut self.device_ref);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG: Option<Duration> = Some(Duration::from_secs(60));

    #[test]
    fn an_encoder_that_fails_before_it_starts_never_started() {
        assert!(never_started(0, Some(Duration::from_millis(30)), true));
        // Even one that failed on its very first frame.
        assert!(never_started(0, Some(Duration::ZERO), true));
        // Intel's AV1 encoder on a GPU without AV1 encoding, when it does
        // come back: one packet, six seconds in the next call, an error.
        assert!(never_started(1, Some(Duration::from_secs(6)), true));
    }

    #[test]
    fn a_silent_encoder_is_given_up_on_only_after_the_wait() {
        // Still filling its lookahead.
        assert!(!never_started(0, Some(Duration::from_millis(700)), false));
        assert!(!never_started(0, Some(START_WAIT - Duration::from_millis(1)), false));
        // The same encoder when it doesn't come back: nothing, or that one
        // packet, and then silence.
        assert!(never_started(0, Some(START_WAIT), false));
        assert!(never_started(1, Some(START_WAIT), false));
        assert!(never_started(STARTED_PACKETS - 1, LONG, false));
    }

    #[test]
    fn an_encoder_with_no_frame_yet_is_not_given_up_on() {
        // Nothing was captured yet, which is not the encoder's doing.
        assert!(!never_started(0, None, false));
    }

    #[test]
    fn an_encoder_that_has_started_is_never_given_up_on() {
        assert!(!never_started(STARTED_PACKETS, LONG, true));
        assert!(!never_started(STARTED_PACKETS, LONG, false));
        assert!(!never_started(9_990, LONG, true));
    }

    #[test]
    fn progress_follows_what_the_encoder_did() {
        let p = EncoderProgress::new("progress test adapter", "h264_mf");
        assert!(p.trusted());
        assert!(!p.never_started());
        p.first_frame.get_or_init(Instant::now);
        assert!(!p.never_started());
        p.delivered.fetch_add(1, Ordering::Relaxed);
        p.failed.store(true, Ordering::Relaxed);
        assert!(!p.started());
        assert!(p.never_started());
        p.delivered.fetch_add(STARTED_PACKETS - 1, Ordering::Relaxed);
        assert!(p.started());
        assert!(!p.never_started());
    }

    #[test]
    fn a_distrusted_encoder_is_remembered_for_its_adapter_only() {
        let p = EncoderProgress::new("distrust test adapter", "av1_mf");
        p.distrust();
        p.distrust();
        assert!(p.trusted(), "it was fine when it opened");
        assert!(!EncoderProgress::new("distrust test adapter", "av1_mf").trusted());
        assert!(EncoderProgress::new("distrust test adapter", "hevc_mf").trusted());
        assert!(EncoderProgress::new("another test adapter", "av1_mf").trusted());
        let listed = DISTRUSTED.lock().unwrap().iter().filter(|(a, _)| a == "distrust test adapter").count();
        assert_eq!(listed, 1);
    }

    #[test]
    fn distrusted_codecs_are_tried_last_in_their_order() {
        use Codec::*;
        let prefs = [Av1, Hevc, H264];
        assert_eq!(trusted_first(&prefs, |_| false), prefs);
        assert_eq!(trusted_first(&prefs, |c| c == Av1), [Hevc, H264, Av1]);
        assert_eq!(trusted_first(&prefs, |c| c != H264), [H264, Av1, Hevc]);
        // Nothing left to prefer: the original order stands, so recording is
        // still attempted.
        assert_eq!(trusted_first(&prefs, |_| true), prefs);
        assert_eq!(trusted_first(&[H264], |_| true), [H264]);
    }
}
