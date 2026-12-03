//! Paired-device filtering and RSSI display, shared by both backends.

/// Nothing Technology's MAC prefix. Buds renamed by the user ("Maya") keep it.
pub const NOTHING_OUI: &str = "2C:BE:EE";

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct BtDevice {
    pub address: String,
    pub name: String,
}

pub fn is_cmf_device(name: &str, address: &str) -> bool {
    let name = name.to_lowercase();
    let address = address.to_uppercase().replace('-', ":");
    name.contains("cmf") || name.contains("nothing") || address.starts_with(NOTHING_OUI)
}

/// Typical range: -40 (great) to -90 (bad).
pub fn rssi_to_bars(rssi: Option<i16>) -> &'static str {
    match rssi {
        None => "",
        Some(r) if r >= -50 => "▮▮▮▮▮",
        Some(r) if r >= -60 => "▮▮▮▮▯",
        Some(r) if r >= -70 => "▮▮▮▯▯",
        Some(r) if r >= -80 => "▮▮▯▯▯",
        Some(_) => "▮▯▯▯▯",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_by_name() {
        assert!(is_cmf_device("CMF Buds Pro 2", "11:22:33:44:55:66"));
        assert!(is_cmf_device("nothing ear (a)", "11:22:33:44:55:66"));
    }

    #[test]
    fn matches_by_oui() {
        assert!(is_cmf_device("Maya", "2C:BE:EE:F0:00:3C"));
        assert!(is_cmf_device("Maya", "2c-be-ee-f0-00-3c"));
    }

    #[test]
    fn rejects_other() {
        assert!(!is_cmf_device("Ratz's AirPods Pro", "00:8A:76:2D:8B:54"));
    }

    #[test]
    fn rssi_bars_thresholds() {
        assert_eq!(rssi_to_bars(None), "");
        assert_eq!(rssi_to_bars(Some(-45)), "▮▮▮▮▮");
        assert_eq!(rssi_to_bars(Some(-50)), "▮▮▮▮▮");
        assert_eq!(rssi_to_bars(Some(-55)), "▮▮▮▮▯");
        assert_eq!(rssi_to_bars(Some(-66)), "▮▮▮▯▯");
        assert_eq!(rssi_to_bars(Some(-80)), "▮▮▯▯▯");
        assert_eq!(rssi_to_bars(Some(-95)), "▮▯▯▯▯");
    }
}
