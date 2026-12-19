pub struct Board {
    vendor: &'static str,
    name: &'static str,
    pub fans: &'static [(&'static str, &'static str)],
    pub temperatures: &'static [(&'static str, &'static str)],
}

const BOARDS: &[Board] = &[Board {
    vendor: "ASRock",
    name: "B560 Steel Legend",
    fans: &[
        ("Gabinete 3", "Placa"),
        ("Ventilador CPU 1", "CPU"),
        ("Ventilador CPU 2", "CPU"),
        ("Gabinete 1", "Placa"),
        ("Gabinete 2", "Placa"),
        ("Gabinete 4", "Placa"),
        ("Gabinete 5", "Placa"),
    ],
    temperatures: &[("SYSTIN", "Placa"), ("CPUTIN", "Zócalo de la CPU")],
}];

pub fn find(vendor: &str, name: &str) -> Option<&'static Board> {
    BOARDS.iter().find(|b| b.vendor == vendor && b.name == name)
}

impl Board {
    pub fn place(&self, input: &str) -> Option<&'static str> {
        self.temperatures.iter().find(|(label, _)| *label == input).map(|(_, place)| *place)
    }
}

pub fn disk_name(model: &str, bytes: u64) -> String {
    let model = model.trim();
    let brand = match model.split_whitespace().next().unwrap_or("") {
        word if word.starts_with("WD") => "WD".to_owned(),
        word => {
            let mut chars = word.chars();
            chars.next().map(|c| c.to_uppercase().chain(chars.flat_map(char::to_lowercase)).collect()).unwrap_or_default()
        }
    };
    let gigabytes = bytes as f64 / 1e9;
    let size = if gigabytes >= 999.5 {
        let terabytes = (gigabytes / 100.0).round() / 10.0;
        format!("{} TB", terabytes.to_string().replace('.', ","))
    } else {
        format!("{} GB", gigabytes.round())
    };
    if brand.is_empty() { size } else { format!("{brand} {size}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disks_are_named_by_brand_and_marketed_size() {
        assert_eq!(disk_name("KINGSTON SA2000M8250G   ", 488397168 * 512), "Kingston 250 GB");
        assert_eq!(disk_name("WDS100T3XHC-00SJG0", 1953525168 * 512), "WD 1 TB");
        assert_eq!(disk_name("Samsung SSD 990 PRO 2TB", 3907029168 * 512), "Samsung 2 TB");
        assert_eq!(disk_name("", 976773168 * 512), "500 GB");
    }
}
