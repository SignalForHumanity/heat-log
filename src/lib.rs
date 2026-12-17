//! Turns a home thermometer's CSV export into an hour-by-hour check against a
//! heat law. The default is New York City's (NYC Admin. Code §27-2029):
//!
//! - Heat season is October 1 to May 31.
//! - 6am to 10pm: at least 68°F inside whenever it is below 55°F outside.
//! - 10pm to 6am: at least 62°F inside, whatever the outdoor temperature.
//!
//! [`Rule::from_id`] adds Chicago, Massachusetts, Washington DC, Philadelphia,
//! Minnesota and custom rules, and maximum-temperature ("cooling") rules for
//! Maryland, Los Angeles County, Phoenix, Tucson, Tempe, Dallas and custom
//! cooling rules (see [`Rule::COOLING_IDS`]).
//!
//! All parsing and checking happens here, in plain Rust; `web/` is a thin page
//! around [`check_csv_for`], [`rule_summary`] and [`date_range`].

use std::collections::BTreeMap;
use wasm_bindgen::prelude::*;

/// One clock hour, in the logger's local time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Hour {
    pub y: i32,
    pub m: u32,
    pub d: u32,
    pub h: u32,
}

/// Hourly mean temperatures in °F, plus anything the reader should know.
#[derive(Debug, Default)]
pub struct Series {
    pub hours: BTreeMap<Hour, f64>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Ok,
    /// Below the legal minimum.
    Violation,
    /// Daytime and below 68°F, but no outdoor temperature for that hour.
    Possible,
    OutOfSeason,
}

impl Status {
    fn label(self) -> &'static str {
        match self {
            Status::Ok => "ok",
            Status::Violation => "violation",
            Status::Possible => "possible (no outdoor temperature)",
            Status::OutOfSeason => "outside heat season",
        }
    }
}

/// A heat rule: a season, a daytime window and two minimums, in °F.
///
/// Hours are clock hours in the logger's local time. `day_start..day_end` are
/// the hours checked against `day_min`; every other hour in season is checked
/// against `night_min`. Where a law changes on the half hour, the preset puts
/// the mixed hour on the side with the lower minimum, so a log never overstates.
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    /// Short name for the printed log, e.g. "Chicago".
    pub name: String,
    /// The law, for the printed log.
    pub citation: String,
    /// First day of heat season, (month, day).
    pub season_start: (u32, u32),
    /// Last day of heat season, inclusive.
    pub season_end: (u32, u32),
    pub day_start: u32,
    pub day_end: u32,
    pub day_min: f64,
    pub night_min: f64,
    /// NYC only: the daytime minimum applies only when it is colder than this outside.
    pub day_only_below_outdoor: Option<f64>,
    /// A cooling rule: `day_min` and `night_min` are then *maximums*, and an
    /// hour breaks the rule when it is warmer than the limit.
    pub cooling: bool,
    /// Cooling rules only (Dallas): the inside must also be at least this many
    /// °F cooler than outside, when the outdoor temperature is known and above
    /// the cap.
    pub cooler_than_outdoor_by: Option<f64>,
    /// The rule in plain words, one line per item, as the law states it.
    pub summary: Vec<String>,
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

fn month_day((m, d): (u32, u32)) -> String {
    format!("{} {d}", MONTHS[(m as usize).clamp(1, 12) - 1])
}

impl Rule {
    /// The ids accepted by [`Rule::from_id`], in the order the page lists them.
    pub const IDS: [&'static str; 6] = [
        "nyc",
        "chicago",
        "massachusetts",
        "dc",
        "philadelphia",
        "minnesota",
    ];

    /// New York City Housing Maintenance Code §27-2029.
    pub fn nyc() -> Rule {
        Rule {
            name: "New York City".into(),
            citation: "NYC Housing Maintenance Code §27-2029".into(),
            season_start: (10, 1),
            season_end: (5, 31),
            day_start: 6,
            day_end: 22,
            day_min: 68.0,
            night_min: 62.0,
            day_only_below_outdoor: Some(55.0),
            cooling: false,
            cooler_than_outdoor_by: None,
            summary: vec![
                "6am to 10pm: at least 68°F inside whenever it is below 55°F outside.".into(),
                "10pm to 6am: at least 62°F inside, whatever the weather.".into(),
            ],
        }
    }

