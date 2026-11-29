pub fn html(line: &str) -> String {
    line.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub fn cell(line: &str) -> String {
    let line = match line.split_once("${{") {
        Some((stem, _)) => stem.trim_end(),
        None => line,
    };
    html(line).replace('|', "\\|")
}

/// Seconds since the epoch of an ISO 8601 UTC timestamp.
pub fn epoch_of(stamp: &str) -> Option<i64> {
    let (date, time) = stamp.split_once('T')?;
    let mut date = date.split('-').map(|part| part.parse::<i64>().ok());
    let (year, month, day) = (date.next()??, date.next()??, date.next()??);
    let mut clock = time.trim_end_matches('Z').split(':').map(|part| part.split('.').next().and_then(|whole| whole.parse::<i64>().ok()));
    let (hours, minutes, seconds) = (clock.next()??, clock.next()??, clock.next()??);
    let year = if month <= 2 { year - 1 } else { year };
    let (era, day_of_year) = (year.div_euclid(400), (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1);
    let year_of_era = year - era * 400;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    Some((era * 146_097 + day_of_era - 719_468) * 86_400 + hours * 3600 + minutes * 60 + seconds)
}
