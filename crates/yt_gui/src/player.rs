use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_app as gst_app;
use gstreamer_video as gst_video;
use gstreamer_video::prelude::*;
use iced::widget::image;

static GST_INIT: OnceLock<Result<(), String>> = OnceLock::new();

fn ensure_gstreamer_initialized() -> Result<(), String> {
    GST_INIT
        .get_or_init(|| gst::init().map_err(|err| format!("falha ao iniciar GStreamer: {err}")))
        .clone()
}

#[derive(Debug)]
struct LatestFrame {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    seq: u64,
}

#[derive(Debug)]
pub struct PlayerPollResult {
    pub new_frame: Option<image::Handle>,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub ended: bool,
    pub error: Option<String>,
}

pub struct VideoPlayer {
    playbin: gst::Element,
    frame_slot: Arc<Mutex<Option<LatestFrame>>>,
    last_rendered_seq: u64,
    is_playing: bool,
    is_muted: bool,
    volume: f64,
    position_secs: f64,
    duration_secs: f64,
}

impl VideoPlayer {
    pub fn start(stream_url: &str) -> Result<Self, String> {
        let safe_url = yt_core::validate_stream_url(stream_url).map_err(|err| err.to_string())?;
        ensure_gstreamer_initialized()?;

        let playbin = gst::ElementFactory::make("playbin")
            .property("uri", safe_url)
            .build()
            .map_err(|err| format!("falha ao criar elemento playbin: {err}"))?;

        let video_bin = gst::Bin::new();
        let convert = gst::ElementFactory::make("videoconvert")
            .build()
            .map_err(|err| format!("falha ao criar videoconvert: {err}"))?;

        let appsink = gst_app::AppSink::builder()
            .caps(
                &gst_video::VideoCapsBuilder::new()
                    .format(gst_video::VideoFormat::Rgba)
                    .build(),
            )
            .max_buffers(2)
            .drop(true)
            .sync(true)
            .build();

        let frame_slot: Arc<Mutex<Option<LatestFrame>>> = Arc::new(Mutex::new(None));
        let frame_slot_cb = Arc::clone(&frame_slot);
        let seq_counter = Arc::new(AtomicU64::new(0));

        appsink.set_callbacks(
            gst_app::AppSinkCallbacks::builder()
                .new_sample(move |sink| {
                    let sample = sink.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                    let caps = sample.caps().ok_or(gst::FlowError::Error)?;
                    let info =
                        gst_video::VideoInfo::from_caps(caps).map_err(|_| gst::FlowError::Error)?;
                    let buffer = sample.buffer().ok_or(gst::FlowError::Error)?;
                    let frame = gst_video::VideoFrameRef::from_buffer_ref_readable(buffer, &info)
                        .map_err(|_| gst::FlowError::Error)?;

                    let width = frame.width();
                    let height = frame.height();
                    let stride_i32 = *frame.plane_stride().first().ok_or(gst::FlowError::Error)?;
                    if stride_i32 < 0 {
                        return Err(gst::FlowError::Error);
                    }
                    let stride = stride_i32 as usize;
                    let row_bytes = (width as usize)
                        .checked_mul(4)
                        .ok_or(gst::FlowError::Error)?;
                    if stride < row_bytes {
                        return Err(gst::FlowError::Error);
                    }
                    let total_bytes = row_bytes
                        .checked_mul(height as usize)
                        .ok_or(gst::FlowError::Error)?;
                    let data = frame.plane_data(0).map_err(|_| gst::FlowError::Error)?;

                    let mut pixels = Vec::with_capacity(total_bytes);
                    if stride == row_bytes {
                        let slice = data.get(..total_bytes).ok_or(gst::FlowError::Error)?;
                        pixels.extend_from_slice(slice);
                    } else {
                        for row in 0..height as usize {
                            let start = row.checked_mul(stride).ok_or(gst::FlowError::Error)?;
                            let end = start.checked_add(row_bytes).ok_or(gst::FlowError::Error)?;
                            let row_slice = data.get(start..end).ok_or(gst::FlowError::Error)?;
                            pixels.extend_from_slice(row_slice);
                        }
                    }

                    let seq = seq_counter.fetch_add(1, Ordering::Relaxed) + 1;
                    if let Ok(mut slot) = frame_slot_cb.lock() {
                        *slot = Some(LatestFrame {
                            width,
                            height,
                            pixels,
                            seq,
                        });
                    }

                    Ok(gst::FlowSuccess::Ok)
                })
                .build(),
        );

        video_bin
            .add_many([&convert, appsink.upcast_ref()])
            .map_err(|err| format!("falha ao montar video_bin: {err}"))?;
        convert
            .link(&appsink)
            .map_err(|err| format!("falha ao conectar videoconvert -> appsink: {err}"))?;

        let sink_pad = convert
            .static_pad("sink")
            .ok_or_else(|| "pad sink ausente no videoconvert".to_string())?;
        let ghost_pad = gst::GhostPad::with_target(&sink_pad)
            .map_err(|err| format!("falha ao criar GhostPad: {err}"))?;
        video_bin
            .add_pad(&ghost_pad)
            .map_err(|err| format!("falha ao anexar GhostPad: {err}"))?;

        playbin.set_property("video-sink", &video_bin);
        playbin.set_property("volume", 1.0_f64);
        playbin
            .set_state(gst::State::Playing)
            .map_err(|err| format!("falha ao iniciar reprodução: {err}"))?;

        Ok(Self {
            playbin,
            frame_slot,
            last_rendered_seq: 0,
            is_playing: true,
            is_muted: false,
            volume: 1.0,
            position_secs: 0.0,
            duration_secs: 0.0,
        })
    }

