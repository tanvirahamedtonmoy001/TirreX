//! Files that are not there yet: what programs tell about them before they are dropped. Outlook, browsers and some archivers do it
//! this way. The form is that of `FILEGROUPDESCRIPTORW`.

#[derive(Clone, Debug, PartialEq)]
pub struct Promise {
    /// With `/` between folders.
    pub name: String,
    pub folder: bool,
    pub size: u64,
}

const ONE: usize = 592;
const NAME: usize = 72;
const ATTRIBUTES: u32 = 0x4;
const SIZE: u32 = 0x40;
#[cfg(test)]
const PROGRESS: u32 = 0x4000;
#[cfg(test)]
const UNICODE: u32 = 0x8000_0000;
const FOLDER: u32 = 0x10;
#[cfg(test)]
const NORMAL: u32 = 0x80;

#[cfg(test)]
fn write(all: &[Promise]) -> Vec<u8> {
    let mut b = (all.len() as u32).to_le_bytes().to_vec();
    for p in all {
        let from = b.len();
        b.resize(from + ONE, 0);
        let one = &mut b[from..];
        let mut put = |at: usize, v: u32| one[at..at + 4].copy_from_slice(&v.to_le_bytes());
        put(0, UNICODE | PROGRESS | ATTRIBUTES | if p.folder { 0 } else { SIZE });
        put(36, if p.folder { FOLDER } else { NORMAL });
        put(64, (p.size >> 32) as u32);
        put(68, p.size as u32);
        for (i, u) in p.name.replace('/', "\\").encode_utf16().take(259).enumerate() {
            one[NAME + i * 2..][..2].copy_from_slice(&u.to_le_bytes());
        }
    }
    b
}
/// The names are what somebody else wrote: whoever makes files of them has to check them.
pub fn read(b: &[u8]) -> Vec<Promise> {
    let Some((n, rest)) = b.split_first_chunk::<4>() else { return vec![] };
    let n = u32::from_le_bytes(*n) as usize;
    rest.as_chunks::<ONE>()
        .0
        .iter()
        .take(n)
        .map(|o| {
            let get = |at: usize| u32::from_le_bytes([o[at], o[at + 1], o[at + 2], o[at + 3]]);
            let name: Vec<u16> = o[NAME..].as_chunks::<2>().0.iter().map(|u| u16::from_le_bytes(*u)).take_while(|u| *u != 0).collect();
            let flags = get(0);
            Promise {
                name: String::from_utf16_lossy(&name).replace('\\', "/"),
                folder: flags & ATTRIBUTES != 0 && get(36) & FOLDER != 0,
                size: if flags & SIZE != 0 { (get(64) as u64) << 32 | get(68) as u64 } else { 0 },
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn promises_are_kept() {
        let all = [("Lake", true, 0), ("Lake/1.jpg", false, 5 << 32 | 7), ("Größe ✓.txt", false, 12)].map(|(n, folder, size)| Promise { name: n.into(), folder, size });
        let b = write(&all);
        assert_eq!(b.len(), 4 + 3 * ONE);
        assert_eq!(read(&b), all);
        // Cut short, or with a number that is not true.
        assert_eq!(read(&b[..4 + ONE + 9]).len(), 1);
        assert_eq!(read(&[255, 255, 255, 255]), []);
        assert_eq!(read(&[]), []);
    }
}
