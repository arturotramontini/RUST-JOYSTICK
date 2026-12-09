/// Risoluzione nativa del touchpad DualSense (1920 x 1080).
pub const TOUCHPAD_MAX_X: f64 = 1919.0;
pub const TOUCHPAD_MAX_Y: f64 = 1079.0;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TouchFinger {
    pub active: bool,
    pub tracking_id: u8,
    pub x: u16,
    pub y: u16,
}

impl TouchFinger {
    /// Coordinate normalizzate in `0.0..=1.0` se il dito è appoggiato sul touchpad.
    pub fn normalized(&self) -> Option<(f32, f32)> {
        if !self.active {
            return None;
        }
        Some((
            (self.x as f64 / TOUCHPAD_MAX_X) as f32,
            (self.y as f64 / TOUCHPAD_MAX_Y) as f32,
        ))
    }
}

/// Dati grezzi del giroscopio e dell'accelerometro integrati nel DualSense.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MotionData {
    pub gyro: [i16; 3],
    pub accel: [i16; 3],
}

/// Snapshot completo dello stato del controller PlayStation 5 DualSense.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DualSenseState {
    pub is_bluetooth: bool,
    pub report_id: u8,

    // Stick analogici normalizzati in -1.0..=1.0 (X: -1 sinistra / +1 destra, Y: -1 su / +1 giù)
    pub lx: f32,
    pub ly: f32,
    pub rx: f32,
    pub ry: f32,

    // Grilletti analogici normalizzati in 0.0..=1.0
    pub l2_analog: f32,
    pub r2_analog: f32,

    // Tasti azione principali
    pub cross: bool,
    pub circle: bool,
    pub square: bool,
    pub triangle: bool,

    // Dorsali, grilletti digitali e click degli stick
    pub l1: bool,
    pub r1: bool,
    pub l2: bool,
    pub r2: bool,
    pub l3: bool,
    pub r3: bool,

    // Croce direzionale (D-Pad)
    pub dpad_up: bool,
    pub dpad_down: bool,
    pub dpad_left: bool,
    pub dpad_right: bool,

    // Tasti di sistema e touchpad
    pub ps_button: bool,
    pub touchpad_click: bool,
    pub mute_button: bool,
    pub options_button: bool,
    pub create_button: bool,

    // Touchpad capacitivo a 2 dita
    pub finger0: TouchFinger,
    pub finger1: TouchFinger,

    // Sensori di movimento (giroscopio + accelerometro)
    pub motion: MotionData,

    // Batteria stimata (0..=100%)
    pub battery_percent: Option<u8>,
}

impl DualSenseState {
    /// Stick sinistro con deadzone radiale (es. `0.08`), utile nei game loop.
    pub fn left_stick(&self, deadzone: f32) -> (f32, f32) {
        apply_deadzone(self.lx, self.ly, deadzone)
    }

    /// Stick destro con deadzone radiale (es. `0.08`), utile nei game loop.
    pub fn right_stick(&self, deadzone: f32) -> (f32, f32) {
        apply_deadzone(self.rx, self.ry, deadzone)
    }

    /// Vettore normalizzato del D-Pad `(-1..=1, -1..=1)` (Y: -1 su, +1 giù).
    pub fn dpad_vec(&self) -> (f32, f32) {
        let x = (self.dpad_right as i8 - self.dpad_left as i8) as f32;
        let y = (self.dpad_down as i8 - self.dpad_up as i8) as f32;
        (x, y)
    }
}

fn apply_deadzone(x: f32, y: f32, deadzone: f32) -> (f32, f32) {
    let mag = (x * x + y * y).sqrt();
    if mag < deadzone || deadzone >= 1.0 {
        return (0.0, 0.0);
    }
    let scaled = ((mag - deadzone) / (1.0 - deadzone)).min(1.0);
    let factor = scaled / mag;
    (x * factor, y * factor)
}

#[inline]
fn norm_axis(raw: u8) -> f32 {
    ((raw as f32 - 127.5) / 127.5).clamp(-1.0, 1.0)
}