    /// A preset by id (see [`Rule::IDS`]), or a custom rule written as
    /// `custom:MM-DD,MM-DD,DAY_START,DAY_END,DAY_MIN,NIGHT_MIN`
    /// (season start and end inclusive, hours 0–24, minimums in °F).
    pub fn from_id(id: &str) -> Result<Rule, String> {
        let id = id.trim();
        let fixed = |name: &str,
                     citation: &str,
                     season: ((u32, u32), (u32, u32)),
                     day: (u32, u32),
                     mins: (f64, f64),
                     summary: &[&str]| Rule {
            name: name.into(),
            citation: citation.into(),
            season_start: season.0,
            season_end: season.1,
            day_start: day.0,
            day_end: day.1,
            day_min: mins.0,
            night_min: mins.1,
            day_only_below_outdoor: None,
            cooling: false,
            cooler_than_outdoor_by: None,
            summary: summary.iter().map(|s| s.to_string()).collect(),
        };
        let all_year = ((1, 1), (12, 31));
        let summer = ((6, 1), (9, 30));
        let cool = |name: &str,
                    citation: &str,
                    season: ((u32, u32), (u32, u32)),
                    max: f64,
                    summary: &[&str]| Rule {
            name: name.into(),
            citation: citation.into(),
            season_start: season.0,
            season_end: season.1,
            day_start: 0,
            day_end: 24,
            day_min: max,
            night_min: max,
            day_only_below_outdoor: None,
            cooling: true,
            cooler_than_outdoor_by: None,
            summary: summary.iter().map(|s| s.to_string()).collect(),
        };
        Ok(match id {
            "" | "nyc" => Rule::nyc(),
            // 68°F 8:30am–10:30pm, 66°F 10:30pm–8:30am, September 15 until June 1.
            // The 8am and 10pm clock hours straddle the change, so they get 66°F.
            "chicago" => fixed(
                "Chicago",
                "Chicago Municipal Code 14X-8-802.2.2 (Heat Ordinance), buildings with central heat the tenant does not control",
                ((9, 15), (5, 31)),
                (9, 22),
                (68.0, 66.0),
                &[
                    "8:30am to 10:30pm: at least 68°F inside.",
                    "10:30pm to 8:30am: at least 66°F inside.",
                    "The 8am and 10pm clock hours straddle the change and are checked against 66°F.",
                ],
            ),
            // 105 CMR 410.180: 68°F 7:00am–11:00pm, 64°F 11:01pm–6:59am, September 15 through May 31.
            "massachusetts" => fixed(
                "Massachusetts (including Boston)",
                "State Sanitary Code, 105 CMR 410.180 (as amended 2023)",
                ((9, 15), (5, 31)),
                (7, 23),
                (68.0, 64.0),
                &[
                    "7am to 11pm: at least 68°F inside.",
                    "11pm to 7am: at least 64°F inside.",
                    "A local board of health may end the season as early as May 15 or start it as late as September 30.",
                ],
            ),
            // 14 DCMR 501: 68°F 6:30am–11pm, 65°F 11pm–6:30am, October 1 to May 1.
            "dc" => fixed(
                "Washington, DC",
                "DC Housing Code, 14 DCMR §501",
                ((10, 1), (5, 1)),
                (7, 23),
                (68.0, 65.0),
                &[
                    "6:30am to 11pm: at least 68°F inside.",
                    "11pm to 6:30am: at least 65°F inside.",
                    "The 6am clock hour straddles the change and is checked against 65°F.",
                ],
            ),
            "philadelphia" => fixed(
                "Philadelphia",
                "Philadelphia Property Maintenance Code PM-602 (two-family and larger buildings, rooming houses)",
                ((10, 1), (4, 30)),
                (0, 24),
                (68.0, 68.0),
                &[
                    "All hours: at least 68°F in habitable rooms and bathrooms.",
                    "In May and September heat is also required when it is below 60°F outside; those months are not checked here.",
                ],
            ),
            "minnesota" => fixed(
                "Minnesota",
                "Minn. Stat. §504B.161 (units where the tenant does not control the heat)",
                ((10, 1), (4, 30)),
                (0, 24),
                (68.0, 68.0),
                &["All hours: at least 68°F in all places intended for habitation."],
            ),
            // ---- cooling (maximum temperature) rules ----
            // HB 153 (2026), Real Prop. §8-122(c): 80°F or lower, June 1 to September 30.
            "maryland" => cool(
                "Maryland",
                "Md. Code, Real Property §8-122 (HB 153, 2026), A/C the landlord must provide or has provided",
                summer,
                80.0,
                &[
                    "June 1 to September 30: 80°F or lower inside, measured 3 feet above the floor.",
                    "Covers units where the landlord must provide or has provided A/C (in force from June 1, 2026). Where the tenant controls the A/C, it must be able to reach 80°F.",
                ],
            ),
            // Montgomery County Code §26-7 (Bill 24-19): 80°F, June 1 to September 30.
            "montgomery-md" => cool(
                "Montgomery County, MD",
                "Montgomery County Code §26-7 (Bill 24-19)",
                summer,
                80.0,
                &["June 1 to September 30: A/C able to keep each habitable room at 80°F or lower, measured 3 feet above the floor."],
            ),
            // CB-053-2020 / County Code §13-162.02: landlord-provided A/C, 80°F, from June 1.
            "prince-georges" => cool(
                "Prince George's County, MD",
                "Prince George's County Code §13-162.02 (CB-053-2020), A/C provided by the landlord",
                summer,
                80.0,
                &["June 1 to September 30: A/C provided by the landlord must cool to 80°F or lower inside."],
            ),
            // LA County Code ch. 11.20 (adopted Aug 12, 2025): 82°F, enforced from Jan 1, 2027.
            "la-county" => cool(
                "Los Angeles County (unincorporated areas and cities using the County Code)",
                "Los Angeles County Code ch. 11.20, Safe Indoor Temperature (enforced from January 1, 2027)",
                all_year,
                82.0,
                &[
                    "All year: 82°F or lower in every habitable room.",
                    "Applies in unincorporated LA County and cities that adopt the County Code, not the City of Los Angeles.",
                    "Small-property landlords may at first keep only one habitable room at 82°F; check which rooms your landlord must cool.",
                ],
            ),
            // Phoenix City Code §39-5: 82°F with air conditioning, 86°F with evaporative cooling.
            "phoenix" => cool(
                "Phoenix (air conditioning)",
                "Phoenix City Code §39-5",
                all_year,
                82.0,
                &["Where cooling is provided: habitable rooms, bathrooms and toilet rooms at 82°F or lower with air conditioning."],
            ),
            "phoenix-evap" => cool(
                "Phoenix (evaporative cooler)",
                "Phoenix City Code §39-5",
                all_year,
                86.0,
                &["Where cooling is provided: habitable rooms, bathrooms and toilet rooms at 86°F or lower with evaporative cooling."],
            ),
            // Tucson Code §16-11: A/C at or below 82°F, evaporative below 86°F.
            "tucson" => cool(
                "Tucson (air conditioning)",
                "Tucson City Code §16-11",
                all_year,
                82.0,
                &["Air conditioners must be able to keep the inside at or below 82°F."],
            ),
            "tucson-evap" => cool(
                "Tucson (evaporative cooler)",
                "Tucson City Code §16-11",
                all_year,
                86.0,
                &[
                    "Evaporative coolers must be able to keep the inside below 86°F.",
                    "Only hours above 86°F are counted, so an hour at exactly 86°F is not listed.",
                ],
            ),
            // Tempe City Code §21-34: 82°F A/C, 88°F evaporative.
            "tempe" => cool(
                "Tempe (air conditioning)",
                "Tempe City Code §21-34",
                all_year,
                82.0,
                &["All habitable rooms at 82°F or lower with air conditioning."],
            ),
            "tempe-evap" => cool(
                "Tempe (evaporative cooler)",
                "Tempe City Code §21-34",
                all_year,
                88.0,
                &["All habitable rooms at 88°F or lower with evaporative cooling."],
            ),
            // Dallas City Code ch. 27: at least 15°F cooler than outside, never above 85°F.
            "dallas" => Rule {
                cooler_than_outdoor_by: Some(15.0),
                ..cool(
                    "Dallas",
                    "Dallas City Code ch. 27 (Minimum Property Standards), refrigerated air",
                    all_year,
                    85.0,
                    &[
                        "Each habitable room: at least 15°F cooler than outside, and never above 85°F.",
                        "Hours above 85°F are always counted; the 15-degree part needs outdoor temperatures and is only checked when it is above 85°F outside.",
                    ],
                )
            },
            other => match (other.strip_prefix("custom:"), other.strip_prefix("custom-cool:")) {
                (Some(spec), _) => Rule::custom(spec)?,
                (_, Some(spec)) => Rule::custom_cool(spec)?,
                _ => return Err(format!("unknown place '{other}'")),
            },
        })
    }

    /// The cooling ids accepted by [`Rule::from_id`], in the order the page lists them.
    pub const COOLING_IDS: [&'static str; 11] = [
        "maryland",
        "montgomery-md",
        "prince-georges",
        "la-county",
        "phoenix",
        "phoenix-evap",
        "tucson",
        "tucson-evap",
        "tempe",
        "tempe-evap",
        "dallas",
    ];

    /// `MM-DD,MM-DD,MAX`: season start and end (inclusive) and the maximum in °F.
    fn custom_cool(spec: &str) -> Result<Rule, String> {
        let parts: Vec<&str> = spec.split(',').map(str::trim).collect();
        if parts.len() != 3 {
            return Err(
                "a custom cooling rule needs: season start (MM-DD), season end (MM-DD), maximum °F"
                    .into(),
            );
        }
        let (start, end) = (parse_month_day(parts[0])?, parse_month_day(parts[1])?);
        let max = match parts[2].parse::<f64>() {
            Ok(t) if (70.0..=95.0).contains(&t) => t,
            _ => {
                return Err(format!(
                    "'{}' is not a maximum between 70 and 95 °F",
                    parts[2]
                ))
            }
        };
        Ok(Rule {
            name: "Custom cooling rule".into(),
            citation: "Custom cooling rule entered by the user".into(),
            season_start: start,
            season_end: end,
            day_start: 0,
            day_end: 24,
            day_min: max,
            night_min: max,
            day_only_below_outdoor: None,
            cooling: true,
            cooler_than_outdoor_by: None,
            summary: vec![format!("All hours: {max}°F or lower inside.")],
        })
    }

