//! The shared libraries an Android `.so` asks for (its `DT_NEEDED`
//! entries), read from the ELF file itself.
//!
//! Only what `cargo rge apk` needs: little-endian ELF32 and ELF64 (every
//! Android ABI), the section headers, the `SHT_DYNAMIC` section and the
//! string table its `sh_link` names, and the `PT_LOAD` alignments of the
//! program headers. The file is read with seeks, never
//! whole: a debug game library is a hundred megabytes. Deciding which
//! libraries to bundle is `libraries.rs`.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use anyhow::{bail, Context, Result};

const MAGIC: &[u8; 4] = b"\x7fELF";
const CLASS_32: u8 = 1;
const CLASS_64: u8 = 2;
const LITTLE_ENDIAN: u8 = 1;
const SHT_DYNAMIC: u32 = 6;
const DT_NULL: u64 = 0;
const DT_NEEDED: u64 = 1;
const PT_LOAD: u32 = 1;
/// Section and dynamic sections far larger than any library has are a
/// corrupt file, not an allocation to make.
const MAX_TABLE: u64 = 64 << 20;

/// The `DT_NEEDED` names of the ELF file at `path`, in file order.
pub(crate) fn needed(path: &Path) -> Result<Vec<String>> {
    let mut file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    needed_from(&mut file).with_context(|| format!("reading the ELF file {}", path.display()))
}

/// The layout facts that differ between ELF32 and ELF64.
struct Class {
    wide: bool,
}

impl Class {
    fn word(&self, bytes: &[u8], at: usize) -> u64 {
        if self.wide {
            u64::from_le_bytes(bytes[at..at + 8].try_into().expect("8 bytes"))
        } else {
            u64::from(u32_at(bytes, at))
        }
    }
}

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(bytes[at..at + 2].try_into().expect("2 bytes"))
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("4 bytes"))
}

/// One section header's fields this reader uses.
struct Section {
    kind: u32,
    offset: u64,
    size: u64,
    link: u32,
}

/// The alignments of the file's loadable segments (`PT_LOAD` `p_align`),
/// in file order. A 64-bit library loads on 16 KiB-page devices only when
/// each is at least 16 KiB.
pub(crate) fn load_alignments(path: &Path) -> Result<Vec<u64>> {
    let mut file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    load_alignments_from(&mut file)
        .with_context(|| format!("reading the ELF file {}", path.display()))
}

fn load_alignments_from(file: &mut (impl Read + Seek)) -> Result<Vec<u64>> {
    let (class, header) = read_header(file)?;
    let (offset, entry_size, count) = if class.wide {
        (
            class.word(&header, 0x20),
            u16_at(&header, 0x36),
            u16_at(&header, 0x38),
        )
    } else {
        (
            class.word(&header, 0x1C),
            u16_at(&header, 0x2A),
            u16_at(&header, 0x2C),
        )
    };
    if count == 0 {
        return Ok(Vec::new());
    }
    let minimum = if class.wide { 56 } else { 32 };
    if usize::from(entry_size) < minimum {
        bail!("program headers of {entry_size} bytes are too small");
    }
    let table = read_at(file, offset, u64::from(entry_size) * u64::from(count))?;
    Ok(table
        .chunks_exact(usize::from(entry_size))
        .filter(|entry| u32_at(entry, 0) == PT_LOAD)
        .map(|entry| {
            if class.wide {
                class.word(entry, 48)
            } else {
                class.word(entry, 28)
            }
        })
        .collect())
}

/// The ELF header, checked: little-endian, 32- or 64-bit.
fn read_header(file: &mut (impl Read + Seek)) -> Result<(Class, [u8; 64])> {
    file.seek(SeekFrom::Start(0))
        .context("seeking in the file")?;
    let mut header = [0u8; 64];
    file.read_exact(&mut header[..52])
        .context("the file is too short for an ELF header")?;
    if &header[..4] != MAGIC {
        bail!("not an ELF file");
    }
    if header[5] != LITTLE_ENDIAN {
        bail!("not a little-endian ELF file");
    }
    let class = match header[4] {
        CLASS_32 => Class { wide: false },
        CLASS_64 => {
            file.read_exact(&mut header[52..64])
                .context("the file is too short for an ELF64 header")?;
            Class { wide: true }
        }
        other => bail!("unknown ELF class {other}"),
    };
    Ok((class, header))
}

