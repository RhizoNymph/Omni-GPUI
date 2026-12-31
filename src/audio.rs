//! Render one bar with a deterministic clock. All hosts play the same mono samples.
use omni::media::{Pattern, Voice};
use std::f32::consts::TAU;
const RATE: u32 = 24000;

pub fn mix(pattern: &Pattern, bpm: i32) -> Vec<f32> {
    let frames = (RATE * 240) as usize / bpm.clamp(30, 300) as usize;
    let mut out = vec![0.; frames];
    let solo = pattern.tracks.iter().any(|t| t.solo);
    for track in &pattern.tracks {
        if track.mute || (solo && !track.solo) || track.level == 0 {
            continue;
        }
        let mut noise = 42u32;
        let mut prev = 0.;
        let voice: Vec<f32> = (0..RATE / 3)
            .map(|n| {
                let t = n as f32 / RATE as f32;
                noise = noise.wrapping_mul(1664525).wrapping_add(1013904223);
                let rand = noise as f32 / 2147483648. - 1.;
                let high = rand - prev;
                prev = rand;
                let tone = match track.voice {
                    Voice::Kick => {
                        (TAU * (50. * t + 4. * (1. - (-45. * t).exp()))).sin() * (-17. * t).exp()
                    }
                    Voice::Snare => {
                        (rand * 0.62 + (TAU * 184. * t).sin() * 0.32) * (-23. * t).exp()
                    }
                    Voice::Hat => high * 0.43 * (-62. * t).exp(),
                    Voice::Bass => {
                        ((TAU * 82.4 * t).sin() + 0.2 * (TAU * 164.8 * t).sin()) * (-10. * t).exp()
                    }
                };
                tone * (n as f32 / 36.).min(1.)
                    * ((RATE / 3 - n) as f32 / 300.).min(1.)
                    * f32::from(track.level)
                    / 190.
            })
            .collect();
        for (step, &on) in track.steps.iter().enumerate() {
            if on {
                let offset = frames * step / 16;
                for (n, v) in voice.iter().enumerate() {
                    out[(offset + n) % frames] += v;
                }
            }
        }
    }
    for v in &mut out {
        *v = v.clamp(-0.96, 0.96)
    }
    out
}
pub fn wav(samples: &[f32]) -> Vec<u8> {
    let size = (samples.len() * 2) as u32;
    let mut b = b"RIFF".to_vec();
    b.extend((36 + size).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(RATE.to_le_bytes());
    b.extend((RATE * 2).to_le_bytes());
    b.extend(2u16.to_le_bytes());
    b.extend(16u16.to_le_bytes());
    b.extend(b"data");
    b.extend(size.to_le_bytes());
    for &s in samples {
        b.extend(((s * 32767.) as i16).to_le_bytes());
    }
    b
}

pub struct Transport {
    pub target: omni::Address,
    pub revision: u64,
    _output: host::Output,
    #[cfg(not(target_family = "wasm"))]
    started: std::time::Instant,
    #[cfg(not(target_family = "wasm"))]
    duration: f64,
    #[cfg(not(target_family = "wasm"))]
    start: f64,
}
impl Transport {
    pub fn start(
        target: omni::Address,
        revision: u64,
        mut samples: Vec<f32>,
        phase: f64,
    ) -> omni::Result<Self> {
        let frames = samples.len();
        let offset = ((phase * frames as f64) as usize) % frames;
        samples.rotate_left(offset);
        let output = host::Output::open(samples, phase)?;
        Ok(Self {
            target,
            revision,
            _output: output,
            #[cfg(not(target_family = "wasm"))]
            started: std::time::Instant::now(),
            #[cfg(not(target_family = "wasm"))]
            duration: frames as f64 / RATE as f64,
            #[cfg(not(target_family = "wasm"))]
            start: phase,
        })
    }
    pub fn phase(&self) -> f64 {
        #[cfg(target_family = "wasm")]
        {
            host::phase()
        }
        #[cfg(not(target_family = "wasm"))]
        {
            (self.start + self.started.elapsed().as_secs_f64() / self.duration).fract()
        }
    }
}
#[cfg(target_family = "wasm")]
mod host {
    use wasm_bindgen::prelude::*;
    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(catch,js_namespace=window,js_name=omniPlay)]
        fn play(samples: &[f32], rate: u32, phase: f64) -> Result<(), JsValue>;
        #[wasm_bindgen(js_namespace=window,js_name=omniStop)]
        fn stop();
        #[wasm_bindgen(js_namespace=window,js_name=omniPhase)]
        pub fn phase() -> f64;
        #[wasm_bindgen(catch,js_namespace=window,js_name=omniDownload)]
        pub fn download(data: &[u8]) -> Result<(), JsValue>;
    }
    pub struct Output;
    impl Output {
        pub fn open(samples: Vec<f32>, phase: f64) -> omni::Result<Self> {
            play(&samples, super::RATE, phase).map_err(|_| "Audio unavailable in this browser")?;
            Ok(Self)
        }
    }
    impl Drop for Output {
        fn drop(&mut self) {
            stop()
        }
    }
}
#[cfg(target_os = "android")]
mod host {
    use ndk::audio::{AudioCallbackResult, AudioFormat, AudioStream, AudioStreamBuilder};
    pub struct Output(AudioStream);
    impl Output {
        pub fn open(samples: Vec<f32>, _: f64) -> omni::Result<Self> {
            let mut i = 0;
            let stream = AudioStreamBuilder::new()
                .map_err(|e| e.to_string())?
                .channel_count(1)
                .sample_rate(super::RATE as i32)
                .format(AudioFormat::PCM_Float)
                .data_callback(Box::new(move |_, ptr, frames| {
                    if frames <= 0 || ptr.is_null() {
                        return AudioCallbackResult::Stop;
                    }
                    // AAudio supplies frames writable floats for the requested mono PCM stream.
                    // The buffer is used only during this callback, with no locks or allocations.
                    let data = unsafe {
                        std::slice::from_raw_parts_mut(ptr.cast::<f32>(), frames as usize)
                    };
                    for sample in data {
                        *sample = samples[i];
                        i = (i + 1) % samples.len();
                    }
                    AudioCallbackResult::Continue
                }))
                .open_stream()
                .map_err(|e| e.to_string())?;
            if stream.format() != AudioFormat::PCM_Float
                || stream.channel_count() != 1
                || stream.sample_rate() != super::RATE as i32
            {
                return Err("Audio format unavailable".into());
            }
            stream.request_start().map_err(|e| e.to_string())?;
            Ok(Self(stream))
        }
    }
    impl Drop for Output {
        fn drop(&mut self) {
            let _ = self.0.request_stop();
        }
    }
}
#[cfg(not(any(target_os = "android", target_family = "wasm")))]
mod host {
    use std::{
        io::Write,
        process::{Child, Command, Stdio},
    };
    pub struct Output(Child);
    impl Output {
        pub fn open(samples: Vec<f32>, _: f64) -> omni::Result<Self> {
            let mut child = Command::new("aplay")
                .args([
                    "-q",
                    "-t",
                    "raw",
                    "-f",
                    "S16_LE",
                    "-c",
                    "1",
                    "-r",
                    &super::RATE.to_string(),
                    "--buffer-time=80000",
                ])
                .stdin(Stdio::piped())
                .spawn()
                .map_err(|e| format!("Start aplay: {e}"))?;
            let mut pipe = child.stdin.take().unwrap();
            let data = super::wav(&samples);
            std::thread::spawn(move || while pipe.write_all(&data[44..]).is_ok() {});
            Ok(Self(child))
        }
        pub fn failed(&mut self) -> bool {
            matches!(self.0.try_wait(), Ok(Some(_)))
        }
    }
    impl Drop for Output {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}
impl Transport {
    pub fn failed(&mut self) -> bool {
        #[cfg(not(any(target_os = "android", target_family = "wasm")))]
        {
            self._output.failed()
        }
        #[cfg(any(target_os = "android", target_family = "wasm"))]
        {
            false
        }
    }
}
#[cfg(target_os = "android")]
pub(crate) static EXPORT_DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
pub fn export(samples: &[f32]) -> omni::Result<String> {
    let data = wav(samples);
    #[cfg(target_family = "wasm")]
    {
        host::download(&data).map_err(|_| "Download failed")?;
        Ok("WAV download requested".into())
    }
    #[cfg(not(target_family = "wasm"))]
    {
        use std::io::Write;
        #[cfg(target_os = "android")]
        let dir = EXPORT_DIR.get().ok_or("Storage unavailable")?;
        #[cfg(not(target_os = "android"))]
        let dir = std::env::var_os("OMNI_EXPORT_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos();
        let path = dir.join(format!("loop-{stamp}.wav"));
        let mut file = std::fs::File::create_new(&path).map_err(|e| e.to_string())?;
        file.write_all(&data).map_err(|e| e.to_string())?;
        Ok(format!("Saved {}", path.display()))
    }
}
