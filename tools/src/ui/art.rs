//! The icons of TirreX. All of them are shapes, so they are sharp at every size. Coloured ones stand for things: folders, disks and kinds
//! of files, on a field of 32 by 32. Lines stand for what can be done, on a field of 24 by 24, in the colour of the text beside them.
use super::kit::{g, Align, Canvas, Ink};
use tirrex_shapes::color::{rgb, Color};
use tirrex_shapes::{rect, Rect};

// ── things ────────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art {
    Folder,
    Desktop,
    Documents,
    Downloads,
    Pictures,
    Music,
    Videos,
    Code,
    Disk,
    System,
    Usb,
    Network,
    Disc,
    Pc,
    Bin,
    /// With something in it.
    BinFull,
    /// The folder of the user.
    Home,
    Many,
    Tasks,
    Cleaner,
    /// A box, as the icon of the archiver.
    Box,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Picture,
    Video,
    Audio,
    Archive,
    App,
    Script,
    Part,
    Text,
    Word,
    Sheet,
    Slides,
    Pdf,
    Code,
    Data,
    Font,
    Disc,
    Base,
    Drawing,
    Book,
    Mail,
    Key,
    Page,
}
/// The kind of a file by its ending, and its colour. `None`: Windows may know a program for it.
pub fn kind(ext: &str) -> Option<(Kind, Color)> {
    use Kind::*;
    Some(match ext.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" | "jfif" | "png" | "gif" | "webp" | "bmp" | "heic" | "heif" | "avif" | "tif" | "tiff" | "raw" | "dng" | "cr2" | "nef" | "arw" | "tga" => (Picture, rgb(0x1fb5a8)),
        "mp4" | "mkv" | "mov" | "avi" | "webm" | "wmv" | "m4v" | "mpg" | "mpeg" | "flv" | "3gp" | "mts" | "m2ts" => (Video, rgb(0x8b5cf6)),
        "mp3" | "flac" | "wav" | "m4a" | "ogg" | "aac" | "opus" | "wma" | "mid" | "midi" | "aiff" => (Audio, rgb(0xec4899)),
        "zip" | "7z" | "rar" | "tar" | "gz" | "xz" | "zst" | "bz2" | "cab" | "tgz" | "tbz2" | "txz" | "tzst" | "lzma" | "jar" | "apk" | "msix" | "appx" => (Archive, rgb(0xc88442)),
        "exe" | "msi" | "com" | "scr" => (App, rgb(0x3b82f6)),
        "bat" | "cmd" | "ps1" | "psm1" | "sh" | "vbs" | "reg" => (Script, rgb(0x334155)),
        "dll" | "sys" | "so" | "drv" | "ocx" | "bin" | "dat" | "tmp" | "lib" | "obj" | "o" | "a" => (Part, rgb(0x7c8aa0)),
        "txt" | "log" | "md" | "nfo" | "rst" | "srt" | "vtt" => (Text, rgb(0x64748b)),
        "doc" | "docx" | "odt" | "rtf" | "dotx" | "docm" | "pages" => (Word, rgb(0x2f74e0)),
        "xls" | "xlsx" | "ods" | "csv" | "tsv" | "xlsm" => (Sheet, rgb(0x1f9d5c)),
        "ppt" | "pptx" | "odp" | "ppsx" | "pptm" => (Slides, rgb(0xf0713a)),
        "pdf" | "xps" => (Pdf, rgb(0xe5484d)),
        "py" | "pyw" | "ipynb" => (Code, rgb(0x3776ab)),
        "js" | "mjs" | "cjs" | "jsx" => (Code, rgb(0xd9a90c)),
        "ts" | "tsx" => (Code, rgb(0x2f74c0)),
        "html" | "htm" | "vue" | "svelte" => (Code, rgb(0xe4572e)),
        "css" | "scss" | "sass" | "less" => (Code, rgb(0x2965f1)),
        "java" | "kt" | "class" | "gradle" => (Code, rgb(0xc7502f)),
        "rs" => (Code, rgb(0xb7532b)),
        "c" | "h" | "cpp" | "cc" | "hpp" | "cxx" | "ino" => (Code, rgb(0x3f6fb5)),
        "cs" | "vb" | "fs" => (Code, rgb(0x7a3fb0)),
        "go" | "dart" | "swift" => (Code, rgb(0x0e9fbf)),
        "php" | "rb" | "lua" | "pl" | "r" | "asm" | "s" | "sln" | "zig" => (Code, rgb(0x6366f1)),
        "json" | "xml" | "toml" | "yml" | "yaml" | "ini" | "cfg" | "conf" | "inf" | "env" | "lock" | "gitignore" | "properties" => (Data, rgb(0x5b6b8c)),
        "ttf" | "otf" | "woff" | "woff2" | "ttc" | "fon" => (Font, rgb(0x5457c9)),
        "iso" | "img" | "vhd" | "vhdx" | "vmdk" | "vdi" | "dmg" | "wim" | "esd" => (Disc, rgb(0x8fa3bd)),
        "sql" | "db" | "sqlite" | "sqlite3" | "mdb" | "accdb" | "mdf" => (Base, rgb(0x0d9488)),
        "svg" | "psd" | "ai" | "eps" | "fig" | "xcf" | "xd" | "sketch" | "ico" | "cur" => (Drawing, rgb(0xd946a6)),
        "epub" | "mobi" | "azw3" | "cbz" | "cbr" | "chm" => (Book, rgb(0x9a5b34)),
        "eml" | "msg" | "ics" | "vcf" => (Mail, rgb(0x0ea5e9)),
        "pem" | "key" | "crt" | "cer" | "pfx" | "p12" | "asc" | "gpg" | "ovpn" => (Key, rgb(0xb4860f)),
        "" => (Page, rgb(0x94a3b8)),
        _ => return None,
    })
}
/// Folders whose name says what is in them.
pub fn folder(name: &str) -> Art {
    match name.to_ascii_lowercase().as_str() {
        "desktop" => Art::Desktop,
        "documents" | "my documents" => Art::Documents,
        "downloads" | "download" => Art::Downloads,
        "pictures" | "photos" | "images" | "screenshots" | "camera roll" | "dcim" => Art::Pictures,
        "music" | "audio" | "songs" => Art::Music,
        "videos" | "movies" | "captures" => Art::Videos,
        "src" | "source" | "code" | "projects" | "repos" | "github" => Art::Code,
        _ => Art::Folder,
    }
}
/// What a sign stands for where a thing is meant, such as at the side.
pub fn thing(glyph: char) -> Option<Art> {
    Some(match glyph {
        g::DESKTOP => Art::Desktop,
        g::FILE => Art::Documents,
        g::DOWNLOAD => Art::Downloads,
        g::MUSIC => Art::Music,
        g::PICTURE => Art::Pictures,
        g::VIDEO => Art::Videos,
        g::PC => Art::Pc,
        g::DISK => Art::Disk,
        g::SYSTEM => Art::System,
        g::USB => Art::Usb,
        g::NETWORK => Art::Network,
        g::DISC => Art::Disc,
        g::DELETE => Art::Bin,
        g::FOLDER | g::PIN => Art::Folder,
        g::COPY => Art::Many,
        _ => return None,
    })
}

