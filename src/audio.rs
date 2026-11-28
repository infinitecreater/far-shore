/* ============================================================
 * FAR SHORE / 音频播放（winmm，零外部依赖）
 * ============================================================ */
use crate::win32::{BOOL, SND_ASYNC, SND_FILENAME, SND_LOOP, SND_NODEFAULT, utf16};
use std::path::PathBuf;

pub fn music_path() -> PathBuf {
    let mut p = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    p.push("assets/audio/bgm.wav");
    p
}

pub unsafe fn play_loop(path: &std::path::Path) -> BOOL {
    let wide = utf16(&path.to_string_lossy());
    crate::win32::PlaySoundW(wide.as_ptr(), core::ptr::null_mut(),
        SND_FILENAME | SND_ASYNC | SND_LOOP | SND_NODEFAULT)
}

pub unsafe fn stop() {
    crate::win32::PlaySoundW(core::ptr::null(), core::ptr::null_mut(),
        SND_ASYNC | SND_NODEFAULT);
}

/// 生成一个简易的环境音 WAV（合成，不依赖 AI 素材）。
/// 仅在 AI 音乐素材缺失时作为回退，保证项目“开箱有声”。
pub fn generate_fallback_wav(path: &std::path::Path) -> std::io::Result<()> {
    use std::fs::File;
    use std::io::{BufWriter, Write};
    let rate = 22050u32;
    let seconds = 8u32;
    let samples = rate * seconds;
    let mut f = BufWriter::new(File::create(path)?);
    let data_len = samples * 2;
    let header = [
        b"RIFF".as_slice(), &(36 + data_len).to_le_bytes(), b"WAVEfmt ".as_slice(),
        &16u32.to_le_bytes(), &1u16.to_le_bytes(), &1u16.to_le_bytes(),
        &rate.to_le_bytes(), &(rate * 2).to_le_bytes(), &2u16.to_le_bytes(), &16u16.to_le_bytes(),
        b"data".as_slice(), &data_len.to_le_bytes(),
    ].concat();
    f.write_all(&header)?;
    // 低频环境嗡鸣 + 缓慢起伏
    for i in 0..samples {
        let t = i as f32 / rate as f32;
        let base = (t * 55.0 * std::f32::consts::TAU).sin() * 0.18;
        let pad = (t * 82.5 * std::f32::consts::TAU).sin() * 0.08;
        let swell = 0.6 + 0.4 * (t * 0.25 * std::f32::consts::TAU).sin();
        let v = (base + pad) * swell;
        let s = (v * 32767.0) as i16;
        f.write_all(&s.to_le_bytes())?;
    }
    Ok(())
}
