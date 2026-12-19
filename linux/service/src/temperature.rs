use crate::board;
use crate::files;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

const SMOOTHING_WINDOW: usize = 3;
const ZONES: [&str; 6] = ["CPU", "GPU", "Placa", "SSD", "Red", "Otros"];
const PLAUSIBLE: std::ops::RangeInclusive<f64> = 0.5..=150.0;
const DETAILED: [&str; 2] = ["Placa", "SSD"];

struct Sensor {
    zone: &'static str,
    name: String,
    channel: String,
    input: PathBuf,
}

pub struct BoardFan {
    pub id: String,
    pub name: String,
    pub zone: &'static str,
    input: PathBuf,
    pwm: Option<PathBuf>,
}

pub struct Zone {
    pub name: &'static str,
    pub max: f64,
    pub average: f64,
    pub count: usize,
    pub sensors: Vec<(usize, f64)>,
}

pub struct Temperatures {
    sensors: Vec<Sensor>,
    package: Option<PathBuf>,
    pub fans: Vec<BoardFan>,
    recent: VecDeque<f64>,
    buf: Vec<u8>,
}

pub fn zone_of(driver: &str) -> &'static str {
    match driver {
        "coretemp" | "k10temp" => "CPU",
        "nvme" => "SSD",
        d if d.starts_with("nct6") || d.starts_with("it87") => "Placa",
        d if d.starts_with("r8169") => "Red",
        _ => "Otros",
    }
}

pub fn smooth(recent: &mut VecDeque<f64>, hottest: f64) -> f64 {
    recent.push_back(hottest);
    if recent.len() > SMOOTHING_WINDOW {
        recent.pop_front();
    }
    recent.iter().sum::<f64>() / recent.len() as f64
}

pub fn summarize(readings: &[(&'static str, usize, f64)]) -> Vec<Zone> {
    let mut zones: Vec<(Zone, usize)> = Vec::new();
    for &(name, sensor, value) in readings {
        let zone = match zones.iter_mut().position(|(z, _)| z.name == name) {
            Some(i) => {
                let (zone, count) = &mut zones[i];
                zone.max = zone.max.max(value);
                zone.average += value;
                *count += 1;
                zone
            }
            None => {
                zones.push((Zone { name, max: value, average: value, count: 0, sensors: Vec::new() }, 1));
                &mut zones.last_mut().unwrap().0
            }
        };
        if DETAILED.contains(&name) {
            zone.sensors.push((sensor, value));
        }
    }
    zones
        .into_iter()
        .map(|(mut zone, count)| {
            zone.average /= count as f64;
            zone.count = count;
            zone
        })
        .collect()
}

fn celsius(path: &Path, buf: &mut Vec<u8>) -> Option<f64> {
    let value = files::value::<f64>(path, buf)? / 1000.0;
    PLAUSIBLE.contains(&value).then_some(value)
}

fn is_package(label: &str) -> bool {
    label.starts_with("Package id") || label == "Tctl" || label == "Tdie"
}

fn board_keeps(board: Option<&board::Board>, label: Option<&str>) -> bool {
    match (board, label) {
        (Some(board), Some(label)) => board.place(label).is_some(),
        (Some(_), None) => false,
        (None, label) => !label.is_some_and(|l| l.starts_with("PECI")),
    }
}

fn disk_name(hwmon: &Path) -> Option<String> {
    let device = hwmon.join("device");
    let model = files::text(device.join("model"))?;
    let namespace = std::fs::read_dir(&device)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join("size").exists() && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("nvme")))
        .min()?;
    let sectors: u64 = files::text(namespace.join("size"))?.parse().ok()?;
    Some(board::disk_name(&model, sectors * 512))
}