fn needed_from(file: &mut (impl Read + Seek)) -> Result<Vec<String>> {
    let (class, header) = read_header(file)?;
    let (section_offset, entry_size, count) = if class.wide {
        (
            class.word(&header, 0x28),
            u16_at(&header, 0x3A),
            u16_at(&header, 0x3C),
        )
    } else {
        (
            class.word(&header, 0x20),
            u16_at(&header, 0x2E),
            u16_at(&header, 0x30),
        )
    };
    let minimum = if class.wide { 64 } else { 40 };
    if usize::from(entry_size) < minimum {
        bail!("section headers of {entry_size} bytes are too small");
    }
    let table = read_at(
        file,
        section_offset,
        u64::from(entry_size) * u64::from(count),
    )?;
    let sections: Vec<Section> = table
        .chunks_exact(usize::from(entry_size))
        .map(|entry| {
            if class.wide {
                Section {
                    kind: u32_at(entry, 4),
                    offset: class.word(entry, 24),
                    size: class.word(entry, 32),
                    link: u32_at(entry, 40),
                }
            } else {
                Section {
                    kind: u32_at(entry, 4),
                    offset: class.word(entry, 16),
                    size: class.word(entry, 20),
                    link: u32_at(entry, 24),
                }
            }
        })
        .collect();
    let Some(dynamic) = sections.iter().find(|section| section.kind == SHT_DYNAMIC) else {
        // A static library or object: it asks for nothing at load time.
        return Ok(Vec::new());
    };
    let strings = sections
        .get(dynamic.link as usize)
        .context("the dynamic section names no string table")?;
    let strings = read_at(file, strings.offset, strings.size)?;
    let entries = read_at(file, dynamic.offset, dynamic.size)?;
    let entry_size = if class.wide { 16 } else { 8 };
    let mut names = Vec::new();
    for entry in entries.chunks_exact(entry_size) {
        let tag = class.word(entry, 0);
        let value = class.word(entry, entry_size / 2);
        match tag {
            DT_NULL => break,
            DT_NEEDED => {
                let start = usize::try_from(value)
                    .ok()
                    .filter(|&start| start < strings.len())
                    .context("a DT_NEEDED entry points outside the string table")?;
                let end = strings[start..]
                    .iter()
                    .position(|&byte| byte == 0)
                    .map(|length| start + length)
                    .context("a DT_NEEDED name is not terminated")?;
                names.push(
                    String::from_utf8(strings[start..end].to_vec())
                        .context("a DT_NEEDED name is not UTF-8")?,
                );
            }
            _ => {}
        }
    }
    Ok(names)
}

fn read_at(file: &mut (impl Read + Seek), offset: u64, size: u64) -> Result<Vec<u8>> {
    if size > MAX_TABLE {
        bail!("a table of {size} bytes is larger than any library holds");
    }
    file.seek(SeekFrom::Start(offset))
        .context("seeking in the file")?;
    let mut bytes = vec![0u8; size as usize];
    file.read_exact(&mut bytes)
        .context("the file ends inside a table its header names")?;
    Ok(bytes)
}

/// Builds minimal shared libraries for tests: a header, a string table, a
/// dynamic section and the section header table.
#[cfg(test)]
pub(crate) mod fixture {
    /// A little-endian ELF file of the given class whose dynamic section
    /// asks for `needed`.
    pub(crate) fn shared_library(wide: bool, needed: &[&str]) -> Vec<u8> {
        shared_library_aligned(wide, needed, &[])
    }