    fn custom(spec: &str) -> Result<Rule, String> {
        let parts: Vec<&str> = spec.split(',').map(str::trim).collect();
        let usage = "a custom rule needs: season start (MM-DD), season end (MM-DD), day start hour, day end hour, day minimum °F, night minimum °F";
        if parts.len() != 6 {
            return Err(usage.into());
        }
        let md = parse_month_day;
        let hour = |s: &str| match s.parse::<u32>() {
            Ok(h) if h <= 24 => Ok(h),
            _ => Err(format!("'{s}' is not an hour from 0 to 24")),
        };
        let temp = |s: &str| match s.parse::<f64>() {
            Ok(t) if (40.0..=90.0).contains(&t) => Ok(t),
            _ => Err(format!("'{s}' is not a minimum between 40 and 90 °F")),
        };
        let (start, end) = (md(parts[0])?, md(parts[1])?);
        let (ds, de) = (hour(parts[2])?, hour(parts[3])?);
        if ds > de {
            return Err("the day start hour must not be after the day end hour".into());
        }
        let (dm, nm) = (temp(parts[4])?, temp(parts[5])?);
        let mut summary = vec![];
        if ds == de || (ds == 0 && de == 24) || dm == nm {
            let m = if ds == de { nm } else { dm };
            summary.push(format!("All hours: at least {m}°F inside."));
        } else {
            summary.push(format!(
                "{} to {}: at least {dm}°F inside.",
                ampm(ds),
                ampm(de)
            ));
            summary.push(format!(
                "{} to {}: at least {nm}°F inside.",
                ampm(de),
                ampm(ds)
            ));
        }
        Ok(Rule {
            name: "Custom rule".into(),
            citation: "Custom rule entered by the user".into(),
            season_start: start,
            season_end: end,
            day_start: ds,
            day_end: de,
            day_min: dm,
            night_min: nm,
            day_only_below_outdoor: None,
            cooling: false,
            cooler_than_outdoor_by: None,
            summary,
        })
    }

    /// "October 1 to May 31" (or "all year").
    pub fn season_text(&self) -> String {
        if self.season_start == (1, 1) && self.season_end == (12, 31) {
            return "all year".into();
        }
        format!(
            "{} to {}",
            month_day(self.season_start),
            month_day(self.season_end)
        )
    }

    pub fn in_season(&self, hour: Hour) -> bool {
        let x = (hour.m, hour.d);
        if self.season_start <= self.season_end {
            self.season_start <= x && x <= self.season_end
        } else {
            x >= self.season_start || x <= self.season_end
        }
    }

    fn is_day(&self, h: u32) -> bool {
        (self.day_start..self.day_end).contains(&h)
    }

    /// The legal minimum for an hour (if any), and whether the reading breaks it.
    /// For a cooling rule the returned limit is the legal *maximum*.
    pub fn check(&self, hour: Hour, indoor: f64, outdoor: Option<f64>) -> (Status, Option<f64>) {
        if !self.in_season(hour) {
            return (Status::OutOfSeason, None);
        }
        if self.cooling {
            let mut max = if self.is_day(hour.h) {
                self.day_min
            } else {
                self.night_min
            };
            // The "N degrees cooler than outside" part is only applied when it is
            // hotter outside than the cap. Below that it would demand 70°F or less
            // (45°F on a 60°F winter day) and flag heated or mild hours, overstating.
            if let (Some(by), Some(o)) = (self.cooler_than_outdoor_by, outdoor) {
                if o > max {
                    max = max.min(o - by);
                }
            }
            let status = if indoor > max {
                Status::Violation
            } else {
                Status::Ok
            };
            return (status, Some(max));
        }
        let required = if self.is_day(hour.h) {
            match (self.day_only_below_outdoor, outdoor) {
                (None, _) => Some(self.day_min),
                (Some(limit), Some(o)) if o < limit => Some(self.day_min),
                (Some(_), Some(_)) => None,
                (Some(_), None) => {
                    return (
                        if indoor < self.day_min {
                            Status::Possible
                        } else {
                            Status::Ok
                        },
                        None,
                    )
                }
            }
        } else {
            Some(self.night_min)
        };
        match required {
            Some(r) if indoor < r => (Status::Violation, required),
            _ => (Status::Ok, required),
        }
    }

    /// The rule as an HTML list, for the page.
    pub fn summary_html(&self) -> String {
        let mut out = format!(
            "<p><strong>{}</strong>, {}:</p><ul>",
            esc(&self.name),
            esc(&self.season_text())
        );
        for s in &self.summary {
            out.push_str(&format!("<li>{}</li>", esc(s)));
        }
        out.push_str(&format!(
            "</ul><p class=\"muted\">{}.</p>",
            esc(&self.citation)
        ));
        out
    }
}

fn parse_month_day(s: &str) -> Result<(u32, u32), String> {
    let (m, d) = s
        .split_once(['-', '/'])
        .ok_or(format!("'{s}' is not a date like 10-01"))?;
    let (m, d) = (
        m.parse::<u32>()
            .map_err(|_| format!("'{s}' is not a date like 10-01"))?,
        d.parse::<u32>()
            .map_err(|_| format!("'{s}' is not a date like 10-01"))?,
    );
    let days = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    if !(1..=12).contains(&m) || d < 1 || d > days[m as usize - 1] {
        return Err(format!("'{s}' is not a real date"));
    }
    Ok((m, d))
}

/// The legal minimum for an hour (if any) under New York City's heat law,
/// and whether the reading breaks it. See [`Rule::check`] for other places.
pub fn check(hour: Hour, indoor: f64, outdoor: Option<f64>) -> (Status, Option<f64>) {
    Rule::nyc().check(hour, indoor, outdoor)
}

// ---------- CSV reading ----------

fn split_line(line: &str, sep: char) -> Vec<String> {
    let (mut out, mut cur, mut quoted) = (Vec::new(), String::new(), false);
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            c if c == sep && !quoted => out.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    out.push(cur);
    out.into_iter().map(|s| s.trim().to_string()).collect()
}

/// Date and time as (y, m, d, h). Accepts `2026-11-10 14:05[:00]`, `2026-11-10T14:05`,
/// `2026/11/10 14:05`, `11/10/2026 2:05[:00] PM`, and a date alone (midnight).
/// Day-first dates (`03.11.2026`) are refused, since `03/11` can't be told apart.
pub fn parse_time(s: &str) -> Option<(i32, u32, u32, u32)> {
    let s = s.trim().trim_matches('"');
    let (date, rest) = match s.find(['T', ' ']) {
        Some(i) => (&s[..i], s[i + 1..].trim()),
        None => (s, ""),
    };
    let parts: Vec<&str> = date.split(['-', '/', '.']).collect();
    if parts.len() != 3 {
        return None;
    }
    let n = |p: &str| p.parse::<u32>().ok();
    let (y, m, d) = if parts[0].len() == 4 {
        (n(parts[0])?, n(parts[1])?, n(parts[2])?)
    } else if parts[2].len() == 4 && !date.contains('.') {
        // US order, MM/DD/YYYY. DD.MM.YYYY is refused rather than misread.
        (n(parts[2])?, n(parts[0])?, n(parts[1])?)
    } else {
        return None;
    };
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let mut h = 0;
    if !rest.is_empty() {
        let upper = rest.to_ascii_uppercase();
        h = n(upper.split(':').next()?.trim())?;
        if upper.ends_with("PM") && h < 12 {
            h += 12;
        } else if upper.ends_with("AM") && h == 12 {
            h = 0;
        }
        if h > 23 {
            return None;
        }
    }
    Some((y as i32, m, d, h))
}