struct Pen<'a> {
    c: &'a mut dyn Canvas,
    r: Rect,
}
impl Pen<'_> {
    fn fade(&mut self, d: &'static str, top: Color, bottom: Color) {
        self.c.shape(d, self.r, 32.0, Ink::Fade(top, bottom));
    }
    fn fill(&mut self, d: &'static str, c: Color) {
        self.c.shape(d, self.r, 32.0, Ink::Fill(c));
    }
    /// `w` as wide as on the field, but never too thin to see.
    fn line(&mut self, d: &'static str, w: f32, c: Color) {
        self.c.shape(d, self.r, 32.0, Ink::Line((w * self.r.w / 32.0).max(1.0), c));
    }
    fn lit(&mut self, d: &'static str, c: Color) {
        self.fade(d, c.mix(Color::WHITE, 0.16), c.mix(DEEP, 0.2));
    }
}
const W: Color = Color::WHITE;
/// Colours go towards it in the shade, which keeps them clear. With black they would turn grey.
const DEEP: Color = Color { r: 0.10, g: 0.06, b: 0.42, a: 1.0 };
const SHEET: &str = "M10 1.8H18.6L26.6 9.8V25.7A4.5 4.5 0 0 1 22.1 30.2H9.9A4.5 4.5 0 0 1 5.4 25.7V6.3A4.5 4.5 0 0 1 9.9 1.8Z";
const EAR: &str = "M18.6 1.8L26.6 9.8H21.4A2.8 2.8 0 0 1 18.6 7Z";
const TILE: &str = "M7 4.5H25A4.5 4.5 0 0 1 29.5 9V23A4.5 4.5 0 0 1 25 27.5H7A4.5 4.5 0 0 1 2.5 23V9A4.5 4.5 0 0 1 7 4.5Z";
const SQUARE: &str = "M9.5 3H22.5A6.5 6.5 0 0 1 29 9.5V22.5A6.5 6.5 0 0 1 22.5 29H9.5A6.5 6.5 0 0 1 3 22.5V9.5A6.5 6.5 0 0 1 9.5 3Z";
const BACK: &str = "M5.6 4.2H11.7A3.4 3.4 0 0 1 14.1 5.2L15.7 6.8H26.4A3.6 3.6 0 0 1 30 10.4V22H2V7.8A3.6 3.6 0 0 1 5.6 4.2Z";
const FRONT: &str = "M5.4 12H26.6A3.4 3.4 0 0 1 30 15.4V23.4A4.6 4.6 0 0 1 25.4 28H6.6A4.6 4.6 0 0 1 2 23.4V15.4A3.4 3.4 0 0 1 5.4 12Z";
/// Light that falls across it.
const SHEEN: &str = "M5.4 12H21L12.5 28H6.6A4.6 4.6 0 0 1 2 23.4V15.4A3.4 3.4 0 0 1 5.4 12Z";
const DISC: &str = "M2.5 16a13.5 13.5 0 1 0 27 0a13.5 13.5 0 1 0-27 0Z";