#[inline]
fn norm_trigger(raw: u8) -> f32 {
    raw as f32 / 255.0
}

#[inline]
fn read_i16_le(bytes: &[u8]) -> i16 {
    i16::from_le_bytes([bytes[0], bytes[1]])
}

fn parse_finger(bytes: &[u8]) -> TouchFinger {
    let contact = bytes[0];
    let active = (contact & 0x80) == 0;
    let tracking_id = contact & 0x7F;
    let x = (((bytes[2] & 0x0F) as u16) << 8) | (bytes[1] as u16);
    let y = ((bytes[3] as u16) << 4) | (((bytes[2] & 0xF0) >> 4) as u16);
    TouchFinger {
        active,
        tracking_id,
        x,
        y,
    }
}

fn decode_dpad(nibble: u8) -> (bool, bool, bool, bool) {
    match nibble & 0x0F {
        0 => (true, false, false, false),  // Up
        1 => (true, false, false, true),   // Up-Right
        2 => (false, false, false, true),  // Right
        3 => (false, true, false, true),   // Down-Right
        4 => (false, true, false, false),  // Down
        5 => (false, true, true, false),   // Down-Left
        6 => (false, false, true, false),  // Left
        7 => (true, false, true, false),   // Up-Left
        _ => (false, false, false, false), // Center (8)
    }
}

/// Decodifica un report HID grezzo proveniente dal DualSense (USB/macOS `0x01` o Bluetooth `0x31`).
/// Ritorna `None` se il report non contiene dati completi (es. BT short report `0x01` da 10 byte).
pub fn parse_hid_report(report: &[u8]) -> Option<DualSenseState> {
    if report.is_empty() {
        return None;
    }

    let report_id = report[0];

    // USB / macOS HID virtualizzato: Report ID 0x01 (>= 42 byte), offset base = 0
    // Bluetooth esteso: Report ID 0x31 (>= 43 byte), offset base = 1
    let (is_bluetooth, off) = match report_id {
        0x01 if report.len() >= 42 => (false, 0usize),
        0x31 if report.len() >= 43 => (true, 1usize),
        _ => return None,
    };

    let lx = norm_axis(report[1 + off]);
    let ly = norm_axis(report[2 + off]);
    let rx = norm_axis(report[3 + off]);
    let ry = norm_axis(report[4 + off]);

    let l2_analog = norm_trigger(report[5 + off]);
    let r2_analog = norm_trigger(report[6 + off]);

    let buttons0 = report[8 + off];
    let buttons1 = report[9 + off];
    let buttons2 = report[10 + off];

    let (dpad_up, dpad_down, dpad_left, dpad_right) = decode_dpad(buttons0);
    let square = (buttons0 & 0x10) != 0;
    let cross = (buttons0 & 0x20) != 0;
    let circle = (buttons0 & 0x40) != 0;
    let triangle = (buttons0 & 0x80) != 0;

    let l1 = (buttons1 & 0x01) != 0;
    let r1 = (buttons1 & 0x02) != 0;
    let l2 = (buttons1 & 0x04) != 0;
    let r2 = (buttons1 & 0x08) != 0;
    let create_button = (buttons1 & 0x10) != 0;
    let options_button = (buttons1 & 0x20) != 0;
    let l3 = (buttons1 & 0x40) != 0;
    let r3 = (buttons1 & 0x80) != 0;

    let ps_button = (buttons2 & 0x01) != 0;
    let touchpad_click = (buttons2 & 0x02) != 0;
    let mute_button = (buttons2 & 0x04) != 0;

    let motion = MotionData {
        gyro: [
            read_i16_le(&report[16 + off..18 + off]),
            read_i16_le(&report[18 + off..20 + off]),
            read_i16_le(&report[20 + off..22 + off]),
        ],
        accel: [
            read_i16_le(&report[22 + off..24 + off]),
            read_i16_le(&report[24 + off..26 + off]),
            read_i16_le(&report[26 + off..28 + off]),
        ],
    };

    let finger0 = parse_finger(&report[33 + off..37 + off]);
    let finger1 = parse_finger(&report[37 + off..41 + off]);

    let battery_percent = if report.len() > 53 + off {
        let raw = report[53 + off] & 0x0F;
        Some(((raw.min(10)) * 10).min(100))
    } else {
        None
    };

    Some(DualSenseState {
        is_bluetooth,
        report_id,
        lx,
        ly,
        rx,
        ry,
        l2_analog,
        r2_analog,
        cross,
        circle,
        square,
        triangle,
        l1,
        r1,
        l2,
        r2,
        l3,
        r3,
        dpad_up,
        dpad_down,
        dpad_left,
        dpad_right,
        ps_button,
        touchpad_click,
        mute_button,
        options_button,
        create_button,
        finger0,
        finger1,
        motion,
        battery_percent,
    })
}

