//! Định dạng dung lượng, ngày tháng để hiển thị.

pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{bytes} B")
    } else {
        format!("{v:.2} {}", UNITS[i])
    }
}

/// Unix timestamp -> "dd/mm/yyyy" (UTC).
pub fn format_date(ts: u64) -> String {
    // Thuật toán civil-from-days của Howard Hinnant.
    let z = (ts / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{d:02}/{m:02}/{y}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn human_size_units() {
        assert_eq!(human_size(500), "500 B");
        assert_eq!(human_size(1536), "1.50 KB");
        assert_eq!(human_size(2_320_887_181), "2.16 GB");
    }

    #[test]
    fn format_date_utc() {
        assert_eq!(format_date(0), "01/01/1970");
        assert_eq!(format_date(1_712_378_383), "06/04/2024");
        assert_eq!(format_date(951_782_400), "29/02/2000");
    }
}
