---
slug: heat-log
title: Web page that turns a home thermometer's CSV export into a printable log of hours that break a tenant heat law or a maximum-indoor-temperature (cooling) law
verdict: revamp
---

This revamp builds on the earlier write-ups for `heat-log`
(`/ledger/heat-log.md`, and the revamp `/ledger/heat-log-20261209-002232.md`
that added Chicago, Massachusetts, DC, Philadelphia, Minnesota and custom
rules). Everything in them still holds. This one adds the summer half of the
same problem: indoor heat that is too high.

## Problem

**Original need (unchanged).** Tenants without heat are told to keep a log
of indoor temperatures several times a day, because an inspector visits once
and a 3am failure is gone by morning. Cheap logging thermometers export a
CSV, but nothing turned that file into a log checked against the law, and
Heat Seek NYC, which did, has closed. Sources are in the earlier write-ups.

**New need.** More and more places set a *maximum* indoor temperature for
rentals, and tenants whose air conditioning fails are given the same advice:
keep a log.

- Maryland made it statewide: from 1 June 2026, landlord-controlled A/C in
  covered units must keep 80°F or lower, June 1 to September 30
  (HB 153, Real Prop. §8-122; PK Law, Aug 2026,
  https://pklaw.com/articles/beat-the-heat-marylands-new-a-c-requirements-for-certain-residential-rental-units/).
  Montgomery County (Code §26-7, 80°F, June 1–Sept 30) and Prince George's
  County (CB-053-2020, 80°F from June 1) had their own rules first.
- Los Angeles County's Safe Indoor Temperature ordinance (County Code
  ch. 11.20, adopted 12 Aug 2025) requires 82°F or lower in all habitable
  rooms, enforced from 1 January 2027
  (https://file.lacounty.gov/SDSInter/bos/supdocs/206128.pdf).
- Phoenix (City Code §39-5: 82°F with A/C, 86°F with evaporative cooling),
  Tucson (Code §16-11: 82°F, evaporative below 86°F), Tempe (82°F / 88°F),
  and Dallas (Chapter 27: at least 15°F cooler than outside and never above
  85°F; code officers take "more than 100 calls daily" in heat waves,
  https://dallasexpress.com/city/heat-puts-code-compliance-officers-to-work/).
  Arizona's Attorney General sues landlords over indoor heat
  (https://www.azag.gov/press-release/attorney-general-mayes-warns-landlords-about-air-conditioning-failures-reminds).
- Tenants describe the fight: r/Dallas v1h2jq ("they took the temperature
  coming out of the vents and it's where they're supposed to be. Then I look
  at my thermometer..."), r/Tucson 15g766i ("Landlord refuses to meet cooling
  requirements specified in city code (82 degrees for AC/86 for swamp)").
- Tenant guides tell them to "keep a written log recording outdoor weather
  conditions alongside your indoor readings"
  (https://blog.olordy.com/right-to-cooling-laws-2026-tenant-heat-protections/,
  thecaliforniaevictionattorney.com, tenant-rights.com).

A logging thermometer already records every few minutes. What is missing is
the step from the file to "these hours, on these days, were above the legal
maximum". People do that by scrolling a phone chart or copying numbers by hand.

## Who benefits

Tenants in the places above whose A/C or evaporative cooler fails, plus the
tenant unions, legal aid offices and community heat projects that help them
(Arizona's tenant counselors, Maryland's Public Justice Center, CASA, LA
tenant groups). They already use, or can be pointed to, the heat-log page: a
group links straight to `…/heat-log/#phoenix` or `#maryland`. It runs on a
phone, reads the file locally, and prints.

## Existing solutions

- **Thermometer apps** (Govee, SensorPush, ThermoPro, Inkbird): chart and
  export the data but do not know any law, and do not produce a per-day log.
- **Paper logs and photos of a thermometer next to a clock**: what guides
  recommend. Slow, gaps overnight, easy to dispute.
- **Heat Seek NYC**: sensors and a violation log for NYC winter heat only;
  the nonprofit has closed.
- **NYC HPD Heat Sensors Program, Miami's heat-sensor study, CCHM/WE ACT**:
  landlord- or city-run sensors for selected buildings or households; not
  something a tenant can use on their own file, and NYC's covers heat only.
  NYC's cooling law (Local Law 23 of 2026) does not take effect until 2030.
- **JustFix** (NYC): heat and hot-water log for winter; no cooling.
- GitHub (`tenant temperature log`, `heat seek`, `apartment overheating
  sensor`) and crates.io (`temperature log`, `thermometer csv`): only Heat
  Seek's 2014–2016 repos and an AI eviction portal for New Jersey that logs
  temperatures by hand; nothing that checks a logger file against a cooling
  law.
- **heat-log itself**: does exactly this for minimum-heat laws, but every
  rule is a minimum, so it cannot express a maximum.

## Why build anything

The free, private, phone-friendly tool for the winter need already exists
and is in use. The summer need is the same file, the same hourly averaging,
the same printed log, with the comparison reversed and a few new places. No
existing tool does it; a new repo would duplicate all of heat-log's CSV
reading. Extending heat-log is the smallest step.

## Smallest useful intervention

**Kept exactly as it was:** every existing place id (`nyc`, `chicago`,
`massachusetts`, `dc`, `philadelphia`, `minnesota`, `custom:…`), the page and
its `#place` links, the CSV reader, the report wording and the hourly CSV
format for those rules, and all public Rust functions.

**Added:** maximum-temperature ("cooling") rules, picked from the same
menu:

- `maryland`, `montgomery-md`, `prince-georges`: 80°F, June 1–Sept 30.
- `la-county`: 82°F, all year.
- `phoenix` / `phoenix-evap`: 82°F / 86°F; `tucson` / `tucson-evap`: 82°F /
  86°F; `tempe` / `tempe-evap`: 82°F / 88°F; all year.
- `dallas`: 85°F, and with outdoor temperatures also "at least 15°F cooler
  than outside"; outdoor data from Open-Meteo or the user's own file.
- `custom-cool:MM-DD,MM-DD,MAX` for anywhere else.

The log then reports hours *above* the legal maximum, the highest indoor
temperature, and in the hourly CSV a `legal_maximum_f` column.

## Success criterion

- All existing tests pass unchanged (the NYC end-to-end CSV and HTML
  strings are byte-for-byte the same).
- New unit tests pin each cooling preset's limit and season, the Dallas
  15-degree rule with and without outdoor data, the boundary (exactly at the
  maximum is not a violation), and custom-cool parsing.
- An end-to-end test turns a July logger file into a Phoenix log with the
  right hour count, days, highest temperature and CSV header.
- `/forge/gates.sh` passes and the page builds.

## Maintenance

No server and no key; GitHub Pages hosting is free. Open-Meteo is optional.
What can break it: a city changing its number or season (one entry in
`Rule::from_id`, pinned by a test, plus the custom forms as a fallback), or a
thermometer brand changing its export format (same as before). New cooling
laws (for example NYC's in 2030) are one preset each.

## Decision

**Revamp.** The need is real and growing: Maryland's statewide A/C rule began
in June 2026, LA County's 82°F rule is enforced from 1 January 2027, and
Arizona and Dallas tenants already fight over indoor heat with hand-made
logs. It is the mirror image of heat-log's need — the same thermometer file
checked against a housing temperature law — so extending heat-log, not a new
tool, is right. Additions are opt-in place ids; every existing link, rule and
output stays the same. The page reports hours against the published number
and says it is not legal advice.

## Also considered

- tri-release-lookup (search toxic releases near home while EPA's TRI Explorer is offline until 2027): EPA's TRI Search, EZ Search, Toxics Tracker and the basic data files are still online and up to date, and Social Explorer carries TRI.
- rmp-facility-finder (find chemical facilities with Risk Management Plans near you after EPA removed its RMP Public Data Tool in 2025): rmpmap.org, the Data Liberation Project's RMP viewer and spreadsheets, and Prevent Chemical Disasters' tracker already cover it.
- national-pharmacy-layer (replace HIFLD Open's pharmacy layer, r/gis 1fq7pgi): HIFLD Next/screening-tools.com restored layers, OSM Overpass and NPPES already serve it, and the one asker was answered.
- places-service-area (population-weighted CDC PLACES health estimates for a multi-tract service area, as an acs-area-profile add-on): UCSF Health Atlas already does weighted custom-area selections free, and I found no sourced demand.
- beach-rainfall-advisory (rain-based swim advisories after Ontario health units stopped beach testing): EPA's Virtual Beach and Swim Guide exist, demand is one article, and swim-safety calls are health-adjacent.
