//! Opens one drawing, photo, diagram or formula as Cove does, and stops.
//! Usage: open_one FILE. The kind follows from the name: svg, mermaid, math,
//! or that of a photo. Ends with 0 also when Cove refuses the file.

use prev_image::svg::Svg;
use prev_image::{ImageFormat, decode, metadata};
use prev_markdown::rich::{RichKey, RichOutput, render_rich};

pub fn look(kind: &str, bytes: Vec<u8>) -> String {
    let words = String::from_utf8_lossy(&bytes).into_owned();
    let drawn = |key| match render_rich(&key) {
        RichOutput::Ready { height, .. } => format!("drawn, {height} high"),
        RichOutput::Failed(error) => format!("refused: {error}"),
    };
    let format = match kind {
        "mermaid" => return drawn(RichKey::mermaid(&words, false)),
        "math" => return drawn(RichKey::math(&words, false, 16)),
        "svg" => {
            return match Svg::parse(&bytes).and_then(|drawing| drawing.render(1.0)) {
                Ok(_) => "drawn".into(),
                Err(error) => format!("refused: {error:?}"),
            };
        }
        "png" => ImageFormat::Png,
        "jpg" => ImageFormat::Jpeg,
        "gif" => ImageFormat::Gif,
        "webp" => ImageFormat::WebP,
        "bmp" => ImageFormat::Bmp,
        "ico" => ImageFormat::Ico,
        "tiff" => ImageFormat::Tiff,
        _ => return "unknown kind".into(),
    };
    let _ = metadata::read(&bytes);
    let _ = metadata::remove_location(bytes.clone());
    match decode::decode(&bytes, format) {
        Ok(photo) => format!("{} by {}", photo.width(), photo.height()),
        Err(error) => format!("refused: {error:?}"),
    }
}

fn main() {
    let path = std::path::PathBuf::from(std::env::args_os().nth(1).unwrap_or_default());
    let kind = path.extension().unwrap_or_default().to_string_lossy();
    let kind = kind.into_owned();
    let Ok(bytes) = std::fs::read(&path) else {
        eprintln!("usage: open_one FILE");
        std::process::exit(2);
    };
    let looked = prev_chrome::bg::spawn(move || look(&kind, bytes));
    match iced::futures::executor::block_on(looked) {
        Ok(said) => println!("{}", said.replace('\n', " ")),
        Err(_) => std::process::exit(3),
    }
}
