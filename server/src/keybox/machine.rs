use std::path::{Path, PathBuf};

/// Bounds the work of a start on a machine with a shelf of disks.
const MOST_DISKS: usize = 16;

/// What board makers ship in place of a real identifier.
const FILLERS: [&str; 8] = [
    "00020003-0004-0005-0006-000700080009",
    "03000200-0400-0500-0006-000700080009",
    "12345678-1234-5678-90ab-cddeefaabbcc",
    "not settable",
    "not specified",
    "not present",
    "to be filled by o.e.m.",
    "default string",
];

/// What this machine is known by. Any one of them opens the key, so they never go
/// into a log.
#[derive(Default)]
pub struct Ids {
    /// Whoever takes away the disk with the data does not have these.
    pub good: Vec<String>,
    /// The rest, which only opens what an older version has sealed to it.
    pub weak: Vec<String>,
}

/// Something below `/sys/block`: a disk, or what is made up of other ones.
struct Block {
    /// Name and number of the whole and of its partitions.
    parts: Vec<(String, String)>,
    /// What it is made up of.
    slaves: Vec<String>,
    /// Whether there is a device behind it, as opposed to a file or memory.
    real: bool,
    removable: bool,
    built_in: bool,
    id: Option<String>,
}

/// Looks below `/sys` for the mainboard, or without a usable name of it for the
/// disks. `data` is the number of the device with the data, and unless it leads
/// to the disks below it, any of them could be the one.
pub fn ids(sys: &Path, data: Option<&str>) -> Ids {
    let board = read(&sys.join("class/dmi/id/product_uuid"));
    let blocks = blocks(sys);
    let good = match &board {
        Some(id) if is_uuid(id) => vec![id.clone()],
        _ => data.and_then(|number| holding(&blocks, number)).map_or(vec![], |home| {
            let away = |b: &&Block| b.built_in && !home.iter().any(|h| h.id == b.id);
            names(blocks.iter().filter(away))
        }),
    };
    let weak = board.into_iter().chain(names(blocks.iter().filter(|b| !b.removable))).filter(|id| !good.contains(id)).collect();
    Ids { good, weak }
}

/// The number of the device a folder is on, the way `/sys` writes it.
#[cfg(unix)]
pub fn device(folder: &Path) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let number = folder.metadata().ok()?.dev();
    Some(format!("{}:{}", rustix::fs::major(number), rustix::fs::minor(number)))
}

#[cfg(not(unix))]
pub fn device(_folder: &Path) -> Option<String> {
    None
}

fn names<'a>(blocks: impl Iterator<Item = &'a Block>) -> Vec<String> {
    let mut names: Vec<String> = blocks.filter_map(|b| b.id.clone()).collect();
    names.sort();
    names.dedup();
    names.truncate(MOST_DISKS);
    names
}

fn blocks(sys: &Path) -> Vec<Block> {
    entries(&sys.join("block")).iter().map(|path| block(path)).collect()
}

fn block(path: &Path) -> Block {
    let partitions = entries(path).into_iter().filter(|part| part.join("partition").exists());
    let removable = text(&path.join("removable"));
    Block {
        parts: partitions.chain([path.to_owned()]).filter_map(|part| Some((name(&part)?, text(&part.join("dev"))?))).collect(),
        slaves: entries(&path.join("slaves")).iter().filter_map(|slave| name(slave)).collect(),
        real: path.join("device").exists(),
        removable: removable.as_deref() == Some("1"),
        built_in: removable.as_deref() == Some("0") && !outside(path),
        id: read(&path.join("wwid")).or_else(|| read(&path.join("device/wwid"))),
    }
}

/// The disks below a device, or None if there may be more than can be seen.
fn holding<'a>(blocks: &'a [Block], number: &str) -> Option<Vec<&'a Block>> {
    let mut found = vec![blocks.iter().find(|b| b.parts.iter().any(|(_, n)| n == number))?];
    let mut at = 0;
    while let Some(block) = found.get(at).copied() {
        if block.slaves.is_empty() && !block.real {
            return None;
        }
        for slave in &block.slaves {
            let below = blocks.iter().find(|b| b.parts.iter().any(|(name, _)| name == slave))?;
            if !found.iter().any(|known| std::ptr::eq(*known, below)) {
                found.push(below);
            }
        }
        at += 1;
    }
    Some(found)
}