    pub fn is_playing(&self) -> bool {
        self.is_playing
    }

    pub fn is_muted(&self) -> bool {
        self.is_muted
    }

    pub fn volume(&self) -> f64 {
        self.volume
    }

    pub fn position_secs(&self) -> f64 {
        self.position_secs
    }

    pub fn duration_secs(&self) -> f64 {
        self.duration_secs
    }

    pub fn toggle_play_pause(&mut self) {
        if self.is_playing {
            let _ = self.playbin.set_state(gst::State::Paused);
            self.is_playing = false;
        } else {
            let _ = self.playbin.set_state(gst::State::Playing);
            self.is_playing = true;
        }
    }

    pub fn seek_seconds(&mut self, seconds: f64) {
        let clamped = if self.duration_secs > 0.0 {
            seconds.clamp(0.0, self.duration_secs)
        } else {
            seconds.max(0.0)
        };

        let _ = self.playbin.seek_simple(
            gst::SeekFlags::FLUSH | gst::SeekFlags::KEY_UNIT,
            gst::ClockTime::from_mseconds((clamped * 1000.0) as u64),
        );
        self.position_secs = clamped;
    }

    pub fn seek_relative(&mut self, delta_seconds: f64) {
        self.seek_seconds(self.position_secs + delta_seconds);
    }

    pub fn set_volume(&mut self, volume: f64) {
        let clamped = volume.clamp(0.0, 1.0);
        self.volume = clamped;
        self.is_muted = clamped <= 0.001;
        self.playbin.set_property("volume", clamped);
        self.playbin.set_property("mute", self.is_muted);
    }

    pub fn toggle_mute(&mut self) {
        self.is_muted = !self.is_muted;
        self.playbin.set_property("mute", self.is_muted);
    }

    pub fn poll(&mut self) -> PlayerPollResult {
        let mut new_frame = None;
        if let Ok(mut slot) = self.frame_slot.lock() {
            if let Some(frame) = slot.as_ref() {
                if frame.seq > self.last_rendered_seq {
                    if let Some(taken) = slot.take() {
                        self.last_rendered_seq = taken.seq;
                        new_frame = Some(image::Handle::from_rgba(
                            taken.width,
                            taken.height,
                            taken.pixels,
                        ));
                    }
                }
            }
        }

        if let Some(pos) = self.playbin.query_position::<gst::ClockTime>() {
            self.position_secs = pos.mseconds() as f64 / 1000.0;
        }
        if let Some(dur) = self.playbin.query_duration::<gst::ClockTime>() {
            self.duration_secs = dur.mseconds() as f64 / 1000.0;
        }

        let mut ended = false;
        let mut error = None;
        if let Some(bus) = self.playbin.bus() {
            while let Some(msg) = bus.pop() {
                match msg.view() {
                    gst::MessageView::Eos(_) => {
                        let _ = self.playbin.set_state(gst::State::Paused);
                        self.is_playing = false;
                        ended = true;
                    }
                    gst::MessageView::Error(err) => {
                        let _ = self.playbin.set_state(gst::State::Null);
                        self.is_playing = false;
                        error = Some(err.error().to_string());
                    }
                    _ => {}
                }
            }
        }

        PlayerPollResult {
            new_frame,
            position_secs: self.position_secs,
            duration_secs: self.duration_secs,
            ended,
            error,
        }
    }
}

impl Drop for VideoPlayer {
    fn drop(&mut self) {
        let _ = self.playbin.set_state(gst::State::Null);
    }
}

pub fn format_timestamp(seconds: f64) -> String {
    let total = seconds.max(0.0).floor() as u64;
    let hours = total / 3600;
    let minutes = (total % 3600) / 60;
    let secs = total % 60;

    if hours > 0 {
        format!("{hours}:{minutes:02}:{secs:02}")
    } else {
        format!("{minutes:02}:{secs:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_player_timestamps_cleanly() {
        assert_eq!(format_timestamp(0.0), "00:00");
        assert_eq!(format_timestamp(-5.0), "00:00");
        assert_eq!(format_timestamp(75.8), "01:15");
        assert_eq!(format_timestamp(3665.0), "1:01:05");
    }
}