/// Effetto meccanico per i grilletti adattivi L2 / R2 del DualSense.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TriggerEffect {
    /// Nessuna resistenza (rilascia il motore del grilletto).
    #[default]
    Off,
    /// Resistenza continua uniforme a partire da `start` (0..=255) con intensità `force` (0..=255).
    Continuous { start: u8, force: u8 },
    /// Resistenza localizzata (scatto/arma) tra `start` e `end` con forza `force`.
    Section { start: u8, end: u8, force: u8 },
    /// Vibrazione meccanica del grilletto a `frequency` Hz, `amplitude` (0..=63), da `position` (0..=137).
    Vibration {
        frequency: u8,
        amplitude: u8,
        position: u8,
    },
}

/// Stato completo di output (feedback) da inviare al controller DualSense.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DualSenseOutput {
    /// Motore vibrazione sinistro (pesante / basse frequenze), 0..=255.
    pub rumble_left: u8,
    /// Motore vibrazione destro (leggero / alte frequenze), 0..=255.
    pub rumble_right: u8,
    /// Colore RGB della barra luminosa attorno al touchpad (`None` = non modifica).
    pub lightbar: Option<[u8; 3]>,
    /// Maschera 5 bit dei LED bianchi giocatore sotto il touchpad (`0x00..=0x1F`, `None` = non modifica).
    pub player_leds: Option<u8>,
    /// LED del tasto Mute (`0` = spento, `1` = acceso, `2` = pulsante, `None` = non modifica).
    pub mute_led: Option<u8>,
    /// Effetto grilletto adattivo sinistro (L2).
    pub left_trigger: Option<TriggerEffect>,
    /// Effetto grilletto adattivo destro (R2).
    pub right_trigger: Option<TriggerEffect>,
}

impl DualSenseOutput {
    /// Output di azzeramento completo (motori spenti, grilletti liberi, lightbar spenta, player LED spenti).
    pub fn reset() -> Self {
        Self {
            rumble_left: 0,
            rumble_right: 0,
            lightbar: Some([0, 0, 0]),
            player_leds: Some(0),
            mute_led: Some(0),
            left_trigger: Some(TriggerEffect::Off),
            right_trigger: Some(TriggerEffect::Off),
        }
    }
}

