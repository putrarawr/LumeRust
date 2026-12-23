use anyhow::{Context, Result};
use image::AnimationDecoder;
use image::codecs::gif::GifDecoder;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::time::{Duration, Instant};

#[derive(Clone)]
pub struct DecodedFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub delay: Duration,
}

pub struct ImagePlayer {
    frames: Vec<DecodedFrame>,
    current: usize,
    last_advance: Instant,
    dirty: bool,
}

impl ImagePlayer {
    pub fn load_static(path: &Path) -> Result<Self> {
        let img = image::open(path)
            .with_context(|| format!("Failed to open image {}", path.display()))?
            .to_rgba8();
        let (width, height) = img.dimensions();
        Ok(Self {
            frames: vec![DecodedFrame {
                width,
                height,
                rgba: img.into_raw(),
                delay: Duration::from_secs(3600),
            }],
            current: 0,
            last_advance: Instant::now(),
            dirty: true,
        })
    }

    pub fn load_gif(path: &Path) -> Result<Self> {
        let file =
            File::open(path).with_context(|| format!("Failed to open GIF {}", path.display()))?;
        let decoder = GifDecoder::new(BufReader::new(file))
            .with_context(|| format!("Failed to decode GIF {}", path.display()))?;
        let raw_frames = decoder.into_frames().collect_frames()?;
        if raw_frames.is_empty() {
            anyhow::bail!("GIF {} has zero frames", path.display());
        }

        let frames = raw_frames
            .into_iter()
            .map(|f| {
                let (num, den) = f.delay().numer_denom_ms();
                let ms = if den == 0 { 100 } else { (num / den).max(16) };
                let buf = f.into_buffer();
                let (width, height) = buf.dimensions();
                DecodedFrame {
                    width,
                    height,
                    rgba: buf.into_raw(),
                    delay: Duration::from_millis(ms as u64),
                }
            })
            .collect();

        Ok(Self {
            frames,
            current: 0,
            last_advance: Instant::now(),
            dirty: true,
        })
    }

    /// Returns a frame if it should be uploaded to GPU (first frame or next GIF frame).
    pub fn next_frame_if_ready(&mut self) -> Option<&DecodedFrame> {
        if self.frames.is_empty() {
            return None;
        }
        if self.dirty {
            self.dirty = false;
            self.last_advance = Instant::now();
            return self.frames.get(self.current);
        }
        if self.frames.len() == 1 {
            return None;
        }
        let delay = self.frames[self.current].delay;
        if self.last_advance.elapsed() >= delay {
            self.current = (self.current + 1) % self.frames.len();
            self.last_advance = Instant::now();
            return self.frames.get(self.current);
        }
        None
    }
}