pub fn draw(c: &mut dyn Canvas, art: Art, r: Rect) {
    let s = r.w.min(r.h);
    let mut p = Pen { c, r: r.center(s, s) };
    let p = &mut p;
    match art {
        Art::Folder => case(p, (0xffc93c, 0xf59314), None),
        Art::Desktop => case(
            p,
            (0x3cc8f4, 0x2b6be8),
            Some(("M11.6 15.2H20.4A1.2 1.2 0 0 1 21.6 16.4V20.4A1.2 1.2 0 0 1 20.4 21.6H11.6A1.2 1.2 0 0 1 10.4 20.4V16.4A1.2 1.2 0 0 1 11.6 15.2ZM13.4 24.3H18.6", None)),
        ),
        Art::Documents => case(p, (0x5aa2ff, 0x4453e0), Some(("M11 16.4H21M11 19.8H21M11 23.2H17", None))),
        Art::Downloads => case(p, (0x43d991, 0x0a9a86), Some(("M16 14.8V21.2M12.8 18.2L16 21.4L19.2 18.4M11.4 24.4H20.6", None))),
        Art::Pictures => {
            case(p, (0x35d9c8, 0x0d87c4), Some(("M10.4 24L14 18.4L16.8 22L18.4 20L21.6 24Z", Some("M10.4 24L14 18.4L16.8 22L18.4 20L21.6 24ZM18 16.4a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0-3 0Z"))))
        }
        Art::Music => {
            case(p, (0xff7ab8, 0xc9359b), Some(("M14.2 22.6V16L20.4 14.8V21.4", Some("M10.6 22.6a1.8 1.8 0 1 0 3.6 0a1.8 1.8 0 1 0-3.6 0ZM16.8 21.4a1.8 1.8 0 1 0 3.6 0a1.8 1.8 0 1 0-3.6 0Z"))))
        }
        Art::Videos => case(p, (0xb58bff, 0x6a3fe0), Some(("M13.6 15.8L20.4 19.8L13.6 23.8Z", Some("M13.6 15.8L20.4 19.8L13.6 23.8Z")))),
        Art::Code => case(p, (0xffc93c, 0xf59314), Some(("M13 16.6L9.8 19.8L13 23M19 16.6L22.2 19.8L19 23", None))),
        Art::Disk => slab(p, 0xc4cfdf, 0x64748f, 0x34e07a),
        Art::System => slab(p, 0x62d4ff, 0x2a5fe6, 0xffffff),
        Art::Network => {
            slab(p, 0xc4cfdf, 0x64748f, 0x34e07a);
            p.line("M16 24V27.5M7 27.5H25", 2.0, rgb(0x5aa9f2));
            p.fill("M13.4 27.5a2.6 2.6 0 1 0 5.2 0a2.6 2.6 0 1 0-5.2 0Z", rgb(0x3b8fe8));
        }
        Art::Usb => {
            p.fade("M12.5 2.5H19.5A1.2 1.2 0 0 1 20.7 3.7V12H11.3V3.7A1.2 1.2 0 0 1 12.5 2.5Z", rgb(0xe8eef6), rgb(0x9fb0c6));
            p.fill("M13.4 5.4H15V8H13.4ZM17 5.4H18.6V8H17Z", rgb(0x4a5a70));
            p.fade("M11.5 10.5H20.5A3 3 0 0 1 23.5 13.5V25.5A4 4 0 0 1 19.5 29.5H12.5A4 4 0 0 1 8.5 25.5V13.5A3 3 0 0 1 11.5 10.5Z", rgb(0x5cb3f5), rgb(0x2563c9));
            p.fill("M13.6 24.4a2.4 2.4 0 1 0 4.8 0a2.4 2.4 0 1 0-4.8 0Z", W.alpha(0.9));
            p.line("M12.5 14.5H19.5", 1.4, W.alpha(0.55));
        }
        Art::Disc => {
            p.fade(DISC, rgb(0xeef3fa), rgb(0x93a7c2));
            p.fill("M16 16L26.4 7.4A13.5 13.5 0 0 1 29.5 16Z", rgb(0x7dd3fc).alpha(0.75));
            p.fill("M16 16L5.6 24.6A13.5 13.5 0 0 1 2.5 16Z", rgb(0xf0abfc).alpha(0.65));
            p.fill("M11 16a5 5 0 1 0 10 0a5 5 0 1 0-10 0Z", rgb(0x64789a));
            p.fill("M13.6 16a2.4 2.4 0 1 0 4.8 0a2.4 2.4 0 1 0-4.8 0Z", W);
        }
        Art::Pc => {
            p.fade("M13.2 22H18.8L20 27H12Z", rgb(0x7f90ad), rgb(0xb7c4d6));
            p.fade("M10.2 26.2H21.8A1.7 1.7 0 0 1 21.8 29.6H10.2A1.7 1.7 0 0 1 10.2 26.2Z", W, rgb(0xa3b3cb));
            p.fade("M5.8 2.8H26.2A3.8 3.8 0 0 1 30 6.6V20A3.8 3.8 0 0 1 26.2 23.8H5.8A3.8 3.8 0 0 1 2 20V6.6A3.8 3.8 0 0 1 5.8 2.8Z", rgb(0x4a5876), rgb(0x1c2440));
            p.fade("M6 4.6H26A2.2 2.2 0 0 1 28.2 6.8V19.8A2.2 2.2 0 0 1 26 22H6A2.2 2.2 0 0 1 3.8 19.8V6.8A2.2 2.2 0 0 1 6 4.6Z", rgb(0x3fe0d0), rgb(0x3b4fe8));
            p.fade("M3.8 14.5C9 10 13.5 19.5 19.5 15.5C23.5 12.8 26 13.5 28.2 15V19.8A2.2 2.2 0 0 1 26 22H6A2.2 2.2 0 0 1 3.8 19.8Z", rgb(0xa06bff).alpha(0.75), rgb(0x5b3bff).alpha(0.4));
            p.fade("M6 4.6H18.6L9 22H6A2.2 2.2 0 0 1 3.8 19.8V6.8A2.2 2.2 0 0 1 6 4.6Z", W.alpha(0.26), W.alpha(0.0));
        }
        Art::Bin | Art::BinFull => {
            if art == Art::BinFull {
                p.fade("M9.4 9.5L8.2 4.6A1.2 1.2 0 0 1 9.1 3.2L14.4 2A1.2 1.2 0 0 1 15.8 2.8L17.4 9.5Z", W, rgb(0xd5e2f3));
                p.fade("M15.4 9.5L17.6 3.6A1.2 1.2 0 0 1 19.1 2.9L23.6 4.5A1.2 1.2 0 0 1 24.3 6L23 9.5Z", rgb(0xffe08a), rgb(0xffb53c));
            }
            p.fade("M5.6 9H26.4L24.6 26.4A3.9 3.9 0 0 1 20.7 30H11.3A3.9 3.9 0 0 1 7.4 26.4Z", rgb(0x8fd0ff).alpha(0.95), rgb(0x3f6fe0));
            p.fade("M5.6 9H18L13.2 30H11.3A3.9 3.9 0 0 1 7.4 26.4Z", W.alpha(0.3), W.alpha(0.02));
            p.line("M12.2 14.4L13 25M16 14.4V25M19.8 14.4L19 25", 1.7, W.alpha(0.85));
            p.fade("M5.9 6.8H26.1A2 2 0 0 1 26.1 10.8H5.9A2 2 0 0 1 5.9 6.8Z", W, rgb(0xa9cdf8));
            if art == Art::Bin {
                p.line("M12.6 6.4V5.2A2.2 2.2 0 0 1 14.8 3H17.2A2.2 2.2 0 0 1 19.4 5.2V6.4", 1.8, rgb(0x8dbdf2));
            }
        }
        Art::Home => case(p, (0x8f9bff, 0x5140d6), Some(("M11.6 24.4A4.4 4.4 0 0 1 20.4 24.4Z", Some("M11.6 24.4A4.4 4.4 0 0 1 20.4 24.4ZM13.8 16.9a2.2 2.2 0 1 0 4.4 0a2.2 2.2 0 1 0-4.4 0Z")))),
        Art::Many => {
            p.fade("M12.5 3H24.5A3.5 3.5 0 0 1 28 6.5V21A3.5 3.5 0 0 1 24.5 24.5H12.5A3.5 3.5 0 0 1 9 21V6.5A3.5 3.5 0 0 1 12.5 3Z", rgb(0x9fb4d4), rgb(0x7189ad));
            p.fade("M7.5 7.5H19.5A3.5 3.5 0 0 1 23 11V25.5A3.5 3.5 0 0 1 19.5 29H7.5A3.5 3.5 0 0 1 4 25.5V11A3.5 3.5 0 0 1 7.5 7.5Z", rgb(0xf8fafd), rgb(0xcfdae8));
            p.line("M8.5 13H18.5M8.5 17.5H18.5M8.5 22H14.5", 1.8, rgb(0x6c82a6));
        }
        Art::Tasks => {
            p.lit(SQUARE, rgb(0x7c5cf0));
            p.line("M6.5 17H10.5L13.5 9L18.3 23.5L21.2 17H25.5", 2.6, W);
        }
        Art::Cleaner => {
            p.lit(SQUARE, rgb(0x14a89a));
            p.line("M22.6 7.8L17.55 14.27", 2.6, W);
            p.fill("M15.35 12.54L19.76 15.99C20.47 16.54 20.57 17.39 20.02 18.1L18.97 19.44L12.2 14.14L13.24 12.8C13.8 12.09 14.64 11.99 15.35 12.54Z", W);
            p.fill("M12.2 14.14L18.97 19.44C17.24 22.14 16.27 24.68 15.77 27.59L5.05 19.22C7.76 18.03 9.99 16.48 12.2 14.14Z", W.alpha(0.86));
            p.line("M11.86 18.95L8.8 21.9M14.54 21.05L12.35 24.67", 1.3, rgb(0x14a89a));
            p.fill("M22.6 18.6L23.6 21L26 22L23.6 23L22.6 25.4L21.6 23L19.2 22L21.6 21Z", W.alpha(0.85));
        }
        Art::Box => sheet(p, Kind::Archive, rgb(0xc88442)),
    }
}
/// A folder: its back, a sheet that looks out, its front, and maybe a sign for what is in it.
fn case(p: &mut Pen, (light, dark): (u32, u32), sign: Option<(&'static str, Option<&'static str>)>) {
    let (a, b) = (rgb(light), rgb(dark));
    p.fade(BACK, b.mix(a, 0.25), b.mix(DEEP, 0.3));
    p.fade("M8 9.4H24A1.8 1.8 0 0 1 25.8 11.2V19H6.2V11.2A1.8 1.8 0 0 1 8 9.4Z", W, W.mix(a, 0.35));
    p.fade(FRONT, a.mix(W, 0.18), b);
    p.fade(SHEEN, W.alpha(0.24), W.alpha(0.0));
    p.line("M5.2 12.7H26.8", 0.9, W.alpha(0.65));
    if let Some((line, solid)) = sign {
        let ink = if light == 0xffc93c { rgb(0x8a4600) } else { W };
        if let Some(d) = solid {
            p.fill(d, ink);
        }
        p.line(line, 1.9, ink);
    }
}
fn slab(p: &mut Pen, top: u32, bottom: u32, light: u32) {
    // Seen a little from above: its lid, and the front with the light.
    p.fade("M8.6 6.5H23.4A3.4 3.4 0 0 1 26.6 8.7L29.6 17H2.4L5.4 8.7A3.4 3.4 0 0 1 8.6 6.5Z", rgb(top).mix(W, 0.4), rgb(top));
    p.fade("M4.6 15.5H27.4A2.4 2.4 0 0 1 29.8 17.9V21.4A4.1 4.1 0 0 1 25.7 25.5H6.3A4.1 4.1 0 0 1 2.2 21.4V17.9A2.4 2.4 0 0 1 4.6 15.5Z", rgb(top).mix(rgb(bottom), 0.55), rgb(bottom).mix(DEEP, 0.16));
    p.line("M4.6 16.2H27.4", 0.9, W.alpha(0.6));
    p.line("M7 20.6H14", 1.7, W.alpha(0.6));
    p.fill("M22.4 20.6a1.8 1.8 0 1 0 3.6 0a1.8 1.8 0 1 0-3.6 0Z", rgb(light));
}
/// A file. Those people look for by their picture have a shape of their own; the others are sheets of paper with a sign.
fn sheet(p: &mut Pen, k: Kind, c: Color) {
    let ink = W.alpha(0.96);
    match k {
        Kind::Picture => {
            p.fade(TILE, rgb(0x6fe0ee), rgb(0x2b9fd8));
            p.fill("M19.4 11.2a2.8 2.8 0 1 0 5.6 0a2.8 2.8 0 1 0-5.6 0Z", rgb(0xffd95e));
            p.fill("M14.5 27.5L21.8 16.4A1.2 1.2 0 0 1 23.8 16.4L29.5 24A4.5 4.5 0 0 1 25 27.5Z", rgb(0x17917f));
            p.fill("M2.5 23L10.6 12.8A1.3 1.3 0 0 1 12.7 12.8L23 27.5H7A4.5 4.5 0 0 1 2.5 23Z", rgb(0x25c19d));
            return;
        }
        Kind::Video => {
            p.lit(TILE, c);
            p.fill("M5 7.8H7.6V10.4H5ZM5 14.7H7.6V17.3H5ZM5 21.6H7.6V24.2H5ZM24.4 7.8H27V10.4H24.4ZM24.4 14.7H27V17.3H24.4ZM24.4 21.6H27V24.2H24.4Z", W.alpha(0.5));
            p.fill("M12.4 10.8V21.2A1.1 1.1 0 0 0 14.1 22.1L21.9 16.9A1.1 1.1 0 0 0 21.9 15.1L14.1 9.9A1.1 1.1 0 0 0 12.4 10.8Z", ink);
            return;
        }
        Kind::Audio => {
            p.lit(SQUARE, c);
            p.line("M13 21.6V10.4L22.4 8.4V19.6", 2.4, ink);
            p.fill("M6.8 21.6a3.4 3.4 0 1 0 6.8 0a3.4 3.4 0 1 0-6.8 0ZM16.4 19.6a3.4 3.4 0 1 0 6.8 0a3.4 3.4 0 1 0-6.8 0ZM13 9.6L22.4 7.6V12L13 14Z", ink);
            return;
        }
        Kind::Archive => {
            p.fade("M4 10H28V24.6A4.4 4.4 0 0 1 23.6 29H8.4A4.4 4.4 0 0 1 4 24.6Z", rgb(0xffb155), rgb(0xd9632a));
            p.fade("M4 10H18L12 29H8.4A4.4 4.4 0 0 1 4 24.6Z", W.alpha(0.2), W.alpha(0.0));
            p.fill("M13 10H19V17.6A1 1 0 0 1 18 18.6H14A1 1 0 0 1 13 17.6Z", rgb(0xffe3b0));
            p.fade("M5.2 4H26.8A2.2 2.2 0 0 1 29 6.2V10A1.6 1.6 0 0 1 27.4 11.6H4.6A1.6 1.6 0 0 1 3 10V6.2A2.2 2.2 0 0 1 5.2 4Z", rgb(0xffd894), rgb(0xf39a3d));
            p.fill("M13 4H19V11.6H13Z", rgb(0xfff0d2));
            p.line("M9 24H13.5", 1.6, W.alpha(0.6));
            return;
        }
        Kind::App => {
            p.fade(TILE, rgb(0xf6f9fd), rgb(0xcbd8ea));
            p.fade("M7 4.5H25A4.5 4.5 0 0 1 29.5 9V11.5H2.5V9A4.5 4.5 0 0 1 7 4.5Z", c.mix(W, 0.2), c);
            p.fill("M5.8 8a1.1 1.1 0 1 0 2.2 0a1.1 1.1 0 1 0-2.2 0ZM9.4 8a1.1 1.1 0 1 0 2.2 0a1.1 1.1 0 1 0-2.2 0Z", ink);
            p.fill("M7 15H13A1 1 0 0 1 14 16V23A1 1 0 0 1 13 24H7A1 1 0 0 1 6 23V16A1 1 0 0 1 7 15Z", c.mix(W, 0.25));
            p.line("M17.5 16H25.5M17.5 19.5H25.5M17.5 23H22", 1.7, rgb(0x8ea2bf));
            return;
        }
        Kind::Script => {
            p.fade(TILE, rgb(0x48566b), rgb(0x1b2433));
            p.line("M7 4.5H25A4.5 4.5 0 0 1 29.5 9V23A4.5 4.5 0 0 1 25 27.5H7A4.5 4.5 0 0 1 2.5 23V9A4.5 4.5 0 0 1 7 4.5Z", 0.9, W.alpha(0.22));
            p.line("M8.5 11.5L13 16L8.5 20.5", 2.4, rgb(0x4ade80));
            p.line("M16 21H22.5", 2.4, ink);
            return;
        }
        Kind::Mail => {
            p.lit(TILE, c);
            p.line("M5.5 9.5L14.2 16.6A2.8 2.8 0 0 0 17.8 16.6L26.5 9.5", 2.2, ink);
            return;
        }
        _ => {}
    }
    let pale = matches!(k, Kind::Text | Kind::Page | Kind::Part);
    if pale {
        p.fade(SHEET, W, rgb(0xc9d6ea));
        p.fade(EAR, rgb(0xb9c8df), rgb(0x8fa3c2));
    } else {
        p.lit(SHEET, c);
        p.fade("M9.9 1.8H18.6L12.5 30.2H9.9A4.5 4.5 0 0 1 5.4 25.7V6.3A4.5 4.5 0 0 1 9.9 1.8Z", W.alpha(0.16), W.alpha(0.0));
        p.fade(EAR, W.alpha(0.85), W.alpha(0.45));
    }
    match k {
        Kind::Text => p.line("M10.5 14H21.5M10.5 18H21.5M10.5 22H21.5M10.5 26H16.5", 1.7, rgb(0x6b7f9c)),
        Kind::Part => {
            p.line("M16 13V15M16 24V26M9.5 19.5H11.5M20.5 19.5H22.5M11.4 14.9L12.8 16.3M19.2 22.7L20.6 24.1M20.6 14.9L19.2 16.3M12.8 22.7L11.4 24.1", 2.2, rgb(0x6b7f9c));
            p.line("M12.2 19.5a3.8 3.8 0 1 0 7.6 0a3.8 3.8 0 1 0-7.6 0Z", 2.2, rgb(0x6b7f9c));
        }
        Kind::Word => p.line("M10.5 14.5H21.5M10.5 18.5H21.5M10.5 22.5H21.5M10.5 26H15.5", 1.9, ink),
        Kind::Sheet => {
            p.fill("M10.8 13H21.2A1.3 1.3 0 0 1 22.5 14.3V24.7A1.3 1.3 0 0 1 21.2 26H10.8A1.3 1.3 0 0 1 9.5 24.7V14.3A1.3 1.3 0 0 1 10.8 13Z", ink);
            p.line("M9.5 17.3H22.5M9.5 21.7H22.5M14 17.3V26", 1.3, c);
        }
        Kind::Slides => {
            p.fill("M15 14.2V20.5H21.3A6.3 6.3 0 1 1 15 14.2Z", ink);
            p.fill("M17.4 11.8A6.3 6.3 0 0 1 23.7 18.1H17.4Z", W.alpha(0.7));
        }
        Kind::Pdf => p.line("M9 25V18H10.8A2 2 0 0 1 10.8 22.2H9M14.4 18V25H15.2A2.6 2.6 0 0 0 17.8 22.4V20.6A2.6 2.6 0 0 0 15.2 18ZM20.6 25V18H23.6M20.6 21.5H23", 1.7, ink),
        Kind::Code => p.line("M12.6 15L8.8 19.5L12.6 24M19.4 15L23.2 19.5L19.4 24M17.2 13.6L14.8 25.4", 2.0, ink),
        Kind::Data => p.line(
            "M13.6 13.4H13A2 2 0 0 0 11 15.4V17.4A2 2 0 0 1 9 19.4A2 2 0 0 1 11 21.4V23.4A2 2 0 0 0 13 25.4H13.6M18.4 13.4H19A2 2 0 0 1 21 15.4V17.4A2 2 0 0 0 23 19.4A2 2 0 0 0 21 21.4V23.4A2 2 0 0 1 19 25.4H18.4",
            2.0,
            ink,
        ),
        Kind::Font => p.line("M10.4 25.5L16 12.5L21.6 25.5M12.5 21.2H19.5", 2.3, ink),
        Kind::Base => {
            p.fill("M10 15.2V23.8C10 25.3 12.7 26.4 16 26.4C19.3 26.4 22 25.3 22 23.8V15.2Z", ink);
            p.fill("M10 15.2C10 13.7 12.7 12.6 16 12.6C19.3 12.6 22 13.7 22 15.2C22 16.7 19.3 17.8 16 17.8C12.7 17.8 10 16.7 10 15.2Z", W);
            p.line("M10 15.4C10 16.9 12.7 18 16 18C19.3 18 22 16.9 22 15.4M10 19.8C10 21.3 12.7 22.4 16 22.4C19.3 22.4 22 21.3 22 19.8", 1.3, c);
        }
        Kind::Drawing => {
            p.line("M10.5 24.5C11 17.5 15 14.5 21.5 14.5", 1.9, ink);
            p.fill("M8.7 22.7H12.3V26.3H8.7ZM19.7 12.7H23.3V16.3H19.7Z", W);
            p.line("M11 14.5H17M21.5 18.5V24.5", 1.4, W.alpha(0.6));
        }
        Kind::Book => {
            p.fill("M16 15.4C14 13.8 11.6 13.3 9 13.5V24C11.6 23.8 14 24.3 16 25.9C18 24.3 20.4 23.8 23 24V13.5C20.4 13.3 18 13.8 16 15.4Z", ink);
            p.line("M16 15.6V25.4", 1.4, c);
        }
        Kind::Key => {
            p.line("M9.6 17a3.4 3.4 0 1 0 6.8 0a3.4 3.4 0 1 0-6.8 0ZM15.4 19.4L22 26M19.6 23.6L21.4 21.8", 2.1, ink);
        }
        _ => {}
    }
}
/// The icon for a file with this ending. Large ones say the ending of those kinds that share a sign.
pub fn file(c: &mut dyn Canvas, ext: &str, r: Rect) {
    let known = kind(ext);
    let (k, color) = known.unwrap_or((Kind::Page, rgb(0x94a3b8)));
    let s = r.w.min(r.h);
    let r = r.center(s, s);
    if k == Kind::Disc {
        return draw(c, Art::Disc, r);
    }
    sheet(&mut Pen { c, r }, k, color);
    if k == Kind::Page && !ext.is_empty() && s >= 18.0 {
        let name: String = ext.chars().take(4).collect::<String>().to_uppercase();
        c.text(&name, rect(r.x + s * 0.2, r.y + s * 0.42, s * 0.6, s * 0.36), s * 0.21, true, Align::Center, rgb(0x5b6f8e));
    }
}