fn crc32_update(mut crc: u32, bytes: &[u8]) -> u32 {
    for &byte in bytes {
        crc ^= byte as u32;
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    crc
}

/// Calcola il CRC-32 IEEE per gli Output Report Bluetooth (`0x31`) del DualSense con seed `0xA2`.
pub fn crc32_dualsense_bt(report_without_crc: &[u8]) -> u32 {
    let crc = crc32_update(0xFFFF_FFFF, &[0xA2]);
    !crc32_update(crc, report_without_crc)
}

fn encode_trigger(dst: &mut [u8], effect: TriggerEffect) {
    dst.fill(0);
    match effect {
        TriggerEffect::Off => {
            dst[0] = 0x05;
        }
        TriggerEffect::Continuous { start, force } => {
            dst[0] = 0x01;
            dst[1] = start;
            dst[2] = force;
        }
        TriggerEffect::Section { start, end, force } => {
            dst[0] = 0x02;
            dst[1] = start;
            dst[2] = end.max(start.saturating_add(1));
            dst[3] = force;
        }
        TriggerEffect::Vibration {
            frequency,
            amplitude,
            position,
        } => {
            dst[0] = 0x06;
            dst[1] = frequency;
            dst[2] = amplitude.min(63);
            dst[3] = position.min(137);
        }
    }
}

/// Riempie il payload comune da 47 byte condiviso tra USB (`0x02`) e Bluetooth (`0x31`).
pub fn fill_common_output_payload(common: &mut [u8; 47], output: &DualSenseOutput) {
    common.fill(0);

    // Bit 0 (compatible vibration) + Bit 1 (haptics select) per abilitare l'emulazione rumble
    let mut valid_flag0: u8 = 0x01 | 0x02;
    let mut valid_flag1: u8 = 0x00;

    common[2] = output.rumble_right;
    common[3] = output.rumble_left;

    if let Some(mute) = output.mute_led {
        valid_flag1 |= 0x01;
        common[8] = mute.min(2);
    }

    if let Some(rt) = output.right_trigger {
        valid_flag0 |= 0x04;
        encode_trigger(&mut common[10..21], rt);
    }

    if let Some(lt) = output.left_trigger {
        valid_flag0 |= 0x08;
        encode_trigger(&mut common[21..32], lt);
    }

    if let Some(mask) = output.player_leds {
        valid_flag1 |= 0x10;
        // Bit 5 (0x20) = aggiornamento immediato senza fade
        common[43] = (mask & 0x1F) | 0x20;
    }

    if let Some([r, g, b]) = output.lightbar {
        valid_flag1 |= 0x04;
        common[44] = r;
        common[45] = g;
        common[46] = b;
    }

    common[0] = valid_flag0;
    common[1] = valid_flag1;
}

/// Costruisce un Output Report USB (`0x02`, 48 byte).
pub fn build_usb_output_report(output: &DualSenseOutput) -> [u8; 48] {
    let mut buf = [0u8; 48];
    buf[0] = 0x02;
    let mut common = [0u8; 47];
    fill_common_output_payload(&mut common, output);
    buf[1..48].copy_from_slice(&common);
    buf
}

/// Costruisce un Output Report Bluetooth (`0x31`, 78 byte inclusi seq/tag e CRC-32).
pub fn build_bt_output_report(output: &DualSenseOutput, seq: u8) -> [u8; 78] {
    let mut buf = [0u8; 78];
    buf[0] = 0x31;
    buf[1] = (seq & 0x0F) << 4;
    buf[2] = 0x10; // DS_OUTPUT_TAG
    let mut common = [0u8; 47];
    fill_common_output_payload(&mut common, output);
    buf[3..50].copy_from_slice(&common);
    let crc = crc32_dualsense_bt(&buf[..74]);
    buf[74..78].copy_from_slice(&crc.to_le_bytes());
    buf
}

/// Costruisce il pacchetto di inizializzazione Bluetooth che disattiva il fade blu di boot
/// così che i colori RGB della lightbar abbiano effetto immediato.
pub fn build_bt_lightbar_init_report(seq: u8) -> [u8; 78] {
    let mut buf = [0u8; 78];
    buf[0] = 0x31;
    buf[1] = (seq & 0x0F) << 4;
    buf[2] = 0x10;
    buf[3 + 38] = 0x02; // valid_flag2: lightbar setup control
    buf[3 + 41] = 0x02; // lightbar_setup: light out (rilascia animazione boot)
    let crc = crc32_dualsense_bt(&buf[..74]);
    buf[74..78].copy_from_slice(&crc.to_le_bytes());
    buf
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bluetooth_report_0x31() {
        let mut buf = [0u8; 78];
        buf[0] = 0x31;
        buf[1] = 0x02;
        buf[2] = 255; // LX = +1.0
        buf[3] = 0;   // LY = -1.0
        buf[4] = 128; // RX ~= 0
        buf[5] = 128; // RY ~= 0
        buf[6] = 255; // L2 = 1.0
        buf[7] = 128; // R2 ~= 0.5
        buf[9] = 0x28; // D-pad neutral (8) + Cross (0x20)
        buf[10] = 0x42; // R1 (0x02) + L3 (0x40)
        buf[11] = 0x02; // Touchpad click
        buf[34] = 5;
        buf[35] = 0xC0;
        buf[36] = 0xC3;
        buf[37] = 0x21;
        buf[38] = 0x80;
        buf[54] = 0x09;

        let st = parse_hid_report(&buf).expect("should parse BT report");
        assert!(st.is_bluetooth);
        assert!((st.lx - 1.0).abs() < 0.01);
        assert!((st.ly + 1.0).abs() < 0.01);
        assert!((st.l2_analog - 1.0).abs() < 0.01);
        assert!(st.cross);
        assert!(!st.circle);
        assert!(st.r1);
        assert!(st.l3);
        assert!(st.touchpad_click);
        assert!(st.finger0.active);
        assert_eq!(st.finger0.tracking_id, 5);
        assert_eq!(st.finger0.x, 960);
        assert_eq!(st.finger0.y, 540);
        assert!(!st.finger1.active);
        assert_eq!(st.battery_percent, Some(90));
    }

    #[test]
    fn parses_usb_report_0x01() {
        let mut buf = [0u8; 64];
        buf[0] = 0x01;
        buf[1] = 128;
        buf[2] = 128;
        buf[8] = 0x80; // D-pad Up (0) + Triangle (0x80)
        buf[10] = 0x04; // Mute
        buf[33] = 0x01;
        buf[34] = 0x10;
        buf[35] = 0x00;
        buf[36] = 0x02;
        buf[37] = 0x80;

        let st = parse_hid_report(&buf).expect("should parse USB report");
        assert!(!st.is_bluetooth);
        assert!(st.dpad_up);
        assert!(st.triangle);
        assert!(st.mute_button);
        assert!(st.finger0.active);
        assert_eq!(st.finger0.x, 0x10);
        assert_eq!(st.finger0.y, 32);
        assert_eq!(st.left_stick(0.1), (0.0, 0.0));
    }

    #[test]
    fn ignores_short_bt_report() {
        let buf = [0x01u8; 10];
        assert!(parse_hid_report(&buf).is_none());
    }

    #[test]
    fn crc32_ieee_matches_standard_vector() {
        let crc = !crc32_update(0xFFFF_FFFF, b"123456789");
        assert_eq!(crc, 0xCBF4_3926);
    }

    #[test]
    fn builds_usb_and_bt_output_reports() {
        let out = DualSenseOutput {
            rumble_left: 200,
            rumble_right: 120,
            lightbar: Some([255, 64, 16]),
            player_leds: Some(0b00100),
            mute_led: Some(1),
            left_trigger: Some(TriggerEffect::Off),
            right_trigger: Some(TriggerEffect::Off),
        };

        let usb = build_usb_output_report(&out);
        assert_eq!(usb[0], 0x02);
        assert_eq!(usb[1], 0x01 | 0x02 | 0x04 | 0x08);
        assert_eq!(usb[2], 0x01 | 0x04 | 0x10);
        assert_eq!(usb[3], 120); // motor_right
        assert_eq!(usb[4], 200); // motor_left
        assert_eq!(usb[9], 1); // mute_led
        assert_eq!(usb[11], 0x05); // right trigger Off
        assert_eq!(usb[22], 0x05); // left trigger Off
        assert_eq!(usb[44], 0x24); // player_leds + instant bit
        assert_eq!(usb[45], 255);
        assert_eq!(usb[46], 64);
        assert_eq!(usb[47], 16);

        let bt = build_bt_output_report(&out, 3);
        assert_eq!(bt[0], 0x31);
        assert_eq!(bt[1], 0x30);
        assert_eq!(bt[2], 0x10);
        assert_eq!(&bt[3..50], &usb[1..48]);
        let expected_crc = crc32_dualsense_bt(&bt[..74]).to_le_bytes();
        assert_eq!(&bt[74..78], &expected_crc);
    }
}
