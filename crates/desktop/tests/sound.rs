use dotmatrix_desktop::SoundBuffer;

const RATE: u32 = 48_000;
const CALLBACK: usize = 480;

fn pull(buffer: &mut SoundBuffer, frames: usize) -> Vec<f32> {
    let mut output = vec![9.0; frames * 2];
    buffer.fill(&mut output, 2);
    output
}

#[test]
fn waits_for_a_margin_before_playing() {
    let mut buffer = SoundBuffer::new(RATE);
    buffer.push(&[[0.5; 2]; 100]);
    assert!(pull(&mut buffer, 100).iter().all(|&sample| sample == 0.0));
    buffer.push(&[[0.5; 2]; 4000]);
    assert!(pull(&mut buffer, 100).iter().all(|&sample| sample == 0.5));
}

#[test]
fn running_out_fades_instead_of_clicking() {
    let mut buffer = SoundBuffer::new(RATE);
    buffer.push(&[[0.5; 2]; 4000]);
    let output = pull(&mut buffer, 8000);
    let biggest_jump = output
        .windows(3)
        .map(|w| (w[2] - w[0]).abs())
        .fold(0.0, f32::max);
    assert!(biggest_jump < 0.01, "{biggest_jump}");
    assert!(output.last().unwrap().abs() < 0.001);
}

#[test]
fn muting_is_smooth_and_complete() {
    let mut buffer = SoundBuffer::new(RATE);
    buffer.push(&[[0.5; 2]; 8000]);
    pull(&mut buffer, 10);
    buffer.set_muted(true);
    let output = pull(&mut buffer, 4000);
    assert!(output[0] > 0.4 && output.windows(3).all(|w| (w[2] - w[0]).abs() < 0.01));
    assert_eq!(output.last(), Some(&0.0));
}

#[test]
fn fits_any_number_of_speakers() {
    let mut buffer = SoundBuffer::new(RATE);
    buffer.push(&[[0.2, 0.4]; 8000]);
    let mut mono = [9.0; 2];
    buffer.fill(&mut mono, 1);
    assert!(mono.iter().all(|sample| (sample - 0.3).abs() < 1e-6));
    let mut surround = [9.0; 6];
    buffer.fill(&mut surround, 6);
    assert_eq!(surround, [0.2, 0.4, 0.0, 0.0, 0.0, 0.0]);
}

/// Ninguna tarjeta va exactamente a su velocidad: el ajuste tiene que evitar
/// tanto que se agote el sonido como que se acumule y llegue tarde.
#[test]
fn follows_a_sound_card_that_is_not_exact() {
    for drift in [0.997, 1.0, 1.003] {
        let mut buffer = SoundBuffer::new(RATE);
        let mut produced = 0.0;
        let mut consumed = 0.0;
        let seconds_per_frame = 1.0 / 59.7275;
        for frame in 0..60 * 120 {
            produced += f64::from(RATE) * seconds_per_frame / buffer.speed();
            let count = produced as usize;
            produced -= count as f64;
            buffer.push(&vec![[0.5; 2]; count]);
            consumed += f64::from(RATE) * drift * seconds_per_frame;
            while consumed >= CALLBACK as f64 {
                consumed -= CALLBACK as f64;
                let output = pull(&mut buffer, CALLBACK);
                if frame > 60 {
                    assert!(output.iter().all(|&s| s == 0.5), "corte con {drift}");
                }
            }
            if frame > 60 * 20 {
                let delay = buffer.queued() as f64 / f64::from(RATE);
                assert!(delay < 0.1, "{delay} s de retraso con {drift}");
            }
        }
    }
}