fn parse_number(s: &str, decimal_comma: bool) -> Option<f64> {
    let s: String = s
        .chars()
        .filter(|c| c.is_ascii_digit() || matches!(c, '-' | '.' | ','))
        .collect();
    let s = if decimal_comma {
        s.replace(',', ".")
    } else {
        s
    };
    s.parse().ok()
}

enum Unit {
    F,
    C,
    Unknown,
}

fn unit_of(header: &str) -> Unit {
    let h = header.to_lowercase();
    if h.contains("°c")
        || h.contains('℃')
        || h.contains("(c)")
        || h.contains("[c]")
        || h.contains("celsius")
        || h.ends_with("_c")
        || h.ends_with(" c")
    {
        Unit::C
    } else if h.contains("°f")
        || h.contains('℉')
        || h.contains("(f)")
        || h.contains("[f]")
        || h.contains("fahrenheit")
        || h.ends_with("_f")
        || h.ends_with(" f")
    {
        Unit::F
    } else {
        Unit::Unknown
    }
}

/// Reads a temperature log: finds the time column(s) and the temperature column by
/// their headers, and averages readings into clock hours, in °F. When the header
/// has no unit, `guess_unit` decides between failing and guessing from the values
/// (fine indoors, where °C and °F ranges don't overlap; never outdoors).
pub fn parse_series(text: &str, guess_unit: bool) -> Result<Series, String> {
    let text = text.trim_start_matches('\u{feff}');
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header_line = lines.next().ok_or("the file is empty")?;
    let sep = [',', ';', '\t']
        .into_iter()
        .max_by_key(|s| header_line.matches(*s).count())
        .unwrap_or(',');
    let header = split_line(header_line, sep);
    let lower: Vec<String> = header.iter().map(|h| h.to_lowercase()).collect();
    let find = |pred: &dyn Fn(&str) -> bool| lower.iter().position(|h| pred(h));
    let temp = find(&|h| {
        (h.contains("temp")
            || h.contains("°f")
            || h.contains("°c")
            || h.contains('℉')
            || h.contains('℃'))
            && !["dew", "index", "feel", "probe 2"]
                .iter()
                .any(|x| h.contains(x))
    });
    let stamp = find(&|h| h.contains("timestamp") || (h.contains("date") && h.contains("time")))
        .or_else(|| find(&|h| h.contains("time") || h.contains("date")));
    let (Some(temp), Some(stamp)) = (temp, stamp) else {
        return Err(format!(
            "could not find a time column and a temperature column in this file. Its columns are: {}",
            header.join(" | ")
        ));
    };
    // "Date" and "Time" in separate columns.
    let time_col = (lower[stamp].contains("date") && !lower[stamp].contains("time"))
        .then(|| {
            find(&|h| h == "time").or_else(|| find(&|h| h.contains("time") && !h.contains("zone")))
        })
        .flatten();

    // Hours are compared in local time; UTC or offset times would shift every hour.
    let utc = |t: &str| {
        let t = t.trim().trim_matches('"');
        t.ends_with('Z') || t.get(16..).is_some_and(|r| r.contains(['+', '-']))
    };
    let utc_header = |i: usize| lower[i].contains("utc") || lower[i].contains("gmt");
    if utc_header(stamp) || time_col.is_some_and(utc_header) {
        return Err(format!(
            "the times in '{}' are in UTC; export the log in local time",
            header[time_col.unwrap_or(stamp)]
        ));
    }
    if let Some(first) = text.lines().filter(|l| !l.trim().is_empty()).nth(1) {
        if split_line(first, sep).get(stamp).is_some_and(|t| utc(t)) {
            return Err(format!(
                "the times in '{}' are in UTC or carry a time-zone offset; export the log in local time",
                header[stamp]
            ));
        }
    }
    let mut sums: BTreeMap<Hour, (f64, u32)> = BTreeMap::new();
    let mut bad = 0;
    let mut has_clock = false;
    for line in lines {
        let row = split_line(line, sep);
        let when = match time_col {
            Some(t) => format!(
                "{} {}",
                row.get(stamp).map_or("", |s| s),
                row.get(t).map_or("", |s| s)
            ),
            None => row.get(stamp).cloned().unwrap_or_default(),
        };
        has_clock |= when.contains(':');
        let parsed = parse_time(&when).zip(row.get(temp).and_then(|v| parse_number(v, sep == ';')));
        match parsed {
            Some(((y, m, d, h), v)) => {
                let e = sums.entry(Hour { y, m, d, h }).or_insert((0.0, 0));
                e.0 += v;
                e.1 += 1;
            }
            None => bad += 1,
        }
    }
    if sums.is_empty() {
        return Err(format!(
            "found the columns '{}' and '{}', but no rows with a readable date and temperature",
            header[stamp], header[temp]
        ));
    }
    if !has_clock {
        return Err(format!(
            "the column '{}' has dates but no time of day, so readings can't be put into hours",
            header[stamp]
        ));
    }
    let mut s = Series::default();
    let mut hours: BTreeMap<Hour, f64> = sums
        .into_iter()
        .map(|(k, (sum, n))| (k, sum / n as f64))
        .collect();
    let celsius = match unit_of(&header[temp]) {
        Unit::C => true,
        Unit::F => false,
        Unit::Unknown if guess_unit => {
            let mut v: Vec<f64> = hours.values().copied().collect();
            v.sort_by(f64::total_cmp);
            let c = v[v.len() / 2] < 40.0;
            s.warnings.push(format!(
                "the temperature column '{}' does not say °F or °C; the values look like {}",
                header[temp],
                if c { "°C" } else { "°F" }
            ));
            c
        }
        Unit::Unknown => {
            return Err(format!(
                "the temperature column '{}' does not say °F or °C; add the unit to its header, e.g. 'Temperature (F)'",
                header[temp]
            ))
        }
    };
    if celsius {
        hours.values_mut().for_each(|v| *v = *v * 9.0 / 5.0 + 32.0);
    }
    if bad > 0 {
        s.warnings.push(format!(
            "{bad} row(s) had no readable date or temperature and were skipped"
        ));
    }
    s.hours = hours;
    Ok(s)
}

// ---------- report ----------

pub struct Row {
    pub hour: Hour,
    pub indoor: f64,
    pub outdoor: Option<f64>,
    pub required: Option<f64>,
    pub status: Status,
}

/// Every indoor hour checked against New York City's heat law.
pub fn rows(indoor: &Series, outdoor: Option<&Series>) -> Vec<Row> {
    rows_for(&Rule::nyc(), indoor, outdoor)
}

