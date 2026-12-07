use serde::Serialize;
#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum DeviceState {
    Device,
    Unauthorized,
    Offline,
    Other(String),
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Device {
    pub serial: String,
    pub model: Option<String>,
    pub state: DeviceState,
}

pub fn parse_adb_devices(output: &str) -> Vec<Device> {
    output
        .lines()
        .filter_map(|line| {
            let line = line.trim_end();
            if line.is_empty() || line.starts_with("List of devices attached") || line.starts_with('*') {
                return None;
            }
            let mut tokens = line.split_whitespace();
            let serial = tokens.next()?;
            if serial.is_empty() {
                return None;
            }
            let state = match tokens.next()? {
                "device" => DeviceState::Device,
                "unauthorized" => DeviceState::Unauthorized,
                "offline" => DeviceState::Offline,
                other => DeviceState::Other(other.to_string()),
            };
            let model = tokens
                .find_map(|t| t.strip_prefix("model:"))
                .map(|m| m.replace('_', " "));
            Some(Device { serial: serial.to_string(), model, state })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_connected_device() {
        let out = "List of devices attached\n1234abcd\tdevice product:panther model:Pixel_7 device:panther transport_id:1\n";
        let devices = parse_adb_devices(out);
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].serial, "1234abcd");
        assert_eq!(devices[0].model.as_deref(), Some("Pixel 7"));
        assert_eq!(devices[0].state, DeviceState::Device);
    }

    #[test]
    fn unauthorized_and_offline_states() {
        let out = "List of devices attached\nAAAA\tunauthorized\nBBBB\toffline\n";
        let devices = parse_adb_devices(out);
        assert_eq!(devices[0].state, DeviceState::Unauthorized);
        assert_eq!(devices[1].state, DeviceState::Offline);
    }

    #[test]
    fn ignores_header_and_blanks() {
        let out = "List of devices attached\n\n\n";
        assert!(parse_adb_devices(out).is_empty());
    }

    #[test]
    fn parses_real_space_separated_output() {
        let out = "List of devices attached\r\n5d313e7d               device product:lineage_apollon model:M2007J3SY device:apollo transport_id:1\r\n";
        let devices = parse_adb_devices(out);
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].serial, "5d313e7d");
        assert_eq!(devices[0].model.as_deref(), Some("M2007J3SY"));
        assert_eq!(devices[0].state, DeviceState::Device);
    }

    #[test]
    fn parses_multiple_devices() {
        let out = "List of devices attached\nS1\tdevice model:Pixel_7\nS2\tdevice model:Galaxy_S24\n";
        let devices = parse_adb_devices(out);
        assert_eq!(devices.len(), 2);
        assert_eq!(devices[1].model.as_deref(), Some("Galaxy S24"));
    }
}

