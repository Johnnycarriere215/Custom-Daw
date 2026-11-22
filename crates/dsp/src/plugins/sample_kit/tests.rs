use super::*;
use crate::SampleBuffer;

/// A sample of `frames` mono frames: the first half at 100 Hz, the second at 400 Hz.
fn two_pads(frames: usize, rate: f32) -> SampleBuffer {
    let one = frames / 2;
    let x: Vec<f32> = (0..frames)
        .map(|i| {
            let f = if i < one { 100.0 } else { 400.0 };
            0.5 * (std::f32::consts::TAU * f * (i % one) as f32 / rate).sin()
        })
        .collect();
    SampleBuffer { sample_rate: rate, channels: vec![x] }
}

fn kit(sample: SampleBuffer) -> SampleKit {
    let mut k = SampleKit::new();
    k.prepare(48_000.0, 512, 2);
    k.set_sample(Some(Arc::new(sample)));
    // Pad 1 (kick) is the first half, pad 2 (snare) the second: the starts are percentages, and
    // every pad after the two holds nothing.
    k.set_param("Snare Start", 50.0);
    for pad in &[
        "Clap Start",
        "Closed Hat Start",
        "Open Hat Start",
        "Floor Tom Start",
        "Low Tom Start",
        "Mid Tom Start",
        "High Tom Start",
        "Crash Start",
        "Ride Start",
        "Cowbell Start",
    ] {
        k.set_param(pad, 100.0);
    }
    k
}

/// One frame count of output for one note, as two channels.
fn hit(k: &mut SampleKit, note: u8, frames: usize) -> Vec<Vec<f32>> {
    k.note_on(0, note, 127);
    let mut io = vec![vec![0.0; frames]; 2];
    k.process(&mut io, frames);
    io
}

/// Zero crossings of the left channel, a rough pitch reading.
fn crossings(x: &[f32]) -> usize {
    x.windows(2).filter(|w| (w[0] <= 0.0) != (w[1] <= 0.0)).count()
}

/// The kit is silent until a sample arrives, and each pad plays its own part of it.
#[test]
fn each_pad_plays_its_own_recording() {
    let mut silent = SampleKit::new();
    silent.prepare(48_000.0, 512, 2);
    assert_eq!(hit(&mut silent, 36, 256).concat(), vec![0.0; 512], "no sample, no sound");

    let mut k = kit(two_pads(48_000, 48_000.0));
    let kick = hit(&mut k, 36, 4_800);
    let snare = hit(&mut k, 38, 4_800);
    let (kick, snare) = (crossings(&kick[0]), crossings(&snare[0]));
    assert!(kick > 0 && snare > 0, "both pads sound");
    assert!(snare > kick * 2, "the snare's half is four times the pitch: {kick} vs {snare}");
}

/// A pad with no audio between its start and the next pad's is silent, not a click.
#[test]
fn a_pad_with_no_recording_is_silent() {
    let mut k = kit(two_pads(48_000, 48_000.0));
    k.set_param("Clap Start", 100.0);
    k.set_param("Snare Start", 100.0);
    assert_eq!(hit(&mut k, 37, 512).concat(), vec![0.0; 1024]);
}

/// A drum is a one-shot: the key coming up does not stop it, and the voice frees itself at the
/// pad's end.
#[test]
fn a_hit_rings_through_the_key_release_and_stops_at_its_pad_end() {
    let mut k = kit(two_pads(4_800, 48_000.0));
    k.note_on(0, 36, 127);
    let mut io = vec![vec![0.0; 512]; 2];
    k.process(&mut io, 512);
    k.note_off(0, 36);
    let mut rest = vec![vec![0.0; 512]; 2];
    k.process(&mut rest, 512);
    assert!(rest[0].iter().any(|x| x.abs() > 0.0), "still ringing after the key came up");
    // One second of frames at 48 kHz covers the 2 400-frame pad many times over.
    for _ in 0..20 {
        let mut io = vec![vec![0.0; 512]; 2];
        k.process(&mut io, 512);
    }
    assert!(k.voices.iter().all(|v| !v.active), "the voice ended with its pad");
}

/// Notes outside the kit's map are ignored, and All Notes Off silences a hit immediately.
#[test]
fn only_kit_notes_play_and_all_notes_off_stops_everything() {
    let mut k = kit(two_pads(48_000, 48_000.0));
    assert_eq!(hit(&mut k, 60, 128).concat(), vec![0.0; 256], "C4 is not a drum note");
    k.note_on(0, 36, 127);
    let mut io = vec![vec![0.0; 128]; 2];
    k.process(&mut io, 128);
    k.all_notes_off();
    let mut after = vec![vec![0.0; 128]; 2];
    k.process(&mut after, 128);
    assert_eq!(after.concat(), vec![0.0; 256]);
}