/// Every indoor hour checked against `rule`.
pub fn rows_for(rule: &Rule, indoor: &Series, outdoor: Option<&Series>) -> Vec<Row> {
    indoor
        .hours
        .iter()
        .map(|(&hour, &t)| {
            let o = outdoor.and_then(|s| s.hours.get(&hour).copied());
            let (status, required) = rule.check(hour, t, o);
            Row {
                hour,
                indoor: t,
                outdoor: o,
                required,
                status,
            }
        })
        .collect()
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn date(h: Hour) -> String {
    format!("{:04}-{:02}-{:02}", h.y, h.m, h.d)
}

fn ampm(h: u32) -> String {
    match h % 24 {
        0 => "12am".into(),
        12 => "12pm".into(),
        h if h < 12 => format!("{h}am"),
        h => format!("{}pm", h - 12),
    }
}

/// "6am–9am, 11pm–12am" for the hours 6, 7, 8 and 23 (each range ends where the hour ends).
fn ranges(hours: &[u32]) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < hours.len() {
        let mut j = i;
        while j + 1 < hours.len() && hours[j + 1] == hours[j] + 1 {
            j += 1;
        }
        out.push(format!("{}–{}", ampm(hours[i]), ampm(hours[j] + 1)));
        i = j + 1;
    }
    out.join(", ")
}

/// Printable HTML for New York City: summary, then one line per day with a problem hour.
pub fn report_html(rows: &[Row], warnings: &[String], have_outdoor: bool) -> String {
    report_html_for(&Rule::nyc(), rows, warnings, have_outdoor)
}

/// Printable HTML for `rule`: summary, then one line per day with a problem hour.
pub fn report_html_for(
    rule: &Rule,
    rows: &[Row],
    warnings: &[String],
    have_outdoor: bool,
) -> String {
    let count = |s: Status| rows.iter().filter(|r| r.status == s).count();
    let cool = rule.cooling;
    let (beyond, beyond_short, extreme, extreme_inside, season_word) = if cool {
        (
            "above the legal maximum",
            "above the maximum",
            "Highest",
            "Highest inside",
            "cooling season",
        )
    } else {
        (
            "below the legal minimum",
            "below the minimum",
            "Lowest",
            "Lowest inside",
            "heat season",
        )
    };
    let (first, last) = (rows.first().map(|r| r.hour), rows.last().map(|r| r.hour));
    let mut out = String::new();
    out.push_str("<h2>Summary</h2><table class=\"summary\">");
    out.push_str(&format!(
        "<tr><th>Law checked</th><td>{}: {}, {}</td></tr>",
        esc(&rule.name),
        esc(&rule.citation),
        esc(&rule.season_text())
    ));
    if let (Some(a), Some(b)) = (first, last) {
        out.push_str(&format!(
            "<tr><th>Period</th><td>{} {} to {} {}</td></tr>",
            date(a),
            ampm(a.h),
            date(b),
            ampm(b.h)
        ));
    }
    let violations = count(Status::Violation);
    let possible = count(Status::Possible);
    let mut by_day: BTreeMap<String, Vec<&Row>> = BTreeMap::new();
    for r in rows
        .iter()
        .filter(|r| matches!(r.status, Status::Violation | Status::Possible))
    {
        by_day.entry(date(r.hour)).or_default().push(r);
    }
    for (k, v) in [
        ("Hours with a reading", rows.len().to_string()),
        (format!("Hours {beyond}").as_str(), violations.to_string()),
        (
            "Days with at least one such hour",
            by_day
                .values()
                .filter(|v| v.iter().any(|r| r.status == Status::Violation))
                .count()
                .to_string(),
        ),
    ] {
        out.push_str(&format!("<tr><th>{k}</th><td>{v}</td></tr>"));
    }
    if possible > 0 {
        out.push_str(&format!(
            "<tr><th>Daytime hours below {}°F with no outdoor temperature</th><td>{possible}</td></tr>",
            rule.day_min
        ));
    }
    let worst = |a: &f64, b: &f64| {
        if cool {
            b.total_cmp(a)
        } else {
            a.total_cmp(b)
        }
    };
    if let Some(low) = rows
        .iter()
        .filter(|r| r.status == Status::Violation)
        .map(|r| r.indoor)
        .min_by(worst)
    {
        out.push_str(&format!(
            "<tr><th>{extreme} indoor temperature in a violation hour</th><td>{low:.1}°F</td></tr>"
        ));
    }
    out.push_str("</table>");
    if !have_outdoor && rule.day_only_below_outdoor.is_some() {
        out.push_str(&format!(
            "<p class=\"note\">No outdoor temperatures were given, so daytime hours can only be marked \"possible\". Night hours ({}–{}) need no outdoor temperature.</p>",
            ampm(rule.day_end),
            ampm(rule.day_start)
        ));
    }
    if !have_outdoor {
        if let Some(by) = rule.cooler_than_outdoor_by {
            out.push_str(&format!(
                "<p class=\"note\">No outdoor temperatures were given, so only hours above {}°F are counted. The rule that the inside must be {by}°F cooler than outside was not checked.</p>",
                rule.day_min
            ));
        }
    }
    for w in warnings {
        out.push_str(&format!("<p class=\"note\">Note: {}</p>", esc(w)));
    }
    if out_of_season(rows) {
        out.push_str(&format!(
            "<p class=\"note\">Some readings fall outside {season_word} ({}) and are not checked.</p>",
            rule.season_text()
        ));
    }
    out.push_str("<h2>Days with problem hours</h2>");
    if by_day.is_empty() {
        out.push_str(&format!("<p>No hour was {beyond}.</p>"));
        return out;
    }
    out.push_str(&format!("<table class=\"days\"><thead><tr><th>Date</th><th>Hours {beyond_short}</th><th>{extreme_inside}</th><th>Outside then</th></tr></thead><tbody>"));
    for (day, rs) in &by_day {
        let v: Vec<&&Row> = rs
            .iter()
            .filter(|r| r.status == Status::Violation)
            .collect();
        let p: Vec<&&Row> = rs.iter().filter(|r| r.status == Status::Possible).collect();
        let mut hours = ranges(&v.iter().map(|r| r.hour.h).collect::<Vec<_>>());
        if !p.is_empty() {
            let ps = ranges(&p.iter().map(|r| r.hour.h).collect::<Vec<_>>());
            hours = if hours.is_empty() {
                format!("possible: {ps}")
            } else {
                format!("{hours}; possible: {ps}")
            };
        }
        let low = rs
            .iter()
            .min_by(|a, b| worst(&a.indoor, &b.indoor))
            .unwrap();
        let outside = low.outdoor.map_or("–".to_string(), |o| format!("{o:.0}°F"));
        out.push_str(&format!(
            "<tr><td>{day}</td><td>{hours}</td><td>{:.1}°F at {}</td><td>{outside}</td></tr>",
            low.indoor,
            ampm(low.hour.h)
        ));
    }
    out.push_str("</tbody></table>");
    out
}

fn out_of_season(rows: &[Row]) -> bool {
    rows.iter().any(|r| r.status == Status::OutOfSeason)
}

/// Every hour, for a spreadsheet or a lawyer (heat rules).
pub fn report_csv(rows: &[Row]) -> String {
    report_csv_impl(rows, false)
}

/// Every hour checked against `rule`. Heat rules give exactly [`report_csv`];
/// cooling rules name the limit column `legal_maximum_f` and say "outside
/// cooling season".
pub fn report_csv_for(rule: &Rule, rows: &[Row]) -> String {
    report_csv_impl(rows, rule.cooling)
}

