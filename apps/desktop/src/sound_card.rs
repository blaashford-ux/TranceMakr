//! Connects the player to the default sound output.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use std::sync::mpsc;
use studio::player::{channel, Mixer, Output, Silent};

fn stream<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    mut mixer: Mixer,
) -> Result<cpal::Stream, cpal::Error> {
    let channels = config.channels as usize;
    let mut block = [0.0f32; 4096];
    device.build_output_stream(
        config,
        move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
            let size = block.len() / channels * channels;
            for part in out.chunks_mut(size.max(1)) {
                let mixed = &mut block[..part.len()];
                mixer.fill(mixed, channels);
                for (o, m) in part.iter_mut().zip(mixed) {
                    *o = T::from_sample(*m);
                }
            }
        },
        |e| eprintln!("sound output: {e}"),
        None,
    )
}

fn start() -> Result<Box<dyn Output>, String> {
    let (ready, wait) = mpsc::channel();
    // The stream has to stay on the thread that made it.
    std::thread::spawn(move || {
        let made = (|| {
            let device = cpal::default_host()
                .default_output_device()
                .ok_or("no sound output found")?;
            let supported = device.default_output_config().map_err(|e| e.to_string())?;
            let format = supported.sample_format();
            let config: cpal::StreamConfig = supported.into();
            if config.channels == 0 || config.channels > 32 {
                return Err("unsupported sound output".to_string());
            }
            let (control, mixer) = channel(config.sample_rate);
            let stream = match format {
                SampleFormat::F32 => stream::<f32>(&device, config, mixer),
                SampleFormat::I16 => stream::<i16>(&device, config, mixer),
                SampleFormat::I32 => stream::<i32>(&device, config, mixer),
                SampleFormat::U16 => stream::<u16>(&device, config, mixer),
                other => return Err(format!("unsupported sound format {other}")),
            }
            .map_err(|e| e.to_string())?;
            stream.play().map_err(|e| e.to_string())?;
            Ok((control, stream))
        })();
        match made {
            Ok((control, _stream)) => {
                let _ = ready.send(Ok(control));
                loop {
                    std::thread::park();
                }
            }
            Err(e) => {
                let _ = ready.send(Err(e));
            }
        }
    });
    let control = wait.recv().map_err(|e| e.to_string())??;
    Ok(Box::new(control))
}

/// Without a sound card the app still works, and can still export.
pub fn open() -> Box<dyn Output> {
    start().unwrap_or_else(|e| {
        eprintln!("playing is off: {e}");
        Box::new(Silent::default())
    })
}
