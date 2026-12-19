use crate::files;
use std::fs::File;
use std::os::unix::fs::FileExt;

const UDEV_DMI: &str = "/run/udev/data/+dmi:id";
const SPD: &str = "/sys/bus/i2c/drivers/ee1004";
const XMP_OFFSET: u64 = 384;
const XMP_LEN: usize = 48;

#[derive(Default, PartialEq, Debug)]
pub struct Modules {
    pub kind: String,
    pub count: usize,
    pub size: Option<u64>,
    pub configured: Option<u32>,
    pub rated: Option<u32>,
}

#[derive(Default, Clone)]
struct Slot {
    kind: String,
    size: u64,
    speed: Option<u32>,
    configured: Option<u32>,
}

pub fn parse_udev(text: &str) -> Modules {
    let mut slots: Vec<Slot> = Vec::new();
    for line in text.lines() {
        let Some(rest) = line.strip_prefix("E:MEMORY_DEVICE_") else { continue };
        let Some((index, rest)) = rest.split_once('_') else { continue };
        let Some((key, value)) = rest.split_once('=') else { continue };
        let Ok(index) = index.parse::<usize>() else { continue };
        if index >= 64 {
            continue;
        }
        if slots.len() <= index {
            slots.resize(index + 1, Slot::default());
        }
        let slot = &mut slots[index];
        match key {
            "TYPE" => slot.kind = value.to_owned(),
            "SIZE" => slot.size = value.parse().unwrap_or(0),
            "SPEED_MTS" => slot.speed = value.parse().ok(),
            "CONFIGURED_SPEED_MTS" => slot.configured = value.parse().ok(),
            _ => {}
        }
    }
    let present: Vec<&Slot> = slots.iter().filter(|s| s.size > 0).collect();
    let Some(first) = present.first() else { return Modules::default() };
    Modules {
        kind: first.kind.clone(),
        count: present.len(),
        size: present.iter().all(|s| s.size == first.size).then_some(first.size),
        configured: present.iter().filter_map(|s| s.configured).min(),
        rated: present.iter().filter_map(|s| s.speed).min(),
    }
}

pub fn xmp_speed(block: &[u8]) -> Option<u32> {
    if block.len() < XMP_LEN || block[0] != 0x0C || block[1] != 0x4A || block[2] & 1 == 0 {
        return None;
    }
    let picoseconds = i32::from(block[12]) * 125 + i32::from(block[47] as i8);
    if picoseconds <= 0 {
        return None;
    }
    let steps = (2_000_000.0 / f64::from(picoseconds) * 3.0 / 400.0).round();
    Some((steps * 400.0 / 3.0).round() as u32)
}

fn spd_rated() -> Option<u32> {
    let mut block = [0u8; XMP_LEN];
    std::fs::read_dir(SPD)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let file = File::open(entry.path().join("eeprom")).ok()?;
            file.read_exact_at(&mut block, XMP_OFFSET).ok()?;
            xmp_speed(&block)
        })
        .min()
}

impl Modules {
    pub fn read() -> Modules {
        let mut modules = files::text(UDEV_DMI).map(|t| parse_udev(&t)).unwrap_or_default();
        if modules.count > 0
            && let Some(rated) = spd_rated()
        {
            modules.rated = Some(rated);
        }
        modules
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UDEV: &str = "E:ID_VENDOR=ASRock\n\
E:MEMORY_DEVICE_0_SIZE=8589934592\nE:MEMORY_DEVICE_0_TYPE=DDR4\nE:MEMORY_DEVICE_0_SPEED_MTS=2667\n\
E:MEMORY_DEVICE_0_CONFIGURED_SPEED_MTS=3200\nE:MEMORY_DEVICE_1_PRESENT=0\n\
E:MEMORY_DEVICE_2_SIZE=8589934592\nE:MEMORY_DEVICE_2_TYPE=DDR4\nE:MEMORY_DEVICE_2_SPEED_MTS=2667\n\
E:MEMORY_DEVICE_2_CONFIGURED_SPEED_MTS=2933\n";

    #[test]
    fn counts_populated_slots_and_keeps_the_slowest_speeds() {
        let modules = parse_udev(UDEV);
        let expected = Modules {
            kind: "DDR4".to_owned(),
            count: 2,
            size: Some(8589934592),
            configured: Some(2933),
            rated: Some(2667),
        };
        assert_eq!(modules, expected);
    }

    #[test]
    fn mixed_module_sizes_have_no_common_size() {
        let text = "E:MEMORY_DEVICE_0_SIZE=8589934592\nE:MEMORY_DEVICE_1_SIZE=17179869184\n";
        assert_eq!(parse_udev(text).size, None);
    }

    #[test]
    fn xmp_profile_one_speed_snaps_to_the_ddr_step() {
        let mut block = [0u8; XMP_LEN];
        block[..3].copy_from_slice(&[0x0C, 0x4A, 0x01]);
        block[12] = 5;
        assert_eq!(xmp_speed(&block), Some(3200));
        block[47] = (-70i8) as u8;
        assert_eq!(xmp_speed(&block), Some(3600));
        block[2] = 0;
        assert_eq!(xmp_speed(&block), None);
    }
}
