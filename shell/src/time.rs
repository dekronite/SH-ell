//! Local time and calendar arithmetic.

pub const DAYS: [&str; 7] =
    ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
pub const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September",
    "October", "November", "December",
];

#[derive(Clone, Copy)]
pub struct Now {
    pub year: i64,
    pub month: i64, // 1-12
    pub day: i64,
    pub hour: i64,
    pub minute: i64,
    pub second: i64,
}

pub fn now() -> Now {
    // SAFETY: both calls only write to the values passed to them.
    let tm = unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        tm
    };
    Now {
        year: tm.tm_year as i64 + 1900,
        month: tm.tm_mon as i64 + 1,
        day: tm.tm_mday as i64,
        hour: tm.tm_hour as i64,
        minute: tm.tm_min as i64,
        second: tm.tm_sec as i64,
    }
}

/// Days since 1970-01-01.
pub fn days(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// The date `n` days after 1970-01-01, as (year, month, day).
pub fn date(n: i64) -> (i64, i64, i64) {
    let z = n + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

/// 0 is Sunday.
pub fn weekday(n: i64) -> usize {
    (n + 4).rem_euclid(7) as usize
}

/// Formats with the date patterns bar.json uses: d dd ddd dddd M MM MMM MMMM yy
/// yyyy h hh H HH m mm s ss AP ap, with literal text in single quotes.
pub fn format(pattern: &str, t: &Now) -> String {
    let chars: Vec<char> = pattern.chars().collect();
    let twelve = pattern.contains("AP") || pattern.contains("ap");
    let wd = DAYS[weekday(days(t.year, t.month, t.day))];
    let month = MONTHS[(t.month - 1) as usize];
    let hour = if twelve { (t.hour + 11) % 12 + 1 } else { t.hour };
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\'' {
            i += 1;
            while i < chars.len() && chars[i] != '\'' {
                out.push(chars[i]);
                i += 1;
            }
            i += 1;
            continue;
        }
        if (c == 'A' && chars.get(i + 1) == Some(&'P')) || (c == 'a' && chars.get(i + 1) == Some(&'p')) {
            let half = if t.hour < 12 { "AM" } else { "PM" };
            out += &if c == 'a' { half.to_lowercase() } else { half.into() };
            i += 2;
            continue;
        }
        let n = chars[i..].iter().take_while(|&&x| x == c).count().min(4);
        let pad = |v: i64| if n >= 2 { format!("{v:02}") } else { v.to_string() };
        out += &match c {
            'd' if n == 4 => wd.into(),
            'd' if n == 3 => wd[..3].into(),
            'd' => pad(t.day),
            'M' if n == 4 => month.into(),
            'M' if n == 3 => month[..3].into(),
            'M' => pad(t.month),
            'y' if n == 4 => t.year.to_string(),
            'y' if n >= 2 => format!("{:02}", t.year % 100),
            'h' => pad(hour),
            'H' => pad(t.hour),
            'm' => pad(t.minute),
            's' => pad(t.second),
            _ => std::iter::repeat_n(c, n).collect(),
        };
        i += n;
    }
    out
}
