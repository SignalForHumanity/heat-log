---
slug: heat-log
title: Web page that turns a home thermometer's CSV export into a printable heat-law violation log for NYC, Chicago, Massachusetts, DC, Philadelphia, Minnesota or a custom rule
verdict: revamp
---

This revamp extends the earlier write-up for `heat-log` (NYC only, see the
`/ledger/heat-log.md` entry). Everything that tool did keeps working; this
cycle adds the heat rules of other places where tenants are told to log
temperatures by hand.

## Problem

Tenants whose landlord controls the heat must prove the apartment is too cold
before a city inspector, a landlord or a court acts. In New York, Tenant
Triage NYC tells them to "Write down the date, time, indoor temp, and outdoor
temp" a few times a day on Met Council's paper heat log
(https://tenanttriagenyc.org/scenarios/heat-hot-water). The same advice is
given everywhere else, with no tool behind it:

- Chicago Sun-Times explainer on the heat ordinance: "Tenants can also start
  a log documenting the temperatures at different times of the day over the
  course of several days"
  (https://chicago.suntimes.com/2023/10/31/23933900/heat-ordinance-explainer-cold-winter-first-snow).
- r/chicago, "I live in an apartment where I don't control the heat, and
  Rany Management won't keep the heat to correct temp" (62–63°F all winter;
  answers: take timestamped photos of a thermometer):
  https://www.reddit.com/r/chicago/comments/1hubmd2/
- r/AskChicago, "My apartment was at an illegal temperature last week": the
  inspector could not get in while the tenant was at work, and management
  said heat was restored while the thermometer still read 62°F. A commenter
  documents with several min/max thermometers:
  https://www.reddit.com/r/AskChicago/comments/1izn9h3/
- r/chicago, "How to landlord with heat that inconsistently drops below heat
  minimum": https://www.reddit.com/r/chicago/comments/rdl05l/ , and
  r/chicagoapartments "no heat for 40 days":
  https://www.reddit.com/r/chicagoapartments/comments/1r2xdph/
- Boston: r/boston "Landlord violating min temperature" (the inspector only
  sees one moment): https://www.reddit.com/r/boston/comments/1avgc7m/
- Philadelphia received 1,352 no-heat complaints in 2025, 570 of which became
  violations (L&I, https://www.phila.gov/2026-01-30-know-your-heat-rights-staying-safe-and-warm-during-philadelphias-cold-months/).

Cheap logging thermometers ($15–50) already record every few minutes and
export a CSV. What goes wrong is the last step: nobody turns that file into a
log that applies the local rule (season, day and night hours, minimums). An
inspector's one visit misses a heat failure that happens at night, and a
hand log or a phone photo is easy to dismiss.

## Who benefits

Renters without heat in New York City, Chicago, Massachusetts (Boston and
every other town under the State Sanitary Code), Washington DC, Philadelphia
and Minnesota, and in any other city through a custom rule; plus the tenant
unions, hotlines and legal-aid staff who advise them. They find it through a
link from those groups, a Reddit answer, or search. It is a web page that
works on a phone: pick the place, open the thermometer's CSV, print.

## Existing solutions

- **Heat Seek NYC** (https://heatseek.org): free sensors and a violation web
  app, NYC only. The project closed in 2024 ("This project has been put to
  rest", https://civictech.guide/projects/heatseek).
- **NYC Heat Sensors Program**: landlord-installed sensors in selected NYC
  buildings; tenants do not control it, and it is NYC only.
- **Paper logs**: Met Council's NYC heat log, the NYC Public Engagement
  Unit's template. Hand-written, a few readings a day.
- **City guidance** (chicago.gov heat ordinance page, boston.gov "Home heating
  help for tenants", phila.gov, DC OAG tenant alert, HOME Line in Minnesota):
  states the rule and says to call 311; no logging tool.
- **Logger apps** (SensorPush, Govee, ThermoPro, Inkbird, SwitchBot): graphs
  and CSV export, but no heat-law check, no hour-by-hour violation list.
- **Evidence apps** (JustFix, DepositHawk, Kibbo guides): photo and note
  timelines, no temperature rules.
- **Humidity tools** (DampTrace, DampLog): damp and mould, not heat law.
- GitHub (`heat law tenant temperature`, `no heat tenant`, `heat seek`) and
  crates.io (`heat ordinance`, `temperature log csv`, `thermometer logger`):
  only Heat Seek's old repos, an NYC tenant guide and an AI repair-letter
  agent; nothing that checks a temperature log against a heat rule.
- The published `heat-log` tool: does exactly this, but only for NYC. Its
  README already says "Other cities' rules would be one more row."

## Why build anything

The gap outside NYC is the same gap heat-log closed in NYC: the data exists
in the tenant's own thermometer, and nothing applies the local rule to it.
Extending heat-log costs far less than a new tool and keeps one page for
tenant groups to link. Each place's rule is small, public and stable (a
season, a day window, two minimums), so adding them is a table, not a new
system.

## Smallest useful intervention

Add a "Where do you live?" choice to the existing page, with these rules from
official sources, and a custom rule for anywhere else:

| Place | Season | Day | Night |
|---|---|---|---|
| New York City (unchanged, default) | Oct 1–May 31 | 68°F 6am–10pm when below 55°F outside | 62°F |
| Chicago (14X-8-802.2.2) | Sep 15–until Jun 1 | 68°F 8:30am–10:30pm | 66°F |
| Massachusetts (105 CMR 410.180) | Sep 15–May 31 | 68°F 7am–11pm | 64°F |
| Washington DC (14 DCMR 501) | Oct 1–May 1 | 68°F 6:30am–11pm | 65°F |
| Philadelphia (PM-602) | Oct 1–Apr 30 | 68°F all hours | 68°F |
| Minnesota (Minn. Stat. 504B.161) | Oct 1–Apr 30 | 68°F all hours | 68°F |
| Custom | any | any day window and minimum | any |

Where a rule changes on the half hour (Chicago, DC), the mixed clock hour is
checked against the lower minimum, so the log never overstates. Outdoor
temperatures can still be fetched for the chosen place (only NYC's rule needs
them). The existing `check_csv` function, the CSV columns, the NYC report and
the page address stay the same.

## Success criterion

- Unit tests pin each preset's season edges, day/night boundaries and
  minimums to the cited rule text; the original NYC tests pass unchanged.
- A Chicago fixture log with a cold night produces the same violation hours
  as a hand count.
- A tenant outside NYC gets from export file to printed log in under five
  minutes on a phone, choosing only the place.

## Maintenance

Static page on GitHub Pages; no server, no data kept, no cost. What can break
it: a city changes its heat rule (a one-row change, with the source cited in
the code and README), a logger changes its export format (header detection
and an issue with two lines of the file), or Open-Meteo's free archive API
changes (outdoor files still work, and only NYC needs outdoor data).

## Decision

Revamp `heat-log`. The need is sourced in several cities (tenants told to log
temperatures by hand in Chicago, Boston and Philadelphia, inspectors who come
once), no free tool applies those cities' rules to a thermometer's file, and
heat-log already does exactly this for NYC with an explicit note that other
cities would be one more row. Extending it is cheaper and more useful than a
new tool.

## Also considered

- section8-rent-portion-check (let voucher holders check their HUD rent share and the 40% rule): crowded; us-calculator.com, section8calculator.com, Fortress, calculates.pro and PHA calculators (Santa Cruz, KCDC) already do it.
- utility-shutoff-protection-lookup (winter disconnection rules by state for renters behind on utilities): the LIHEAP Clearinghouse tables, willigetcutoff.com, electricrates.org and many state guides already cover it.
- tenant-bank-payment-match (match a tenant's bank-statement rent payments against the landlord's ledger, r/NYCapartments 1dibm8k): free in-browser reconciliation tools that upload nothing (atesensoftware, Ledgerler, harugitae-dotcom/bank-reconciliation) already match two CSVs, and rent-ledger-check covers the ledger side.
- damp-humidity-log-report (turn a hygrometer CSV into damp and mould evidence): DampTrace, DampLog, DampApp Pro's calculators and the loggers' own graphs already exist.