fn report_csv_impl(rows: &[Row], cooling: bool) -> String {
    let mut out = String::from(if cooling {
        "date,hour,indoor_f,outdoor_f,legal_maximum_f,status\n"
    } else {
        "date,hour,indoor_f,outdoor_f,legal_minimum_f,status\n"
    });
    for r in rows {
        let opt = |v: Option<f64>| v.map_or(String::new(), |v| format!("{v:.1}"));
        out.push_str(&format!(
            "{},{:02}:00,{:.1},{},{},{}\n",
            date(r.hour),
            r.hour.h,
            r.indoor,
            opt(r.outdoor),
            opt(r.required),
            match (cooling, r.status) {
                (true, Status::OutOfSeason) => "outside cooling season",
                (_, s) => s.label(),
            }
        ));
    }
    out
}

// ---------- browser API ----------

/// First and last date in an indoor log, as "YYYY-MM-DD YYYY-MM-DD" (to fetch outdoor data for).
#[wasm_bindgen]
pub fn date_range(indoor_csv: &str) -> Result<String, String> {
    let s = parse_series(indoor_csv, true)?;
    let (a, b) = (
        s.hours.keys().next().unwrap(),
        s.hours.keys().last().unwrap(),
    );
    Ok(format!("{} {}", date(*a), date(*b)))
}

#[wasm_bindgen]
pub struct Checked {
    html: String,
    csv: String,
}

#[wasm_bindgen]
impl Checked {
    #[wasm_bindgen(getter)]
    pub fn html(&self) -> String {
        self.html.clone()
    }
    #[wasm_bindgen(getter)]
    pub fn csv(&self) -> String {
        self.csv.clone()
    }
}

/// Checks an indoor log against New York City's heat law. `outdoor_csv` may be empty.
#[wasm_bindgen]
pub fn check_csv(indoor_csv: &str, outdoor_csv: &str) -> Result<Checked, String> {
    check_csv_for(indoor_csv, outdoor_csv, "nyc")
}

/// The rule for a place id (see [`Rule::from_id`]) as an HTML list, for the page.
#[wasm_bindgen]
pub fn rule_summary(place: &str) -> Result<String, String> {
    Ok(Rule::from_id(place)?.summary_html())
}