impl Temperatures {
    pub fn new() -> Temperatures {
        let mut sensors = Vec::new();
        let mut fans = Vec::new();
        let mut package = None;
        let board = board::find(
            &files::text("/sys/class/dmi/id/board_vendor").unwrap_or_default(),
            &files::text("/sys/class/dmi/id/board_name").unwrap_or_default(),
        );
        let mut hwmons: Vec<PathBuf> =
            std::fs::read_dir("/sys/class/hwmon").into_iter().flatten().flatten().map(|e| e.path()).collect();
        hwmons.sort();
        for hwmon in hwmons {
            let driver = files::text(hwmon.join("name")).unwrap_or_default();
            let zone = zone_of(&driver);
            let disk = if zone == "SSD" { disk_name(&hwmon) } else { None };
            let board = if zone == "Placa" { board } else { None };
            let mut entries: Vec<String> = std::fs::read_dir(&hwmon)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.ends_with("_input"))
                .collect();
            entries.sort();
            for entry in entries {
                let base = entry.trim_end_matches("_input");
                let label = files::text(hwmon.join(format!("{base}_label")));
                if base.starts_with("temp") {
                    let input = hwmon.join(&entry);
                    if zone == "CPU" && package.is_none() && label.as_deref().is_some_and(is_package) {
                        package = Some(input.clone());
                    }
                    if zone == "Placa" && !board_keeps(board, label.as_deref()) {
                        continue;
                    }
                    let place = board.zip(label.as_deref()).and_then(|(b, l)| b.place(l));
                    let (name, channel) = match (place, disk.clone()) {
                        (Some(place), _) => (place.to_owned(), label.unwrap_or_default()),
                        (None, Some(disk)) => (disk, String::new()),
                        (None, None) => (label.unwrap_or_default(), String::new()),
                    };
                    sensors.push(Sensor { zone, name, channel, input });
                } else if let Some(channel) = base.strip_prefix("fan") {
                    let mapped = channel.parse::<usize>().ok().and_then(|n| board?.fans.get(n.checked_sub(1)?));
                    let name = label
                        .or_else(|| mapped.map(|(name, _)| (*name).to_owned()))
                        .unwrap_or_else(|| format!("Ventilador {channel}"));
                    let fan_zone = mapped.map_or(zone, |(_, zone)| *zone);
                    let pwm = Some(hwmon.join(format!("pwm{channel}"))).filter(|p| p.exists());
                    fans.push(BoardFan { id: format!("{driver}-{base}"), name, zone: fan_zone, input: hwmon.join(&entry), pwm });
                }
            }
        }
        if package.is_none() {
            package = sensors.iter().find(|s| s.zone == "CPU").map(|s| s.input.clone());
        }
        Temperatures { sensors, package, fans, recent: VecDeque::new(), buf: Vec::with_capacity(64) }
    }

    pub fn peak(&mut self, gpu: Option<f64>) -> Option<f64> {
        let cpu = self.package.as_deref().and_then(|path| celsius(path, &mut self.buf));
        let hottest = match (cpu, gpu) {
            (Some(c), Some(g)) => c.max(g),
            (c, g) => c.or(g)?,
        };
        Some(smooth(&mut self.recent, hottest))
    }

    pub fn zones(&mut self, gpu: Option<f64>) -> Vec<Zone> {
        let readings: Vec<_> = self
            .sensors
            .iter()
            .enumerate()
            .filter_map(|(i, s)| Some((s.zone, i, celsius(&s.input, &mut self.buf)?)))
            .collect();
        let mut zones = summarize(&readings);
        if let Some(g) = gpu {
            zones.push(Zone { name: "GPU", max: g, average: g, count: 1, sensors: Vec::new() });
        }
        zones.sort_by_key(|z| ZONES.iter().position(|&name| name == z.name));
        zones
    }

    pub fn sensor_name(&self, index: usize) -> (&str, &str) {
        self.sensors.get(index).map_or(("", ""), |s| (s.name.as_str(), s.channel.as_str()))
    }

    pub fn fan_rpm(&mut self, index: usize) -> Option<f64> {
        files::value(&self.fans.get(index)?.input, &mut self.buf)
    }

    pub fn fan_pwm(&mut self, index: usize) -> Option<f64> {
        let raw: f64 = files::value(self.fans.get(index)?.pwm.as_ref()?, &mut self.buf)?;
        Some(raw / 255.0 * 100.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoothing_averages_the_last_three_peaks() {
        let mut recent = VecDeque::new();
        assert_eq!(smooth(&mut recent, 60.0), 60.0);
        assert_eq!(smooth(&mut recent, 66.0), 63.0);
        assert_eq!(smooth(&mut recent, 66.0), 64.0);
        assert_eq!(smooth(&mut recent, 72.0), 68.0);
    }

    #[test]
    fn zones_keep_first_seen_order_with_max_and_average() {
        let zones =
            summarize(&[("CPU", 0, 40.0), ("CPU", 1, 50.0), ("GPU", 2, 55.0), ("SSD", 3, 35.0), ("CPU", 4, 45.0), ("SSD", 5, 41.0)]);
        let summary: Vec<_> = zones.iter().map(|z| (z.name, z.max, z.average, z.count, z.sensors.clone())).collect();
        assert_eq!(
            summary,
            [
                ("CPU", 50.0, 45.0, 3, vec![]),
                ("GPU", 55.0, 55.0, 1, vec![]),
                ("SSD", 41.0, 38.0, 2, vec![(3, 35.0), (5, 41.0)])
            ]
        );
    }

    #[test]
    fn a_mapped_board_keeps_only_its_wired_inputs_and_others_drop_peci() {
        let board = board::find("ASRock", "B560 Steel Legend");
        assert!(board_keeps(board, Some("SYSTIN")));
        assert!(!board_keeps(board, Some("AUXTIN0")));
        assert!(board_keeps(None, Some("AUXTIN0")));
        assert!(!board_keeps(None, Some("PECI Agent 0")));
    }

    #[test]
    fn classifies_hwmon_drivers_into_zones() {
        assert_eq!(zone_of("coretemp"), "CPU");
        assert_eq!(zone_of("nvme"), "SSD");
        assert_eq!(zone_of("nct6798"), "Placa");
        assert_eq!(zone_of("r8169_0_500:00"), "Red");
        assert_eq!(zone_of("hidpp_battery_0"), "Otros");
    }
}