// ── signs ─────────────────────────────────────────────────────────────────────────────────────

/// A sign: what is tinted, what is drawn as a line, and what is filled.
struct Sign(&'static str, &'static str, &'static str);
const fn line(d: &'static str) -> Option<Sign> {
    Some(Sign("", d, ""))
}
const fn tint(area: &'static str, d: &'static str) -> Option<Sign> {
    Some(Sign(area, d, ""))
}
const ROUND: &str = "M3 12a9 9 0 1 0 18 0a9 9 0 1 0-18 0Z";
const PAPER: &str = "M7.5 3H13.5L19 8.5V18.5A2.5 2.5 0 0 1 16.5 21H7.5A2.5 2.5 0 0 1 5 18.5V5.5A2.5 2.5 0 0 1 7.5 3Z";
const MAPPE: &str = "M3 17.5V6.5A2.5 2.5 0 0 1 5.5 4H9A2.5 2.5 0 0 1 10.9 4.9L12.2 6.5H18.5A2.5 2.5 0 0 1 21 9V17.5A2.5 2.5 0 0 1 18.5 20H5.5A2.5 2.5 0 0 1 3 17.5Z";
const PANEL: &str = "M6 4.5H18A3 3 0 0 1 21 7.5V16.5A3 3 0 0 1 18 19.5H6A3 3 0 0 1 3 16.5V7.5A3 3 0 0 1 6 4.5Z";
const NEEDLE: &str = "M9 3.5H15L14.3 9.5L17.5 13.5H6.5L9.7 9.5Z";

fn sign(glyph: char) -> Option<Sign> {
    match glyph {
        g::SETTINGS => tint(
            "M12.6 8a2.9 2.9 0 1 0 5.8 0a2.9 2.9 0 1 0-5.8 0ZM5.6 16a2.9 2.9 0 1 0 5.8 0a2.9 2.9 0 1 0-5.8 0Z",
            "M3.5 8H12.6M18.4 8H20.5M3.5 16H5.6M11.4 16H20.5M12.6 8a2.9 2.9 0 1 0 5.8 0a2.9 2.9 0 1 0-5.8 0ZM5.6 16a2.9 2.9 0 1 0 5.8 0a2.9 2.9 0 1 0-5.8 0Z",
        ),
        g::GLOBE => tint(ROUND, "M3 12a9 9 0 1 0 18 0a9 9 0 1 0-18 0ZM3 12H21M12 3C17 8 17 16 12 21C7 16 7 8 12 3Z"),
        g::UNDO => line("M8.5 5L4.5 9L8.5 13M4.5 9H14.5A5.25 5.25 0 0 1 14.5 19.5H9"),
        g::PIN => tint(NEEDLE, "M9 3.5H15L14.3 9.5L17.5 13.5H6.5L9.7 9.5ZM12 13.5V20.5"),
        g::UNPIN => tint(NEEDLE, "M9 3.5H15L14.3 9.5L17.5 13.5H6.5L9.7 9.5ZM12 13.5V20.5M4 4L20 20"),
        g::MORE => Some(Sign("", "", "M3.6 12a1.7 1.7 0 1 0 3.4 0a1.7 1.7 0 1 0-3.4 0ZM10.3 12a1.7 1.7 0 1 0 3.4 0a1.7 1.7 0 1 0-3.4 0ZM17 12a1.7 1.7 0 1 0 3.4 0a1.7 1.7 0 1 0-3.4 0Z")),
        g::OPEN_WITH => tint(
            "M6.5 6.5H11L17.5 13V17.5A2.5 2.5 0 0 1 15 20H6.5A2.5 2.5 0 0 1 4 17.5V9A2.5 2.5 0 0 1 6.5 6.5Z",
            "M14 4H20V10M20 4L11.5 12.5M17.5 14V17.5A2.5 2.5 0 0 1 15 20H6.5A2.5 2.5 0 0 1 4 17.5V9A2.5 2.5 0 0 1 6.5 6.5H10",
        ),
        g::PANE => tint("M14.5 4.5H18A3 3 0 0 1 21 7.5V16.5A3 3 0 0 1 18 19.5H14.5Z", "M6 4.5H18A3 3 0 0 1 21 7.5V16.5A3 3 0 0 1 18 19.5H6A3 3 0 0 1 3 16.5V7.5A3 3 0 0 1 6 4.5ZM14.5 4.5V19.5"),
        g::SORT => line("M7 5V19M3.6 15.6L7 19L10.4 15.6M13 6.5H20.5M13 12H18.5M13 17.5H16"),
        g::ADD => line("M12 5V19M5 12H19"),
        g::PAGE => tint(PAPER, "M7.5 3H13.5L19 8.5V18.5A2.5 2.5 0 0 1 16.5 21H7.5A2.5 2.5 0 0 1 5 18.5V5.5A2.5 2.5 0 0 1 7.5 3ZM13.5 3V8.5H19"),
        g::FILE => tint(PAPER, "M7.5 3H13.5L19 8.5V18.5A2.5 2.5 0 0 1 16.5 21H7.5A2.5 2.5 0 0 1 5 18.5V5.5A2.5 2.5 0 0 1 7.5 3ZM13.5 3V8.5H19M8.7 12.8H15.3M8.7 16.6H13"),
        g::RECENT => tint(ROUND, "M3 12a9 9 0 1 0 18 0a9 9 0 1 0-18 0ZM12 7V12.3L15.4 14.3"),
        g::PLACE => tint(
            "M8 11H20.2A1.4 1.4 0 0 1 21.5 12.9L19.7 18A2 2 0 0 1 17.8 19.5H4.5Z",
            "M4.5 19.5A1.5 1.5 0 0 1 3 18V6.5A2 2 0 0 1 5 4.5H9L11.5 7H17A2 2 0 0 1 19 9V11M4.5 19.5L6.8 12.3A2 2 0 0 1 8.7 11H20.2A1.4 1.4 0 0 1 21.5 12.9L19.7 18A2 2 0 0 1 17.8 19.5Z",
        ),
        g::DOWNLOAD => line("M12 3.5V15M7.2 10.4L12 15.2L16.8 10.4M4 16V17.5A2.5 2.5 0 0 0 6.5 20H17.5A2.5 2.5 0 0 0 20 17.5V16"),
        g::WINDOWS => tint("M3 9.3V7.5A3 3 0 0 1 6 4.5H18A3 3 0 0 1 21 7.5V9.3Z", "M6 4.5H18A3 3 0 0 1 21 7.5V16.5A3 3 0 0 1 18 19.5H6A3 3 0 0 1 3 16.5V7.5A3 3 0 0 1 6 4.5ZM3 9.3H21"),
        g::BACK => line("M20 12H4.5M11 5.5L4.5 12L11 18.5"),
        g::FORWARD => line("M4 12H19.5M13 5.5L19.5 12L13 18.5"),
        g::UP => line("M12 20V4.5M5.5 11L12 4.5L18.5 11"),
        g::REFRESH => line("M19.5 4.5V9.5H14.5M19.2 9.5A7.7 7.7 0 1 0 19.7 12.8"),
        g::SEARCH => tint("M4 10.5a6.5 6.5 0 1 0 13 0a6.5 6.5 0 1 0-13 0Z", "M4 10.5a6.5 6.5 0 1 0 13 0a6.5 6.5 0 1 0-13 0ZM15.3 15.3L20.5 20.5"),
        g::RIGHT => line("M8.5 4.5L16 12L8.5 19.5"),
        g::DOWN => line("M4.5 8.5L12 16L19.5 8.5"),
        g::CLOSE | g::QUIT => line("M5.5 5.5L18.5 18.5M18.5 5.5L5.5 18.5"),
        g::CUT => tint(
            "M3.7 17.4a2.8 2.8 0 1 0 5.6 0a2.8 2.8 0 1 0-5.6 0ZM14.7 17.4a2.8 2.8 0 1 0 5.6 0a2.8 2.8 0 1 0-5.6 0Z",
            "M3.7 17.4a2.8 2.8 0 1 0 5.6 0a2.8 2.8 0 1 0-5.6 0ZM14.7 17.4a2.8 2.8 0 1 0 5.6 0a2.8 2.8 0 1 0-5.6 0ZM8 15.1L16.8 3.5M16 15.1L7.2 3.5",
        ),
        g::COPY => tint(
            "M11 8.5H18A2.5 2.5 0 0 1 20.5 11V18A2.5 2.5 0 0 1 18 20.5H11A2.5 2.5 0 0 1 8.5 18V11A2.5 2.5 0 0 1 11 8.5Z",
            "M11 8.5H18A2.5 2.5 0 0 1 20.5 11V18A2.5 2.5 0 0 1 18 20.5H11A2.5 2.5 0 0 1 8.5 18V11A2.5 2.5 0 0 1 11 8.5ZM5.8 15.5A2.3 2.3 0 0 1 3.5 13.2V6A2.5 2.5 0 0 1 6 3.5H13.2A2.3 2.3 0 0 1 15.5 5.8",
        ),
        g::PASTE => tint(
            "M7.5 5H16.5A2.5 2.5 0 0 1 19 7.5V18.5A2.5 2.5 0 0 1 16.5 21H7.5A2.5 2.5 0 0 1 5 18.5V7.5A2.5 2.5 0 0 1 7.5 5Z",
            "M9 5H7.5A2.5 2.5 0 0 0 5 7.5V18.5A2.5 2.5 0 0 0 7.5 21H16.5A2.5 2.5 0 0 0 19 18.5V7.5A2.5 2.5 0 0 0 16.5 5H15M10.2 3H13.8A1.2 1.2 0 0 1 15 4.2V5.8A1.2 1.2 0 0 1 13.8 7H10.2A1.2 1.2 0 0 1 9 5.8V4.2A1.2 1.2 0 0 1 10.2 3ZM8.8 12H15.2M8.8 16H13",
        ),
        g::RENAME => tint("M4 20L5 15.6L15.8 4.8A2.4 2.4 0 0 1 19.2 8.2L8.4 19Z", "M4 20L5 15.6L15.8 4.8A2.4 2.4 0 0 1 19.2 8.2L8.4 19ZM13.8 6.8L17.2 10.2M13.5 20H20"),
        g::DELETE => tint(
            "M6 6.5H18L17.2 18.2A2.5 2.5 0 0 1 14.7 20.5H9.3A2.5 2.5 0 0 1 6.8 18.2Z",
            "M4 6.5H20M9 6.5V5A1.5 1.5 0 0 1 10.5 3.5H13.5A1.5 1.5 0 0 1 15 5V6.5M6 6.5L6.8 18.2A2.5 2.5 0 0 0 9.3 20.5H14.7A2.5 2.5 0 0 0 17.2 18.2L18 6.5M10 10.8V16.2M14 10.8V16.2",
        ),
        g::NEW_FOLDER => tint(MAPPE, "M3 17.5V6.5A2.5 2.5 0 0 1 5.5 4H9A2.5 2.5 0 0 1 10.9 4.9L12.2 6.5H18.5A2.5 2.5 0 0 1 21 9V17.5A2.5 2.5 0 0 1 18.5 20H5.5A2.5 2.5 0 0 1 3 17.5ZM12 10.2V16.4M8.9 13.3H15.1"),
        g::FOLDER => tint(MAPPE, MAPPE),
        g::PICTURE => tint(PANEL, "M6 4.5H18A3 3 0 0 1 21 7.5V16.5A3 3 0 0 1 18 19.5H6A3 3 0 0 1 3 16.5V7.5A3 3 0 0 1 6 4.5ZM3.6 17.8L8.8 12.6L12.4 16.2L15.4 13.4L20.6 17.8M14.2 8.9a1.4 1.4 0 1 0 2.8 0a1.4 1.4 0 1 0-2.8 0Z"),
        g::MUSIC => tint(
            "M3.6 17.5a2.7 2.7 0 1 0 5.4 0a2.7 2.7 0 1 0-5.4 0ZM14.6 15.6a2.7 2.7 0 1 0 5.4 0a2.7 2.7 0 1 0-5.4 0Z",
            "M9 17.5V6L20 4V15.6M3.6 17.5a2.7 2.7 0 1 0 5.4 0a2.7 2.7 0 1 0-5.4 0ZM14.6 15.6a2.7 2.7 0 1 0 5.4 0a2.7 2.7 0 1 0-5.4 0Z",
        ),
        g::VIDEO => tint("M5 6H13.5A2.5 2.5 0 0 1 16 8.5V15.5A2.5 2.5 0 0 1 13.5 18H5A2.5 2.5 0 0 1 2.5 15.5V8.5A2.5 2.5 0 0 1 5 6Z", "M5 6H13.5A2.5 2.5 0 0 1 16 8.5V15.5A2.5 2.5 0 0 1 13.5 18H5A2.5 2.5 0 0 1 2.5 15.5V8.5A2.5 2.5 0 0 1 5 6ZM16 10.6L21.5 7.5V16.5L16 13.4"),
        g::ZIP => tint(
            "M4.5 4H19.5A1.5 1.5 0 0 1 21 5.5V7.5A1.5 1.5 0 0 1 19.5 9H4.5A1.5 1.5 0 0 1 3 7.5V5.5A1.5 1.5 0 0 1 4.5 4Z",
            "M4.5 4H19.5A1.5 1.5 0 0 1 21 5.5V7.5A1.5 1.5 0 0 1 19.5 9H4.5A1.5 1.5 0 0 1 3 7.5V5.5A1.5 1.5 0 0 1 4.5 4ZM4.8 9V17.5A2.5 2.5 0 0 0 7.3 20H16.7A2.5 2.5 0 0 0 19.2 17.5V9M10 13H14",
        ),
        g::EXTRACT => tint("M4.5 13H19.5V17A3 3 0 0 1 16.5 20H7.5A3 3 0 0 1 4.5 17Z", "M4.5 13V17A3 3 0 0 0 7.5 20H16.5A3 3 0 0 0 19.5 17V13M12 15.5V4M7.6 8.2L12 3.8L16.4 8.2"),
        g::APP => tint("M9.5 8.5H14.5A1 1 0 0 1 15.5 9.5V14.5A1 1 0 0 1 14.5 15.5H9.5A1 1 0 0 1 8.5 14.5V9.5A1 1 0 0 1 9.5 8.5Z", "M7.5 3.5H16.5A4 4 0 0 1 20.5 7.5V16.5A4 4 0 0 1 16.5 20.5H7.5A4 4 0 0 1 3.5 16.5V7.5A4 4 0 0 1 7.5 3.5ZM9.5 8.5H14.5A1 1 0 0 1 15.5 9.5V14.5A1 1 0 0 1 14.5 15.5H9.5A1 1 0 0 1 8.5 14.5V9.5A1 1 0 0 1 9.5 8.5Z"),
        g::CODE => line("M7.5 7L2.8 12L7.5 17M16.5 7L21.2 12L16.5 17M13.8 5L10.2 19"),
        g::DISK => Some(Sign(
            "M3 13H21V15.5A3 3 0 0 1 18 18.5H6A3 3 0 0 1 3 15.5Z",
            "M6 5.5H18A3 3 0 0 1 21 8.5V15.5A3 3 0 0 1 18 18.5H6A3 3 0 0 1 3 15.5V8.5A3 3 0 0 1 6 5.5ZM3 13H21",
            "M16.1 15.8a1.1 1.1 0 1 0 2.2 0a1.1 1.1 0 1 0-2.2 0Z",
        )),
        g::PC | g::DESKTOP => tint("M5.5 4H18.5A2.5 2.5 0 0 1 21 6.5V14A2.5 2.5 0 0 1 18.5 16.5H5.5A2.5 2.5 0 0 1 3 14V6.5A2.5 2.5 0 0 1 5.5 4Z", "M5.5 4H18.5A2.5 2.5 0 0 1 21 6.5V14A2.5 2.5 0 0 1 18.5 16.5H5.5A2.5 2.5 0 0 1 3 14V6.5A2.5 2.5 0 0 1 5.5 4ZM12 16.5V20M8 20H16"),
        g::GRID => tint(
            "M13.5 4H18.5A1.5 1.5 0 0 1 20 5.5V10.5H13.5ZM4 13.5H10.5V20H5.5A1.5 1.5 0 0 1 4 18.5Z",
            "M5.5 4H10.5V10.5H4V5.5A1.5 1.5 0 0 1 5.5 4ZM13.5 4H18.5A1.5 1.5 0 0 1 20 5.5V10.5H13.5ZM4 13.5H10.5V20H5.5A1.5 1.5 0 0 1 4 18.5ZM13.5 13.5H20V18.5A1.5 1.5 0 0 1 18.5 20H13.5Z",
        ),
        g::LIST => Some(Sign("", "M9 6H20.5M9 12H20.5M9 18H20.5", "M3 6a1.4 1.4 0 1 0 2.8 0a1.4 1.4 0 1 0-2.8 0ZM3 12a1.4 1.4 0 1 0 2.8 0a1.4 1.4 0 1 0-2.8 0ZM3 18a1.4 1.4 0 1 0 2.8 0a1.4 1.4 0 1 0-2.8 0Z")),
        g::EYE => tint("M9 12a3 3 0 1 0 6 0a3 3 0 1 0-6 0Z", "M2.5 12C4.8 7.6 8 5.5 12 5.5C16 5.5 19.2 7.6 21.5 12C19.2 16.4 16 18.5 12 18.5C8 18.5 4.8 16.4 2.5 12ZM9 12a3 3 0 1 0 6 0a3 3 0 1 0-6 0Z"),
        g::TASKS => line("M2.5 12H6.8L9.4 5L14.2 19L16.9 12H21.5"),
        g::BROOM => tint("M8.3 10.34L15.07 15.64C13.34 18.34 12.37 20.88 11.87 23.79L1.15 15.42C3.86 14.23 6.09 12.68 8.3 10.34Z", "M18.7 4L13.65 10.47M11.45 8.74L15.86 12.19C16.57 12.74 16.67 13.59 16.12 14.3L15.07 15.64L8.3 10.34L9.34 9C9.9 8.29 10.74 8.19 11.45 8.74ZM8.3 10.34L15.07 15.64C13.34 18.34 12.37 20.88 11.87 23.79L1.15 15.42C3.86 14.23 6.09 12.68 8.3 10.34ZM7.96 15.15L4.9 18.1M10.64 17.25L8.45 20.87"),
        g::INFO => Some(Sign(ROUND, "M3 12a9 9 0 1 0 18 0a9 9 0 1 0-18 0ZM12 11.2V16.4", "M10.9 7.9a1.1 1.1 0 1 0 2.2 0a1.1 1.1 0 1 0-2.2 0Z")),
        g::CHECK => line("M4.5 12.5L9.6 17.6L19.5 7"),
        g::STOP => {
            const D: &str = "M7.5 5.5H16.5A2 2 0 0 1 18.5 7.5V16.5A2 2 0 0 1 16.5 18.5H7.5A2 2 0 0 1 5.5 16.5V7.5A2 2 0 0 1 7.5 5.5Z";
            tint(D, D)
        }
        g::LEAF => tint("M6.6 17.4C2.5 9.6 8.6 3.8 20.2 3.8C20.6 15.2 14.6 21.2 6.6 17.4Z", "M6.6 17.4C2.5 9.6 8.6 3.8 20.2 3.8C20.6 15.2 14.6 21.2 6.6 17.4ZM4 20.5C6 15.4 9 12 14 9.5"),
        g::PLAY => tint("M7.5 5L18.5 12L7.5 19Z", "M7.5 5L18.5 12L7.5 19Z"),
        g::FILTER => line("M4 6.5H20M7 12H17M10 17.5H14"),
        g::PAUSE => line("M8.5 5.5V18.5M15.5 5.5V18.5"),
        g::SHIELD => tint("M12 3L19.5 5.8V11.5C19.5 16 16.5 19.3 12 21C7.5 19.3 4.5 16 4.5 11.5V5.8Z", "M12 3L19.5 5.8V11.5C19.5 16 16.5 19.3 12 21C7.5 19.3 4.5 16 4.5 11.5V5.8ZM8.7 12L11.1 14.4L15.4 9.8"),
        g::TERMINAL => tint(PANEL, "M6 4.5H18A3 3 0 0 1 21 7.5V16.5A3 3 0 0 1 18 19.5H6A3 3 0 0 1 3 16.5V7.5A3 3 0 0 1 6 4.5ZM7.2 9L10.4 12L7.2 15M12.8 15.2H17"),
        g::SEND => tint("M20.5 3.5L14.2 20.5L10.4 13.6L3.5 9.8Z", "M20.5 3.5L14.2 20.5L10.4 13.6L3.5 9.8ZM20.5 3.5L10.4 13.6"),
        g::MAP => tint("M6 3.5H12.5V14H3.5V6A2.5 2.5 0 0 1 6 3.5Z", "M6 3.5H18A2.5 2.5 0 0 1 20.5 6V18A2.5 2.5 0 0 1 18 20.5H6A2.5 2.5 0 0 1 3.5 18V6A2.5 2.5 0 0 1 6 3.5ZM12.5 3.5V20.5M12.5 10.5H20.5M3.5 14H12.5"),
        g::MIN => line("M4.5 12H19.5"),
        g::MAX => line("M7 4.5H17A2.5 2.5 0 0 1 19.5 7V17A2.5 2.5 0 0 1 17 19.5H7A2.5 2.5 0 0 1 4.5 17V7A2.5 2.5 0 0 1 7 4.5Z"),
        g::RESTORE => line("M6 8.5H13.5A2 2 0 0 1 15.5 10.5V18A2 2 0 0 1 13.5 20H6A2 2 0 0 1 4 18V10.5A2 2 0 0 1 6 8.5ZM8.5 5.8A2 2 0 0 1 10.2 4.5H17.5A2 2 0 0 1 19.5 6.5V13.8A2 2 0 0 1 18.2 15.5"),
        _ => None,
    }
}
/// `size` is how large the sign is to look. `false` if there is no such sign here.
pub fn signed(c: &mut dyn Canvas, glyph: char, r: Rect, size: f32, color: Color) -> bool {
    let Some(Sign(area, line, solid)) = sign(glyph) else { return false };
    let r = r.center(size * 1.18, size * 1.18);
    // Light where it is large, and never thinner than the letters beside it.
    let w = if size < 12.0 { 1.3 } else { 1.35 + (size - 12.0) * 0.045 };
    if !area.is_empty() {
        c.shape(area, r, 24.0, Ink::Fill(color.alpha(color.a * 0.2)));
    }
    if !line.is_empty() {
        c.shape(line, r, 24.0, Ink::Line(w, color));
    }
    if !solid.is_empty() {
        c.shape(solid, r, 24.0, Ink::Fill(color));
    }
    true
}
