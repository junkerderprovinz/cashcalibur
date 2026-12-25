use std::path::Path;

/// Bounds the work of a start on a machine with a shelf of disks.
const MOST_DISKS: usize = 16;

/// What board makers ship in place of a real identifier.
const FILLERS: [&str; 7] = [
    "03000200-0400-0500-0006-000700080009",
    "12345678-1234-5678-90ab-cddeefaabbcc",
    "not settable",
    "not specified",
    "not present",
    "to be filled by o.e.m.",
    "default string",
];

/// What a Linux machine is known by, below `/sys`: the mainboard, or without a
/// usable name of it the disks built in. Any one of them opens the key, so they
/// never go into a log.
pub fn ids(sys: &Path) -> Vec<String> {
    let board = read(&sys.join("class/dmi/id/product_uuid"));
    if board.is_some() {
        return board.into_iter().collect();
    }
    let Ok(blocks) = std::fs::read_dir(sys.join("block")) else { return vec![] };
    let disk = |block: std::io::Result<std::fs::DirEntry>| {
        let block = block.ok()?.path();
        let removable = std::fs::read_to_string(block.join("removable")).is_ok_and(|r| r.trim() == "1");
        if removable { None } else { read(&block.join("wwid")).or_else(|| read(&block.join("device/wwid"))) }
    };
    let mut disks: Vec<String> = blocks.filter_map(disk).collect();
    disks.sort();
    disks.dedup();
    disks.truncate(MOST_DISKS);
    disks
}

fn read(path: &Path) -> Option<String> {
    let id = std::fs::read_to_string(path).ok()?.trim().to_lowercase();
    usable(&id).then_some(id)
}

/// Whether an identifier can tell one machine from another.
fn usable(id: &str) -> bool {
    let mut signs: Vec<char> = id.chars().filter(|c| !matches!(c, '-' | ' ' | '.')).collect();
    signs.sort();
    signs.dedup();
    id.len() >= 8 && signs.len() > 2 && !FILLERS.contains(&id) && !numbered(id)
}

/// Whether this is a name QEMU makes up for a disk that was given none. It
/// counts them from the same start on every machine.
fn numbered(id: &str) -> bool {
    let serial = id.split(' ').next_back().and_then(|word| word.strip_prefix("qm"));
    id.starts_with("eui.525400000000") || serial.is_some_and(|serial| serial.bytes().all(|b| b.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    fn machine(files: &[(&str, &str)]) -> Vec<String> {
        let sys = TempDir::new().unwrap();
        for (name, text) in files {
            let path = sys.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, format!("{text}\n")).unwrap();
        }
        ids(sys.path())
    }

    #[test]
    fn the_mainboard_names_the_machine() {
        let found = machine(&[("class/dmi/id/product_uuid", "4C4C4544-0042-3510-8052-B7C04F4E3732"), ("block/sda/wwid", "eui.0025385b21404321")]);
        assert_eq!(found, ["4c4c4544-0042-3510-8052-b7c04f4e3732"]);
    }

    #[test]
    fn disks_name_a_machine_whose_mainboard_has_no_name() {
        for filler in ["00000000-0000-0000-0000-000000000000", "03000200-0400-0500-0006-000700080009", "To be filled by O.E.M.", ""] {
            let found = machine(&[
                ("class/dmi/id/product_uuid", filler),
                ("block/sda/device/wwid", "naa.5000c500a1b2c3d4"),
                ("block/sda/removable", "0"),
                ("block/sdb/device/wwid", "naa.5000c500a1b2c3d4"),
                ("block/sdb/removable", "0"),
                ("block/sdc/device/wwid", "t10.usb stick 1234"),
                ("block/sdc/removable", "1"),
                ("block/nvme0n1/wwid", "eui.0025385b21404321"),
                ("block/nvme0n1/removable", "0"),
                ("block/loop0/removable", "0"),
            ]);
            assert_eq!(found, ["eui.0025385b21404321", "naa.5000c500a1b2c3d4"], "{filler}");
        }
        assert!(machine(&[]).is_empty());
    }

    #[test]
    fn names_that_every_virtual_machine_gives_its_disks_name_none() {
        let sata = |serial: &str| format!("t10.ATA     {:<40}{serial:<20}", "QEMU HARDDISK");
        let found = machine(&[
            ("block/sda/device/wwid", &sata("QM00001")),
            ("block/sdb/device/wwid", &sata("QM00013")),
            ("block/nvme0n1/wwid", "eui.5254000000000001"),
        ]);
        assert!(found.is_empty(), "{found:?}");
        assert_eq!(machine(&[("block/sda/device/wwid", &sata("made-up-4711"))]).len(), 1, "a serial somebody has set");
    }
}
