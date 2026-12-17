//! End to end: a logger export and an outdoor file in, the printed report and CSV out.
use heat_log::check_csv;

const INDOOR: &str = "\u{feff}Timestamp,Temperature_Fahrenheit,Relative_Humidity\n\
2026-11-03 01:00:00,61.0,40\n\
2026-11-03 01:30:00,60.0,40\n\
2026-11-03 02:10:00,63.0,40\n\
2026-11-03 09:00:00,66.0,40\n\
2026-11-03 10:00:00,66.0,40\n\
2026-11-03 14:00:00,64.0,40\n\
2026-11-04 12:00:00,66.0,40\n\
2026-06-10 02:00:00,50.0,40\n";

const OUTDOOR: &str = "time,temperature (F)\n\
2026-11-03T09:00,40\n2026-11-03T10:00,41\n2026-11-03T14:00,58\n";

#[test]
fn hours_below_the_minimum_are_found_and_reported() {
    let c = check_csv(INDOOR, OUTDOOR).unwrap();
    let csv = c.csv();
    // 1am averages 60.5 (< 62 at night); 2am is fine; 9 and 10am are cold outside and < 68;
    // 2pm is 58 outside, so no minimum; Nov 4 noon has no outdoor reading; June is off season.
    assert!(
        csv.contains("2026-11-03,01:00,60.5,,62.0,violation\n"),
        "{csv}"
    );
    assert!(csv.contains("2026-11-03,02:00,63.0,,62.0,ok\n"));
    assert!(csv.contains("2026-11-03,09:00,66.0,40.0,68.0,violation\n"));
    assert!(csv.contains("2026-11-03,14:00,64.0,58.0,,ok\n"));
    assert!(csv.contains("2026-11-04,12:00,66.0,,,possible (no outdoor temperature)\n"));
    assert!(csv.contains("2026-06-10,02:00,50.0,,,outside heat season\n"));

    let html = c.html();
    assert!(
        html.contains("<th>Hours below the legal minimum</th><td>3</td>"),
        "{html}"
    );
    assert!(html.contains("<th>Days with at least one such hour</th><td>1</td>"));
    assert!(html.contains("<td>2026-11-03</td><td>1am–2am, 9am–11am</td><td>60.5°F at 1am</td>"));
    assert!(html.contains("<td>2026-11-04</td><td>possible: 12pm–1pm</td>"));
    assert!(html.contains("outside heat season"));
}

#[test]
fn file_text_in_messages_is_escaped() {
    let c = check_csv("time,temp <b>x</b>\n2026-11-03 01:00,61\n", "").unwrap();
    assert!(!c.html().contains("<b>"));
    assert!(c.html().contains("&lt;b&gt;"));
}

#[test]
fn errors_say_which_file() {
    assert!(check_csv("a,b\n1,2\n", "")
        .err()
        .unwrap()
        .starts_with("Indoor file:"));
    let e = check_csv(INDOOR, "time,temperature\n2026-11-03T09:00,40\n")
        .err()
        .unwrap();
    assert!(
        e.starts_with("Outdoor file:") && e.contains("°F or °C"),
        "{e}"
    );
}