/// Checks an indoor log against the heat rule of `place` (an id from
/// [`Rule::IDS`] or a `custom:` rule). `outdoor_csv` may be empty.
#[wasm_bindgen]
pub fn check_csv_for(indoor_csv: &str, outdoor_csv: &str, place: &str) -> Result<Checked, String> {
    let rule = Rule::from_id(place)?;
    let indoor = parse_series(indoor_csv, true).map_err(|e| format!("Indoor file: {e}"))?;
    let outdoor = if outdoor_csv.trim().is_empty() {
        None
    } else {
        Some(parse_series(outdoor_csv, false).map_err(|e| format!("Outdoor file: {e}"))?)
    };
    let mut warnings = indoor.warnings.clone();
    if let Some(o) = &outdoor {
        warnings.extend(o.warnings.iter().map(|w| format!("outdoor file: {w}")));
    }
    let rows = rows_for(&rule, &indoor, outdoor.as_ref());
    Ok(Checked {
        html: report_html_for(&rule, &rows, &warnings, outdoor.is_some()),
        csv: report_csv_for(&rule, &rows),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hr(m: u32, d: u32, h: u32) -> Hour {
        Hour { y: 2026, m, d, h }
    }

    #[test]
    fn law() {
        // Day, cold outside: 68 needed.
        assert_eq!(
            check(hr(11, 3, 9), 67.9, Some(40.0)),
            (Status::Violation, Some(68.0))
        );
        assert_eq!(
            check(hr(11, 3, 9), 68.0, Some(40.0)),
            (Status::Ok, Some(68.0))
        );
        // Day, 55 or warmer outside: no minimum.
        assert_eq!(check(hr(11, 3, 9), 60.0, Some(55.0)), (Status::Ok, None));
        // Day boundaries: 6am is day, 10pm is night.
        assert_eq!(check(hr(11, 3, 6), 65.0, Some(40.0)).0, Status::Violation);
        assert_eq!(check(hr(11, 3, 5), 65.0, Some(40.0)).0, Status::Ok);
        assert_eq!(check(hr(11, 3, 22), 63.0, Some(40.0)).0, Status::Ok);
        assert_eq!(check(hr(11, 3, 21), 63.0, Some(40.0)).0, Status::Violation);
        // Night: 62 whatever the outdoor temperature, known or not.
        assert_eq!(
            check(hr(11, 3, 2), 61.0, Some(70.0)),
            (Status::Violation, Some(62.0))
        );
        assert_eq!(check(hr(11, 3, 2), 61.0, None).0, Status::Violation);
        // Day, outdoor unknown.
        assert_eq!(check(hr(11, 3, 12), 66.0, None).0, Status::Possible);
        assert_eq!(check(hr(11, 3, 12), 70.0, None).0, Status::Ok);
        // Season: October 1 to May 31.
        assert_eq!(check(hr(6, 1, 2), 50.0, None).0, Status::OutOfSeason);
        assert_eq!(check(hr(9, 30, 2), 50.0, None).0, Status::OutOfSeason);
        assert_eq!(check(hr(10, 1, 2), 50.0, None).0, Status::Violation);
        assert_eq!(check(hr(5, 31, 2), 50.0, None).0, Status::Violation);
    }

    fn place(id: &str) -> Rule {
        Rule::from_id(id).unwrap()
    }

    #[test]
    fn nyc_is_the_default_and_unchanged() {
        assert_eq!(place(""), Rule::nyc());
        assert_eq!(place("nyc"), Rule::nyc());
        assert_eq!(Rule::nyc().season_text(), "October 1 to May 31");
        for id in Rule::IDS {
            assert!(Rule::from_id(id).is_ok(), "{id}");
        }
        assert!(Rule::from_id("atlantis").unwrap_err().contains("atlantis"));
    }

    #[test]
    fn chicago() {
        let r = place("chicago");
        // 68°F 8:30am–10:30pm; the straddling 8am and 10pm hours use 66°F.
        assert_eq!(
            r.check(hr(1, 5, 9), 67.0, None),
            (Status::Violation, Some(68.0))
        );
        assert_eq!(
            r.check(hr(1, 5, 21), 67.0, None),
            (Status::Violation, Some(68.0))
        );
        assert_eq!(r.check(hr(1, 5, 8), 67.0, None), (Status::Ok, Some(66.0)));
        assert_eq!(r.check(hr(1, 5, 22), 67.0, None), (Status::Ok, Some(66.0)));
        assert_eq!(
            r.check(hr(1, 5, 3), 65.9, None),
            (Status::Violation, Some(66.0))
        );
        // No outdoor condition: a warm afternoon outside changes nothing.
        assert_eq!(r.check(hr(1, 5, 14), 67.0, Some(70.0)).0, Status::Violation);
        // September 15 until June 1.
        assert_eq!(r.check(hr(9, 14, 3), 50.0, None).0, Status::OutOfSeason);
        assert_eq!(r.check(hr(9, 15, 3), 50.0, None).0, Status::Violation);
        assert_eq!(r.check(hr(5, 31, 3), 50.0, None).0, Status::Violation);
        assert_eq!(r.check(hr(6, 1, 3), 50.0, None).0, Status::OutOfSeason);
    }

    #[test]
    fn massachusetts() {
        let r = place("massachusetts");
        assert_eq!(
            r.check(hr(12, 1, 7), 67.0, None),
            (Status::Violation, Some(68.0))
        );
        assert_eq!(
            r.check(hr(12, 1, 22), 67.0, None),
            (Status::Violation, Some(68.0))
        );
        assert_eq!(r.check(hr(12, 1, 23), 64.0, None), (Status::Ok, Some(64.0)));
        assert_eq!(
            r.check(hr(12, 1, 6), 63.9, None),
            (Status::Violation, Some(64.0))
        );
        assert_eq!(r.season_text(), "September 15 to May 31");
        assert_eq!(r.check(hr(6, 1, 3), 50.0, None).0, Status::OutOfSeason);
    }

    #[test]
    fn dc() {
        let r = place("dc");
        assert_eq!(r.check(hr(2, 1, 6), 66.0, None), (Status::Ok, Some(65.0)));
        assert_eq!(
            r.check(hr(2, 1, 7), 66.0, None),
            (Status::Violation, Some(68.0))
        );
        assert_eq!(
            r.check(hr(2, 1, 23), 64.0, None),
            (Status::Violation, Some(65.0))
        );
        assert_eq!(r.check(hr(5, 1, 3), 50.0, None).0, Status::Violation);
        assert_eq!(r.check(hr(5, 2, 3), 50.0, None).0, Status::OutOfSeason);
        assert_eq!(r.check(hr(9, 30, 3), 50.0, None).0, Status::OutOfSeason);
    }

    #[test]
    fn philadelphia_and_minnesota_need_68_at_all_hours() {
        for id in ["philadelphia", "minnesota"] {
            let r = place(id);
            for h in 0..24 {
                assert_eq!(
                    r.check(hr(1, 5, h), 67.5, None),
                    (Status::Violation, Some(68.0))
                );
            }
            assert_eq!(r.check(hr(4, 30, 3), 50.0, None).0, Status::Violation);
            assert_eq!(r.check(hr(5, 1, 3), 50.0, None).0, Status::OutOfSeason);
            assert_eq!(r.check(hr(10, 1, 3), 50.0, None).0, Status::Violation);
        }
    }

    #[test]
    fn custom_rules() {
        let r = place("custom:10-15,04-15,7,22,68,62");
        assert_eq!(r.check(hr(10, 14, 3), 50.0, None).0, Status::OutOfSeason);
        assert_eq!(
            r.check(hr(10, 15, 7), 67.0, None),
            (Status::Violation, Some(68.0))
        );
        assert_eq!(
            r.check(hr(4, 15, 22), 61.0, None),
            (Status::Violation, Some(62.0))
        );
        assert_eq!(r.check(hr(4, 16, 22), 61.0, None).0, Status::OutOfSeason);
        assert_eq!(r.summary[0], "7am to 10pm: at least 68°F inside.");
        assert_eq!(r.summary[1], "10pm to 7am: at least 62°F inside.");
        // A season that does not wrap the new year (southern hemisphere style).
        let r = place("custom:06-01,08-31,0,24,65,65");
        assert_eq!(r.check(hr(7, 1, 2), 64.0, None).0, Status::Violation);
        assert_eq!(r.check(hr(1, 1, 2), 64.0, None).0, Status::OutOfSeason);
        assert_eq!(
            r.summary,
            vec!["All hours: at least 65°F inside.".to_string()]
        );
        for bad in [
            "custom:10-01,05-31,6,22,68",
            "custom:13-01,05-31,6,22,68,62",
            "custom:02-30,05-31,6,22,68,62",
            "custom:10-01,05-31,22,6,68,62",
            "custom:10-01,05-31,6,25,68,62",
            "custom:10-01,05-31,6,22,20,62",
            "custom:october,05-31,6,22,68,62",
        ] {
            assert!(Rule::from_id(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn cooling_presets_have_their_limits_and_seasons() {
        for (id, max, summer) in [
            ("maryland", 80.0, true),
            ("montgomery-md", 80.0, true),
            ("prince-georges", 80.0, true),
            ("la-county", 82.0, false),
            ("phoenix", 82.0, false),
            ("phoenix-evap", 86.0, false),
            ("tucson", 82.0, false),
            ("tucson-evap", 86.0, false),
            ("tempe", 82.0, false),
            ("tempe-evap", 88.0, false),
            ("dallas", 85.0, false),
        ] {
            let r = place(id);
            assert!(r.cooling, "{id}");
            assert!(Rule::COOLING_IDS.contains(&id));
            for h in [0, 3, 14, 23] {
                // Exactly at the maximum is fine; above it is not.
                assert_eq!(r.check(hr(7, 15, h), max, None), (Status::Ok, Some(max)));
                assert_eq!(
                    r.check(hr(7, 15, h), max + 0.1, None),
                    (Status::Violation, Some(max)),
                    "{id}"
                );
            }
            let jan = r.check(hr(1, 15, 14), 99.0, None).0;
            if summer {
                assert_eq!(r.season_text(), "June 1 to September 30");
                assert_eq!(jan, Status::OutOfSeason);
                assert_eq!(r.check(hr(5, 31, 14), 99.0, None).0, Status::OutOfSeason);
                assert_eq!(r.check(hr(6, 1, 14), 99.0, None).0, Status::Violation);
                assert_eq!(r.check(hr(9, 30, 14), 99.0, None).0, Status::Violation);
                assert_eq!(r.check(hr(10, 1, 14), 99.0, None).0, Status::OutOfSeason);
            } else {
                assert_eq!(r.season_text(), "all year");
                assert_eq!(jan, Status::Violation);
                assert_eq!(r.check(hr(12, 31, 23), 99.0, None).0, Status::Violation);
            }
        }
        // Heat rules are not cooling rules, and cold is no cooling violation.
        for id in Rule::IDS {
            assert!(!place(id).cooling);
        }
        assert_eq!(
            place("phoenix").check(hr(7, 1, 3), 40.0, None).0,
            Status::Ok
        );
    }

    #[test]
    fn dallas_needs_15_degrees_below_outside_when_known() {
        let r = place("dallas");
        // 100°F outside: the limit is 85 (the cap), since 100-15 = 85.
        assert_eq!(
            r.check(hr(7, 1, 15), 86.0, Some(100.0)),
            (Status::Violation, Some(85.0))
        );
        // 95°F outside: the limit is 80.
        assert_eq!(
            r.check(hr(7, 1, 15), 82.0, Some(95.0)),
            (Status::Violation, Some(80.0))
        );
        assert_eq!(
            r.check(hr(7, 1, 15), 80.0, Some(95.0)),
            (Status::Ok, Some(80.0))
        );
        // 110°F outside: the cap of 85 still applies.
        assert_eq!(
            r.check(hr(7, 1, 15), 85.5, Some(110.0)),
            (Status::Violation, Some(85.0))
        );
        // Without outdoor data only the 85°F cap is checked.
        assert_eq!(r.check(hr(7, 1, 15), 84.0, None), (Status::Ok, Some(85.0)));
    }

    #[test]
    fn dallas_15_degree_part_does_not_flag_mild_or_winter_hours() {
        let r = place("dallas");
        // January afternoon, 60°F outside, heat on at 70°F: no cooling violation.
        assert_eq!(
            r.check(hr(1, 15, 14), 70.0, Some(60.0)),
            (Status::Ok, Some(85.0))
        );
        // A mild summer night, 75°F outside, A/C at 74°F: not a violation either.
        assert_eq!(
            r.check(hr(7, 1, 2), 74.0, Some(75.0)),
            (Status::Ok, Some(85.0))
        );
        // Once it is hotter outside than the 85°F cap, the 15-degree part applies.
        assert_eq!(
            r.check(hr(7, 1, 15), 72.0, Some(86.0)),
            (Status::Violation, Some(71.0))
        );
    }

    #[test]
    fn custom_cooling_rules() {
        let r = place("custom-cool:05-15,09-15,81");
        assert!(r.cooling);
        assert_eq!(r.check(hr(5, 14, 3), 90.0, None).0, Status::OutOfSeason);
        assert_eq!(
            r.check(hr(5, 15, 3), 81.5, None),
            (Status::Violation, Some(81.0))
        );
        assert_eq!(r.check(hr(9, 15, 3), 81.0, None).0, Status::Ok);
        assert_eq!(
            r.summary,
            vec!["All hours: 81°F or lower inside.".to_string()]
        );
        assert_eq!(
            place("custom-cool:01-01,12-31,80").season_text(),
            "all year"
        );
        for bad in [
            "custom-cool:05-15,09-15",
            "custom-cool:05-15,09-15,60",
            "custom-cool:05-15,09-15,hot",
            "custom-cool:13-15,09-15,80",
            "custom-cool:05-15,09-15,80,1",
        ] {
            assert!(Rule::from_id(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn summary_is_escaped_html() {
        let html = place("chicago").summary_html();
        assert!(html.contains("<strong>Chicago</strong>, September 15 to May 31"));
        assert!(html.contains("<li>8:30am to 10:30pm: at least 68°F inside.</li>"));
        assert!(html.contains("14X-8-802.2.2"));
    }

    #[test]
    fn times() {
        assert_eq!(parse_time("2026-11-10 14:05:00"), Some((2026, 11, 10, 14)));
        assert_eq!(parse_time("2026-11-10T00:00"), Some((2026, 11, 10, 0)));
        assert_eq!(parse_time("11/10/2026 2:05 PM"), Some((2026, 11, 10, 14)));
        assert_eq!(
            parse_time("11/10/2026 12:30:00 AM"),
            Some((2026, 11, 10, 0))
        );
        assert_eq!(parse_time("11/10/2026 12:30 PM"), Some((2026, 11, 10, 12)));
        assert_eq!(parse_time("2026/11/10 23:59"), Some((2026, 11, 10, 23)));
        assert_eq!(parse_time("2026-11-10"), Some((2026, 11, 10, 0)));
        assert_eq!(parse_time("13/10/2026 10:00"), None);
        assert_eq!(parse_time("yesterday"), None);
    }

    #[test]
    fn averages_readings_into_hours_and_converts_celsius() {
        let s = parse_series(
            "Timestamp,Temperature (°C),Humidity\n2026-11-03 02:00,16,40\n2026-11-03 02:30,18,40\n",
            false,
        )
        .unwrap();
        assert_eq!(s.hours[&hr(11, 3, 2)], 62.6); // mean 17°C
    }

    #[test]
    fn separate_date_and_time_columns_semicolons_and_decimal_commas() {
        let s = parse_series("Date;Time;Temp °F\n03.11.2026;02:10;61,5\n", false);
        // DD.MM.YYYY is not accepted (ambiguous with US order), so this must fail loudly, not misread.
        assert!(s.is_err());
        let s = parse_series("Date;Time;Temp °F\n2026.11.03;02:10;61,5\n", false).unwrap();
        assert_eq!(s.hours[&hr(11, 3, 2)], 61.5);
    }

    #[test]
    fn unit_guessing_only_where_allowed() {
        let text = "time,temperature\n2026-11-03 02:00,17\n";
        let s = parse_series(text, true).unwrap();
        assert_eq!(s.hours[&hr(11, 3, 2)], 62.6);
        assert!(s.warnings[0].contains("°C"));
        assert!(parse_series(text, false).is_err());
    }

    #[test]
    fn ignores_dew_point_and_reports_missing_columns() {
        let s = parse_series(
            "Time,Dew point (F),Temperature (F)\n2026-11-03 02:00,30,61\n",
            false,
        )
        .unwrap();
        assert_eq!(s.hours[&hr(11, 3, 2)], 61.0);
        let e = parse_series("when,reading\n", true).unwrap_err();
        assert!(e.contains("when | reading"), "{e}");
    }

    #[test]
    fn refuses_utc_times() {
        for t in [
            "2026-11-03T07:00:00Z",
            "2026-11-03T02:00:00-05:00",
            "2026-11-03 02:00:00+0000",
        ] {
            let e = parse_series(&format!("time,temp (F)\n{t},61\n"), false).unwrap_err();
            assert!(e.contains("UTC"), "{t}: {e}");
        }
        assert!(parse_series("time,temp (F)\n11/03/2026 2:00:00 PM,61\n", false).is_ok());
    }

    #[test]
    fn refuses_utc_named_in_the_header() {
        // Values carry no offset, but the column says they are UTC: every hour would shift.
        for h in ["Time (UTC)", "Timestamp UTC", "Date/Time (GMT)"] {
            let e =
                parse_series(&format!("{h},temp (F)\n2026-11-03 07:00,61\n"), false).unwrap_err();
            assert!(e.contains("UTC"), "{h}: {e}");
        }
    }

    #[test]
    fn non_ascii_timestamps_do_not_panic() {
        let r = parse_series("time,temp (F)\n2026年11月03日 02:00,61\n", false);
        assert!(r.is_err());
    }

    #[test]
    fn letterlike_degree_signs_name_the_unit() {
        // Inkbird and others write ℉ / ℃ (single characters), not °F / °C.
        let s = parse_series("Time,Temperature(℉)\n2026-11-03 02:00,61\n", false).unwrap();
        assert_eq!(s.hours[&hr(11, 3, 2)], 61.0);
        assert!(s.warnings.is_empty());
        let s = parse_series("Time,Temperature(℃)\n2026-11-03 02:00,17\n", false).unwrap();
        assert_eq!(s.hours[&hr(11, 3, 2)], 62.6);
    }

    #[test]
    fn a_time_column_not_named_exactly_time_is_used() {
        // Readings at 2am and 3pm must not collapse into one midnight hour.
        let s = parse_series(
            "Date,Time (24h),Temperature (F)\n2026-11-03,02:00,60\n2026-11-03,15:00,70\n",
            false,
        )
        .unwrap();
        assert_eq!(s.hours[&hr(11, 3, 2)], 60.0);
        assert_eq!(s.hours[&hr(11, 3, 15)], 70.0);
        // A date with no time of day anywhere is refused, not read as midnight.
        let e = parse_series(
            "Date,Temperature (F)\n2026-11-03,60\n2026-11-03,70\n",
            false,
        )
        .unwrap_err();
        assert!(e.contains("time of day"), "{e}");
    }

    #[test]
    fn hour_ranges() {
        assert_eq!(ranges(&[6, 7, 8, 23]), "6am–9am, 11pm–12am");
        assert_eq!(ranges(&[0, 1, 12]), "12am–2am, 12pm–1pm");
    }
}