    /// The same, with one `PT_LOAD` program header per `alignments`
    /// entry, after a `PT_DYNAMIC` one that is not counted.
    pub(crate) fn shared_library_aligned(
        wide: bool,
        needed: &[&str],
        alignments: &[u64],
    ) -> Vec<u8> {
        let header_size = if wide { 64 } else { 52 };
        let mut strings = vec![0u8];
        let mut offsets = Vec::new();
        for name in needed {
            offsets.push(strings.len() as u64);
            strings.extend_from_slice(name.as_bytes());
            strings.push(0);
        }
        let mut dynamic = Vec::new();
        let mut push = |tag: u64, value: u64| {
            if wide {
                dynamic.extend_from_slice(&tag.to_le_bytes());
                dynamic.extend_from_slice(&value.to_le_bytes());
            } else {
                dynamic.extend_from_slice(&(tag as u32).to_le_bytes());
                dynamic.extend_from_slice(&(value as u32).to_le_bytes());
            }
        };
        // A tag that is not DT_NEEDED is skipped.
        push(14, 1);
        for offset in &offsets {
            push(1, *offset);
        }
        push(0, 0);
        let strings_at = header_size as u64;
        let dynamic_at = strings_at + strings.len() as u64;
        let sections_at = dynamic_at + dynamic.len() as u64;
        let entry_size: u16 = if wide { 64 } else { 40 };
        let program_at = sections_at + 3 * u64::from(entry_size);
        let program_size: u16 = if wide { 56 } else { 32 };
        let program_count = if alignments.is_empty() {
            0
        } else {
            alignments.len() as u16 + 1
        };

        let mut file = vec![0u8; header_size];
        file[..4].copy_from_slice(b"\x7fELF");
        file[4] = if wide { 2 } else { 1 };
        file[5] = 1;
        if wide {
            file[0x28..0x30].copy_from_slice(&sections_at.to_le_bytes());
            file[0x3A..0x3C].copy_from_slice(&entry_size.to_le_bytes());
            file[0x3C..0x3E].copy_from_slice(&3u16.to_le_bytes());
            file[0x20..0x28].copy_from_slice(&program_at.to_le_bytes());
            file[0x36..0x38].copy_from_slice(&program_size.to_le_bytes());
            file[0x38..0x3A].copy_from_slice(&program_count.to_le_bytes());
        } else {
            file[0x20..0x24].copy_from_slice(&(sections_at as u32).to_le_bytes());
            file[0x2E..0x30].copy_from_slice(&entry_size.to_le_bytes());
            file[0x30..0x32].copy_from_slice(&3u16.to_le_bytes());
            file[0x1C..0x20].copy_from_slice(&(program_at as u32).to_le_bytes());
            file[0x2A..0x2C].copy_from_slice(&program_size.to_le_bytes());
            file[0x2C..0x2E].copy_from_slice(&program_count.to_le_bytes());
        }
        file.extend_from_slice(&strings);
        file.extend_from_slice(&dynamic);
        // Null, string table (type 3), dynamic (type 6, linked to 1).
        for (kind, offset, size, link) in [
            (0u32, 0u64, 0u64, 0u32),
            (3, strings_at, strings.len() as u64, 0),
            (6, dynamic_at, dynamic.len() as u64, 1),
        ] {
            let mut entry = vec![0u8; usize::from(entry_size)];
            entry[4..8].copy_from_slice(&kind.to_le_bytes());
            if wide {
                entry[24..32].copy_from_slice(&offset.to_le_bytes());
                entry[32..40].copy_from_slice(&size.to_le_bytes());
                entry[40..44].copy_from_slice(&link.to_le_bytes());
            } else {
                entry[16..20].copy_from_slice(&(offset as u32).to_le_bytes());
                entry[20..24].copy_from_slice(&(size as u32).to_le_bytes());
                entry[24..28].copy_from_slice(&link.to_le_bytes());
            }
            file.extend_from_slice(&entry);
        }
        if !alignments.is_empty() {
            // PT_DYNAMIC (2), then the loads (1).
            for (kind, align) in
                std::iter::once((2u32, 8u64)).chain(alignments.iter().map(|&align| (1u32, align)))
            {
                let mut entry = vec![0u8; usize::from(program_size)];
                entry[0..4].copy_from_slice(&kind.to_le_bytes());
                if wide {
                    entry[48..56].copy_from_slice(&align.to_le_bytes());
                } else {
                    entry[28..32].copy_from_slice(&(align as u32).to_le_bytes());
                }
                file.extend_from_slice(&entry);
            }
        }
        file
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    #[test]
    fn needed_names_come_from_both_classes() {
        for wide in [false, true] {
            let bytes = fixture::shared_library(wide, &["libc++_shared.so", "libm.so", "libc.so"]);
            assert_eq!(
                needed_from(&mut Cursor::new(bytes)).unwrap(),
                ["libc++_shared.so", "libm.so", "libc.so"],
                "wide: {wide}"
            );
        }
        let none = fixture::shared_library(true, &[]);
        assert!(needed_from(&mut Cursor::new(none)).unwrap().is_empty());
    }

    #[test]
    fn load_alignments_come_from_the_program_headers() {
        for wide in [false, true] {
            let bytes = fixture::shared_library_aligned(wide, &["libc.so"], &[0x4000, 0x1000]);
            assert_eq!(
                load_alignments_from(&mut Cursor::new(bytes.clone())).unwrap(),
                [0x4000, 0x1000]
            );
            // The sections are still found with program headers present.
            assert_eq!(needed_from(&mut Cursor::new(bytes)).unwrap(), ["libc.so"]);
        }
        let none = fixture::shared_library(true, &[]);
        assert!(load_alignments_from(&mut Cursor::new(none))
            .unwrap()
            .is_empty());
    }

    #[test]
    fn other_files_are_errors() {
        assert!(needed_from(&mut Cursor::new(b"not an elf file at all, no".repeat(4))).is_err());
        let mut truncated = fixture::shared_library(true, &["liblog.so"]);
        truncated.truncate(100);
        assert!(needed_from(&mut Cursor::new(truncated)).is_err());
    }

    /// The real reader against a library the NDK ships, when one is
    /// installed where the SDK default puts it.
    #[test]
    fn reads_an_ndk_library_when_one_is_installed() {
        let Some(home) = std::env::var_os("ANDROID_NDK_HOME") else {
            return;
        };
        let prebuilt = Path::new(&home).join("toolchains/llvm/prebuilt");
        let Ok(hosts) = std::fs::read_dir(&prebuilt) else {
            return;
        };
        for host in hosts.flatten() {
            let library = host
                .path()
                .join("sysroot/usr/lib/aarch64-linux-android/libc++_shared.so");
            if library.is_file() {
                let names = needed(&library).unwrap();
                assert!(names.iter().any(|name| name == "libc.so"), "{names:?}");
                let alignments = load_alignments(&library).unwrap();
                assert!(!alignments.is_empty(), "{alignments:?}");
            }
        }
    }
}
