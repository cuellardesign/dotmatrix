use dotmatrix_cli::{Options, Press, encode_wav};
use dotmatrix_core::Button;
use std::path::PathBuf;

fn parse(args: &[&str]) -> Result<Options, String> {
    Options::parse(args.iter().map(|arg| arg.to_string()))
}

#[test]
fn reads_every_option() {
    let options = parse(&[
        "a.gb",
        "--frames",
        "60",
        "--captura",
        "b.png",
        "--escala",
        "4",
    ]);
    assert_eq!(
        options,
        Ok(Options {
            rom: PathBuf::from("a.gb"),
            frames: 60,
            capture: Some(PathBuf::from("b.png")),
            scale: 4,
            presses: vec![],
            audio: None,
        })
    );
}

#[test]
fn has_sensible_defaults() {
    let options = parse(&["a.gb"]).unwrap();
    assert_eq!((options.frames, options.scale), (600, 1));
    assert_eq!(options.capture, None);
}

#[test]
fn explains_what_is_wrong() {
    assert!(parse(&[]).unwrap_err().contains("ROM"));
    assert!(
        parse(&["a.gb", "--frames"])
            .unwrap_err()
            .contains("--frames")
    );
    assert!(
        parse(&["a.gb", "--frames", "x"])
            .unwrap_err()
            .contains("--frames")
    );
    assert!(
        parse(&["a.gb", "--escala", "0"])
            .unwrap_err()
            .contains("--escala")
    );
    assert!(parse(&["a.gb", "--nada"]).unwrap_err().contains("--nada"));
}

#[test]
fn reads_scripted_buttons() {
    let options = parse(&["a.gb", "--botones", "300:start,60:derecha:40"]).unwrap();
    assert_eq!(
        options.presses,
        [
            Press {
                button: Button::Start,
                from: 300,
                frames: 6
            },
            Press {
                button: Button::Right,
                from: 60,
                frames: 40
            },
        ]
    );
    for wrong in ["start", "x:a", "1:turbo", "1:a:x", "1:a:2:3"] {
        assert!(
            parse(&["a.gb", "--botones", wrong])
                .unwrap_err()
                .contains("--botones")
        );
    }
}

#[test]
fn records_the_sound_to_a_wav() {
    let options = parse(&["a.gb", "--audio", "a.wav"]).unwrap();
    assert_eq!(options.audio, Some("a.wav".into()));
    let wav = encode_wav(&[[0.0, 1.0], [-2.0, 0.5]], 48_000);
    assert_eq!(
        (&wav[..4], &wav[8..16], wav.len()),
        (&b"RIFF"[..], &b"WAVEfmt "[..], 44 + 8)
    );
    assert_eq!(wav[24..28], 48_000_u32.to_le_bytes());
    // Lo que se pasa del tope se recorta, no da la vuelta.
    let samples: Vec<i16> = wav[44..]
        .chunks(2)
        .map(|b| i16::from_le_bytes([b[0], b[1]]))
        .collect();
    assert_eq!(samples, [0, 32767, -32768, 16384]);
}
