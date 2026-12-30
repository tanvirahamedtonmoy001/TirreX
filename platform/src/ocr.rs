//! What is written in a picture. Windows reads it, on this computer, and nothing is sent anywhere.
use windows::core::*;
use windows::Graphics::Imaging::*;
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::*;

/// `None`: Windows has no language installed that it can read. On a thread that may wait.
pub fn read(png: &[u8]) -> Result<Option<String>> {
    let stream = InMemoryRandomAccessStream::new()?;
    let w = DataWriter::CreateDataWriter(&stream)?;
    w.WriteBytes(png)?;
    w.StoreAsync()?.join()?;
    w.DetachStream()?;
    stream.Seek(0)?;
    let d = BitmapDecoder::CreateAsync(&stream)?.join()?;
    let most = OcrEngine::MaxImageDimension()?;
    let (w, h) = (d.PixelWidth()?, d.PixelHeight()?);
    let how = BitmapTransform::new()?;
    // Small letters are read better when they are larger.
    let k = if w.max(h) * 2 <= most.min(4000) { 2.0 } else { (most as f64 / w.max(h).max(1) as f64).min(1.0) };
    how.SetScaledWidth(((w as f64 * k) as u32).max(1))?;
    how.SetScaledHeight(((h as f64 * k) as u32).max(1))?;
    how.SetInterpolationMode(BitmapInterpolationMode::Cubic)?;
    let b = d
        .GetSoftwareBitmapTransformedAsync(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Premultiplied, &how, ExifOrientationMode::RespectExifOrientation, ColorManagementMode::DoNotColorManage)?
        .join()?;
    let Ok(e) = OcrEngine::TryCreateFromUserProfileLanguages() else { return Ok(None) };
    let lines = e.RecognizeAsync(&b)?.join()?.Lines()?;
    let v: Vec<String> = (&lines).into_iter().filter_map(|l| Some(l.Text().ok()?.to_string_lossy())).collect();
    Ok(Some(v.join("\r\n")))
}