#[test]
fn other_places_use_their_own_rule() {
    use heat_log::check_csv_for;
    // A Chicago night at 64°F breaks the 66°F night minimum; no outdoor data is needed.
    let indoor = "Timestamp,Temperature_Fahrenheit\n\
2026-01-05 02:00:00,64.0\n\
2026-01-05 08:00:00,67.0\n\
2026-01-05 09:00:00,67.0\n\
2026-01-05 15:00:00,70.0\n";
    let c = check_csv_for(indoor, "", "chicago").unwrap();
    let csv = c.csv();
    assert!(
        csv.contains("2026-01-05,02:00,64.0,,66.0,violation\n"),
        "{csv}"
    );
    assert!(csv.contains("2026-01-05,08:00,67.0,,66.0,ok\n"));
    assert!(csv.contains("2026-01-05,09:00,67.0,,68.0,violation\n"));
    assert!(csv.contains("2026-01-05,15:00,70.0,,68.0,ok\n"));
    let html = c.html();
    assert!(html.contains("<th>Law checked</th><td>Chicago:"), "{html}");
    assert!(html.contains("<th>Hours below the legal minimum</th><td>2</td>"));
    assert!(html.contains("<td>2026-01-05</td><td>2am–3am, 9am–10am</td>"));
    // Only NYC's rule needs outdoor temperatures, so no "possible" hours or note.
    assert!(!html.contains("possible"));

    // The old entry point is NYC.
    assert_eq!(
        check_csv(indoor, "").unwrap().csv(),
        check_csv_for(indoor, "", "nyc").unwrap().csv()
    );
    assert!(check_csv_for(indoor, "", "custom:bad")
        .err()
        .unwrap()
        .contains("custom rule"));
}

#[test]
fn cooling_rules_report_hours_above_the_maximum() {
    use heat_log::check_csv_for;
    let indoor = "Timestamp,Temperature_Fahrenheit\n\
2026-07-14 02:00:00,84.0\n\
2026-07-14 02:30:00,85.0\n\
2026-07-14 03:00:00,81.0\n\
2026-07-14 15:00:00,90.0\n\
2026-07-15 15:00:00,82.0\n";
    let c = check_csv_for(indoor, "", "phoenix").unwrap();
    let csv = c.csv();
    assert!(
        csv.starts_with("date,hour,indoor_f,outdoor_f,legal_maximum_f,status\n"),
        "{csv}"
    );
    assert!(
        csv.contains("2026-07-14,02:00,84.5,,82.0,violation\n"),
        "{csv}"
    );
    assert!(csv.contains("2026-07-14,03:00,81.0,,82.0,ok\n"));
    assert!(csv.contains("2026-07-15,15:00,82.0,,82.0,ok\n"));
    let html = c.html();
    assert!(
        html.contains("<th>Hours above the legal maximum</th><td>2</td>"),
        "{html}"
    );
    assert!(html.contains("<th>Days with at least one such hour</th><td>1</td>"));
    assert!(html.contains("<th>Highest indoor temperature in a violation hour</th><td>90.0°F</td>"));
    assert!(html.contains("<th>Hours above the maximum</th><th>Highest inside</th>"));
    assert!(html.contains("<td>2026-07-14</td><td>2am–3am, 3pm–4pm</td><td>90.0°F at 3pm</td>"));
    assert!(!html.contains("minimum"));
}

#[test]
fn maryland_is_checked_in_summer_only_and_dallas_uses_the_outdoor_file() {
    use heat_log::check_csv_for;
    let indoor = "Timestamp,Temperature_Fahrenheit\n\
2026-05-31 15:00:00,85.0\n\
2026-06-01 15:00:00,81.0\n";
    let csv = check_csv_for(indoor, "", "maryland").unwrap().csv();
    assert!(
        csv.contains("2026-05-31,15:00,85.0,,,outside cooling season\n"),
        "{csv}"
    );
    assert!(csv.contains("2026-06-01,15:00,81.0,,80.0,violation\n"));

    let indoor = "Timestamp,Temperature_Fahrenheit\n2026-07-01 15:00:00,82.0\n";
    let outdoor = "time,temperature (F)\n2026-07-01T15:00,95\n";
    let c = check_csv_for(indoor, outdoor, "dallas").unwrap();
    assert!(c
        .csv()
        .contains("2026-07-01,15:00,82.0,95.0,80.0,violation\n"));
    let c = check_csv_for(indoor, "", "dallas").unwrap();
    assert!(c.csv().contains("2026-07-01,15:00,82.0,,85.0,ok\n"));
    assert!(c
        .html()
        .contains("15°F cooler than outside was not checked"));
}
