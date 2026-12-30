use cpal::ErrorKind;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use dotmatrix_core::Resampler;
use dotmatrix_desktop::SoundBuffer;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// La tarjeta de sonido, que va pidiendo muestras desde su propio hilo.
pub struct Speaker {
    /// Al soltarla se calla.
    _stream: cpal::Stream,
    buffer: Arc<Mutex<SoundBuffer>>,
    broken: Arc<AtomicBool>,
    resampler: Resampler,
    converted: Vec<[f32; 2]>,
}

impl Speaker {
    /// Abre la salida predeterminada.
    pub fn open(muted: bool) -> Result<Self, cpal::Error> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or(ErrorKind::DeviceNotAvailable)?;
        let config: cpal::StreamConfig = device.default_output_config()?.into();
        let channels = usize::from(config.channels);
        let sample_rate = config.sample_rate;

        let mut buffer = SoundBuffer::new(sample_rate);
        buffer.set_muted(muted);
        let buffer = Arc::new(Mutex::new(buffer));
        let broken = Arc::new(AtomicBool::new(false));
        let stream = device.build_output_stream(
            config,
            {
                let buffer = buffer.clone();
                move |output: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    lock(&buffer).fill(output, channels);
                }
            },
            {
                let broken = broken.clone();
                move |error: cpal::Error| {
                    // Estos no paran el sonido; los demás obligan a reabrirlo.
                    let harmless = matches!(
                        error.kind(),
                        ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied
                    );
                    if !harmless {
                        broken.store(true, Ordering::Relaxed);
                    }
                }
            },
            None,
        )?;
        stream.play()?;
        Ok(Self {
            _stream: stream,
            buffer,
            broken,
            resampler: Resampler::new(sample_rate),
            converted: Vec::new(),
        })
    }

    /// Se ha desconectado o ha dejado de funcionar.
    pub fn is_broken(&self) -> bool {
        self.broken.load(Ordering::Relaxed)
    }

    pub fn play(&mut self, samples: &[[i16; 2]]) {
        let speed = lock(&self.buffer).speed();
        self.converted.clear();
        self.resampler.push(samples, speed, &mut self.converted);
        lock(&self.buffer).push(&self.converted);
    }

    pub fn set_muted(&self, muted: bool) {
        lock(&self.buffer).set_muted(muted);
    }
}

fn lock(buffer: &Mutex<SoundBuffer>) -> MutexGuard<'_, SoundBuffer> {
    buffer.lock().unwrap_or_else(PoisonError::into_inner)
}