/// Whether a disk is on USB or, by iSCSI, in another machine. Neither calls
/// itself removable.
fn outside(path: &Path) -> bool {
    let way = |part: &str| ["usb", "session"].iter().filter_map(|way| part.strip_prefix(way)).any(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    path.canonicalize().map_or(true, |path| path.iter().any(|part| part.to_str().is_some_and(way)))
}

fn entries(folder: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(folder).map_or(vec![], |list| list.filter_map(|entry| Some(entry.ok()?.path())).collect())
}

fn name(path: &Path) -> Option<String> {
    Some(path.file_name()?.to_str()?.to_owned())
}

fn text(path: &Path) -> Option<String> {
    Some(std::fs::read_to_string(path).ok()?.trim().to_owned())
}

fn read(path: &Path) -> Option<String> {
    text(path).map(|id| id.to_lowercase()).filter(|id| usable(id))
}

fn is_uuid(id: &str) -> bool {
    let groups: Vec<&str> = id.split('-').collect();
    groups.iter().map(|g| g.len()).eq([8, 4, 4, 4, 12]) && groups.concat().bytes().all(|b| b.is_ascii_hexdigit())
}

/// Whether an identifier can tell one machine from another.
fn usable(id: &str) -> bool {
    let mut signs: Vec<char> = id.chars().filter(|c| !matches!(c, '-' | ' ' | '.')).collect();
    signs.sort();
    signs.dedup();
    id.len() >= 8 && signs.len() > 2 && !FILLERS.contains(&id) && !numbered(id)
}

/// Whether this is a name QEMU makes up for a disk that was given none. It
/// counts them from the same start on every machine, or names them after the slot.
fn numbered(id: &str) -> bool {
    let serial = id.split(' ').next_back().and_then(|word| word.strip_prefix("qm"));
    id.starts_with("eui.525400000000")
        || serial.is_some_and(|serial| serial.bytes().all(|b| b.is_ascii_digit()))
        || id.contains("qemu") && id.contains("drive-")
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    const BOARD: &str = "class/dmi/id/product_uuid";
    const ONE: &str = "naa.5000c500a1b2c3d4";
    const TWO: &str = "eui.0025385b21404321";

    /// What is found in these files below `/sys` with the data on this device.
    fn machine(files: &[(&str, &str)], data: &str) -> Ids {
        machine_at("sys", files, data)
    }

    fn machine_at(place: &str, files: &[(&str, &str)], data: &str) -> Ids {
        let folder = TempDir::new().unwrap();
        let sys = folder.path().join(place);
        for (name, text) in files {
            let path = sys.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, format!("{text}\n")).unwrap();
        }
        ids(&sys, Some(data))
    }

    /// Two built-in disks, the first with two partitions.
    const DISKS: [(&str, &str); 10] = [
        ("block/sda/dev", "8:0"),
        ("block/sda/removable", "0"),
        ("block/sda/device/wwid", ONE),
        ("block/sda/sda1/dev", "8:1"),
        ("block/sda/sda1/partition", "1"),
        ("block/sda/sda2/dev", "8:2"),
        ("block/sda/sda2/partition", "2"),
        ("block/nvme0n1/dev", "259:0"),
        ("block/nvme0n1/removable", "0"),
        ("block/nvme0n1/device/wwid", TWO),
    ];

    fn with(more: &[(&'static str, &'static str)]) -> Vec<(&'static str, &'static str)> {
        [&DISKS, more].concat()
    }

    #[test]
    fn the_mainboard_names_the_machine() {
        let found = machine(&with(&[(BOARD, "4C4C4544-0042-3510-8052-B7C04F4E3732")]), "8:1");
        assert_eq!(found.good, ["4c4c4544-0042-3510-8052-b7c04f4e3732"]);
        assert_eq!(found.weak, [TWO, ONE]);
    }

    #[test]
    fn disks_without_the_data_name_a_machine_whose_mainboard_has_no_name() {
        for filler in ["00000000-0000-0000-0000-000000000000", "03000200-0400-0500-0006-000700080009", "To be filled by O.E.M.", ""] {
            for (data, away, home) in [("8:2", TWO, ONE), ("8:0", TWO, ONE), ("259:0", ONE, TWO)] {
                let found = machine(&with(&[(BOARD, filler)]), data);
                assert_eq!((found.good, found.weak), (vec![away.to_owned()], vec![home.to_owned()]), "{filler} {data}");
            }
        }
    }

    #[test]
    fn a_name_that_is_no_uuid_is_weak() {
        let found = machine(&[(BOARD, "Board serial 4711")], "8:1");
        assert_eq!((found.good, found.weak), (vec![], vec!["board serial 4711".to_owned()]));
    }

    #[test]
    fn every_disk_below_the_data_is_left_out() {
        let encrypted = [("block/dm-0/dev", "253:0"), ("block/dm-0/slaves/sda2/partition", "2")];
        assert_eq!(machine(&with(&encrypted), "253:0").good, [TWO]);

        let raid = [("block/md0/dev", "9:0"), ("block/md0/slaves/sda1/partition", "1"), ("block/md0/slaves/nvme0n1/dev", "259:0")];
        let on_top = [("block/dm-1/dev", "253:1"), ("block/dm-1/slaves/md0/dev", "9:0")];
        for data in ["9:0", "253:1"] {
            let found = machine(&with(&[&raid[..], &on_top].concat()), data);
            assert_eq!((found.good, found.weak), (vec![], vec![TWO.to_owned(), ONE.to_owned()]), "{data}");
        }
    }

    #[test]
    fn no_disk_counts_unless_the_one_with_the_data_is_found() {
        let odd = [
            ("block/loop0/dev", "7:0"),
            ("block/loop0/removable", "0"),
            ("block/md1/dev", "9:1"),
            ("block/dm-2/dev", "253:2"),
            ("block/dm-2/slaves/sdz1/partition", "1"),
        ];
        for data in ["0:52", "7:0", "9:1", "253:2"] {
            let found = machine(&with(&odd), data);
            assert_eq!((found.good, found.weak), (vec![], vec![TWO.to_owned(), ONE.to_owned()]), "{data}");
        }
        let sys = TempDir::new().unwrap();
        assert!(ids(sys.path(), None).good.is_empty());
    }

    #[test]
    fn a_disk_that_can_be_unplugged_is_weak() {
        let stick = [("block/sdc/removable", "1"), ("block/sdc/device/wwid", "t10.usb stick 1234")];
        let found = machine(&with(&stick), "8:1");
        assert_eq!((found.good, found.weak), (vec![TWO.to_owned()], vec![ONE.to_owned()]));
        for place in ["devices/usb2/2-1", "devices/host3/session1"] {
            let found = machine_at(place, &DISKS, "8:1");
            assert_eq!((found.good, found.weak), (vec![], vec![TWO.to_owned(), ONE.to_owned()]), "{place}");
        }
    }

    #[test]
    fn a_second_way_to_the_disk_with_the_data_is_no_other_disk() {
        let twin = [("block/sdb/dev", "8:16"), ("block/sdb/removable", "0"), ("block/sdb/device/wwid", ONE)];
        assert_eq!(machine(&with(&twin), "8:1").good, [TWO]);
    }

    #[test]
    fn names_that_every_virtual_machine_gives_its_disks_name_none() {
        let sata = |serial: &str| format!("t10.ATA     {:<40}{serial:<20}", "QEMU HARDDISK");
        let found = machine(
            &[
                ("block/sda/device/wwid", &sata("QM00001")),
                ("block/sdb/device/wwid", &sata("QM00013")),
                ("block/sdc/device/wwid", "t10.QEMU    QEMU HARDDISK   drive-scsi0"),
                ("block/nvme0n1/wwid", "eui.5254000000000001"),
            ],
            "8:1",
        );
        assert!(found.good.is_empty() && found.weak.is_empty());
        assert_eq!(machine(&[("block/sda/device/wwid", &sata("made-up-4711"))], "8:1").weak.len(), 1, "a serial somebody has set");
    }
}
