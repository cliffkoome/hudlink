//! Decoding of CPU temperature and energy registers. Pure, so it is tested on every OS; the
//! Windows PawnIO source reads the raw values.
//!
//! References: Intel SDM Vol. 4 (IA32_PACKAGE_THERM_STATUS, MSR_TEMPERATURE_TARGET, RAPL),
//! Linux `drivers/hwmon/k10temp.c` (AMD Zen THM_TCON_CUR_TMP), AMD PPR (RAPL MSRs).

/// Intel package temperature: TjMax minus the digital readout.
pub fn intel_pkg_temp(temperature_target: u64, pkg_therm_status: u64) -> f32 {
    let tjmax = ((temperature_target >> 16) & 0xFF) as f32;
    let readout = ((pkg_therm_status >> 16) & 0x7F) as f32;
    tjmax - readout
}

/// AMD Zen Tctl from SMN register 0x59800 (THM_TCON_CUR_TMP).
pub fn amd_tctl(smn_cur_tmp: u32) -> f32 {
    let mut t = ((smn_cur_tmp >> 21) & 0x7FF) as f32 * 0.125;
    if smn_cur_tmp & (1 << 19) != 0 {
        t -= 49.0; // CUR_TEMP_RANGE_SEL: -49..206 °C range
    }
    t
}

pub const AMD_SMN_THM_TCON_CUR_TMP: u64 = 0x0005_9800;

/// Joules per energy-counter tick, from the RAPL power-unit MSR (Intel 0x606, AMD 0xC0010299).
/// Both put the energy status unit in bits 12:8.
pub fn rapl_energy_unit(power_unit_msr: u64) -> f64 {
    1.0 / (1u64 << ((power_unit_msr >> 8) & 0x1F)) as f64
}

/// Watts from two 32-bit energy counter samples `secs` apart.
pub fn rapl_watts(prev: u64, now: u64, unit_j: f64, secs: f64) -> f32 {
    let (a, b) = (prev & 0xFFFF_FFFF, now & 0xFFFF_FFFF);
    let ticks = if b >= a { b - a } else { b + (1u64 << 32) - a };
    (ticks as f64 * unit_j / secs) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intel_temp() {
        // TjMax 100 (0x64 in bits 23:16), readout 35 (0x23 in bits 22:16) -> 65 °C
        assert_eq!(intel_pkg_temp(0x0064_0000, 0x8823_0000), 65.0);
    }

    #[test]
    fn amd_temp() {
        // 60 °C = 480 * 0.125 -> raw 480 << 21
        assert_eq!(amd_tctl(480 << 21), 60.0);
        // range-select bit: (880 * 0.125) - 49 = 61
        assert_eq!(amd_tctl((880 << 21) | (1 << 19)), 61.0);
    }

    #[test]
    fn rapl() {
        // ESU = 14 -> 1/16384 J per tick (typical Zen); 16384*45 ticks in 1 s = 45 W
        let unit = rapl_energy_unit(14 << 8);
        assert_eq!(unit, 1.0 / 16384.0);
        assert_eq!(rapl_watts(1000, 1000 + 16384 * 45, unit, 1.0), 45.0);
        // wrap at 2^32
        assert_eq!(rapl_watts(0xFFFF_FFFF - 16383, 16384, unit, 1.0), 2.0);
    }
}
