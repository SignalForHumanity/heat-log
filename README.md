# heat-log

**Use it: https://signalforhumanity.github.io/heat-log/**

Tenants without heat are told to keep a log: date, time, indoor (and in New
York, outdoor) temperature, a few times a day, with photos of the
thermometer next to a clock. That is the advice in New York, Chicago,
Boston, Philadelphia and elsewhere, because an inspector visits once and a
heat failure at 3am is gone by morning. Thermometers that record the temperature every
few minutes and export a CSV file now cost $15 to $50, but there was nothing
to turn that file into a log. Heat Seek NYC, the nonprofit whose sensors did
this, has closed.

The same goes for summer. Maryland (statewide from June 2026), Los Angeles
County (enforced from January 2027), Phoenix, Tucson, Tempe and Dallas set a
*maximum* indoor temperature for rentals, and tenants whose air conditioning
or swamp cooler fails are told to keep the same kind of log.

This page reads the file, checks every hour against the heat law or the
cooling law of the place you pick, and prints a log for 311, a housing inspector, a lawyer, or
court. A tenant group can link straight to its place, for example
`https://signalforhumanity.github.io/heat-log/#chicago`. The file is read in the
browser and never uploaded. It works on a phone.

## The laws it checks

**New York City** (the default), NYC Housing Maintenance Code §27-2029,
October 1 to May 31:

- **6am to 10pm:** at least 68°F inside whenever it is below 55°F outside.
- **10pm to 6am:** at least 62°F inside, whatever the weather.

Other places (none of these depends on the outdoor temperature):

| Place (link id) | Season | Day | Night | Source |
|---|---|---|---|---|
| Chicago (`#chicago`) | Sep 15 until Jun 1 | 68°F 8:30am–10:30pm | 66°F | Municipal Code 14X-8-802.2.2, [city heat ordinance page](https://www.chicago.gov/city/en/depts/bldgs/supp_info/chicago-heat-ordinance.html) |
| Massachusetts, incl. Boston (`#massachusetts`) | Sep 15–May 31 | 68°F 7am–11pm | 64°F | [105 CMR 410.180](https://www.law.cornell.edu/regulations/massachusetts/105-CMR-410-180) (2023) |
| Washington, DC (`#dc`) | Oct 1–May 1 | 68°F 6:30am–11pm | 65°F | 14 DCMR §501, [OAG tenant alert](https://oag.dc.gov/release/tenant-alert-you-have-right-stay-warm-your) |
| Philadelphia (`#philadelphia`) | Oct 1–Apr 30 | 68°F | 68°F | Property Maintenance Code PM-602, [L&I](https://www.phila.gov/2026-01-30-know-your-heat-rights-staying-safe-and-warm-during-philadelphias-cold-months/) |
| Minnesota (`#minnesota`) | Oct 1–Apr 30 | 68°F | 68°F | [Minn. Stat. §504B.161](https://www.revisor.mn.gov/statutes/cite/504b.161) |
| Anywhere else (`#custom`) | you enter it | you enter it | you enter it | your city's code |

### Too hot: maximum indoor temperature (cooling) laws

An hour counts when its average is *above* the maximum; exactly at the
maximum is fine.

| Place (link id) | Season | Maximum | Source |
|---|---|---|---|
| Maryland, statewide (`#maryland`) | Jun 1–Sep 30 | 80°F | Real Prop. §8-122 (HB 153, 2026), units where the landlord must provide or has provided A/C, from June 1, 2026 ([PK Law summary](https://pklaw.com/articles/beat-the-heat-marylands-new-a-c-requirements-for-certain-residential-rental-units/)) |
| Montgomery County, MD (`#montgomery-md`) | Jun 1–Sep 30 | 80°F | County Code §26-7 (Bill 24-19), [People's Law Library](https://www.peoples-law.org/air-conditioning-required-residential-rental-property) |
| Prince George's County, MD (`#prince-georges`) | Jun 1–Sep 30 | 80°F | County Code §13-162.02 (CB-053-2020), landlord-provided A/C |
| Los Angeles County (`#la-county`) | all year | 82°F | County Code ch. 11.20, unincorporated areas and cities using the County Code, enforced from Jan 1, 2027; small-property landlords may at first cool only one habitable room ([ordinance analysis](https://file.lacounty.gov/SDSInter/bos/supdocs/206128.pdf)) |
| Phoenix (`#phoenix`, `#phoenix-evap`) | all year | 82°F A/C, 86°F evaporative | City Code §39-5 |
| Tucson (`#tucson`, `#tucson-evap`) | all year | 82°F A/C, below 86°F evaporative | City Code §16-11 |
| Tempe (`#tempe`, `#tempe-evap`) | all year | 82°F A/C, 88°F evaporative | City Code §21-34 |
| Dallas (`#dallas`) | all year | 85°F, and at least 15°F cooler than outside | City Code ch. 27 |
| Anywhere else (`#custom-cool`) | you enter it | you enter it | your city's code |

Dallas's 15-degree part needs outdoor temperatures (Open-Meteo for Dallas,
or your own file); without them only hours above 85°F are counted. The
15-degree part is only applied when it is above 85°F outside; on milder days
it would set limits of 70°F or less (45°F on a 60°F winter day) and flag
ordinary hours, so the log never overstates. For
Tucson's evaporative rule ("below 86°F") an hour at exactly 86°F is not
listed, so the log never overstates. The Arizona city rules apply where the
landlord provides cooling. New York City's cooling law (Local Law 23 of
2026) starts in 2030 and is not included yet.

Where a rule changes on the half hour (Chicago at 8:30am and 10:30pm, DC at
6:30am), that clock hour is checked against the lower minimum, so the log
never overstates. Hot water is not checked.

## How it counts

- Readings are averaged into clock hours, in the logger's local time. An hour
  counts as below the minimum when its average is.
- NYC's daytime rule needs the outdoor temperature. The page can fetch hourly
  Central Park temperatures from [Open-Meteo](https://open-meteo.com/) (it
  sends only the first and last date of the log), or read an outdoor CSV.
  For the other places outdoor temperatures (for that city) are optional and
  only shown in the log.
  Open-Meteo's values are modelled, not an official station record. Without
  outdoor data, night hours are still checked and daytime hours below 68°F
  are marked "possible".
- Hours outside heat season (or cooling season) are listed but not checked.
- For cooling rules the hourly CSV calls the limit column `legal_maximum_f`
  instead of `legal_minimum_f`; heat-rule files are unchanged.

## Files it reads

Any CSV with a time column and a temperature column, found by their names
(`Timestamp`, `Date`+`Time`, `Temperature_Fahrenheit`, `Temp (°C)`, `Temperature(℉)` ...).
Times must include the time of day and be in local time; a file whose time
column says UTC or GMT, or whose times carry an offset, is refused.
Comma, semicolon and tab separators work. Dates may be `2026-11-10 14:05`,
`2026/11/10`, or US `11/10/2026 2:05 PM`; day-first dates (`10.11.2026`)
are refused rather than misread. °C is converted; when the indoor file
doesn't name its unit, the values decide (indoor °C and °F don't overlap),
and the report says so. An outdoor file must name its unit.

The exact export formats of SensorPush, Govee, ThermoPro, Inkbird and
SwitchBot are not published. If your file isn't read, please open an issue
with its first two lines.

## Limits

- The tenant controls the thermometer, so this is the tenant's own record,
  like a handwritten log, not independent evidence. Keep the original file,
  note where the thermometer was, and keep it away from windows, radiators
  and the floor. Consumer thermometers are typically accurate to about ±1°F.
- Most cooling laws say the system must be *able* to keep the maximum. A
  log of hot hours is evidence it did not; it does not show why (a broken
  unit, a window left open, a thermostat set high). Note what you did.
- Only the places listed, plus a custom rule. A city whose rule depends on
  the outdoor temperature (as NYC's does) needs code, not just the custom
  form; please open an issue with the rule and its source.
- Chicago's special first- and last-month rules for "two-pipe" buildings
  (64°F at all hours) and rules for tenant-controlled heating equipment are
  not modelled; the log uses the standard central-heat rule.
- Philadelphia also requires heat in May and September whenever it is below
  60°F outside (PM-602); those months are listed as outside heat season,
  not checked.
- Philadelphia's and Minnesota's rules cover buildings and units where the
  landlord supplies the heat; check that yours is covered.
- Not legal advice.

## Build

```
cargo test
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130
cargo build --lib --release --target wasm32-unknown-unknown
wasm-bindgen --target web --no-typescript --out-dir docs/pkg target/wasm32-unknown-unknown/release/heat_log.wasm
cp -R web/. docs/
```

`docs/` is the published page (GitHub Pages, `main` branch, `/docs`). Edit
`web/`, not `docs/`. All logic is in `src/lib.rs`; the page is a thin shell.
Each place is one entry in `Rule::from_id`, with its source in a comment and
a unit test pinning its season and hours.

See [PROBLEM.md](PROBLEM.md) for the research behind it.

## License

MIT OR Apache-2.0.
