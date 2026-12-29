//! CSV preview rows follow CSV records, not physical lines: a quoted cell may
//! span several lines and still stays in one row (#400).

use zalo_rust::doc_preview::parse_sheets_from_text;

fn csv_rows(text: &str) -> Vec<Vec<String>> {
    let sheets = parse_sheets_from_text(text, "csv");
    assert_eq!(sheets.len(), 1);
    assert_eq!(sheets[0].name, "CSV");
    sheets[0].rows.clone()
}

fn row(cells: &[&str]) -> Vec<String> {
    cells.iter().map(|c| c.to_string()).collect()
}

#[test]
fn crlf_line_break_inside_quotes_stays_in_one_cell() {
    let text = "ID,Note,Total\r\n1,\"Line A\r\nLine B\",250\r\n2,OK,300\r\n";
    assert_eq!(
        csv_rows(text),
        vec![
            row(&["ID", "Note", "Total"]),
            row(&["1", "Line A\nLine B", "250"]),
            row(&["2", "OK", "300"]),
        ]
    );
}

#[test]
fn lf_line_break_inside_quotes_stays_in_one_cell() {
    let text = "ID,Note,Total\n1,\"Line A\nLine B\",250\n2,OK,300";
    assert_eq!(
        csv_rows(text),
        vec![
            row(&["ID", "Note", "Total"]),
            row(&["1", "Line A\nLine B", "250"]),
            row(&["2", "OK", "300"]),
        ]
    );
}

#[test]
fn row_cap_counts_records_not_physical_lines() {
    let mut text = String::from("ID,Note,Total\r\n");
    for id in 1..=150 {
        text.push_str(&format!("{id},\"first\r\nsecond\",{}\r\n", id * 10));
    }
    let rows = csv_rows(&text);
    // MAX_SHEET_ROWS is 100: the header plus 99 records, each spanning two lines.
    assert_eq!(rows.len(), 100);
    assert!(rows.iter().all(|r| r.len() == 3), "{rows:?}");
    assert_eq!(rows[99], row(&["99", "first\nsecond", "990"]));
}

#[test]
fn escaped_quotes_and_commas_on_one_line_still_parse() {
    let text = "a,b,c\n1,\"x, \"\"y\"\"\",3\n";
    assert_eq!(
        csv_rows(text),
        vec![row(&["a", "b", "c"]), row(&["1", "x, \"y\"", "3"])]
    );
}

#[test]
fn stray_quote_inside_unquoted_cell_does_not_swallow_later_rows() {
    let text = "Size,Qty\r\n5\" screen,10\r\n7\" screen,4\r\n";
    assert_eq!(
        csv_rows(text),
        vec![
            row(&["Size", "Qty"]),
            row(&["5\" screen", "10"]),
            row(&["7\" screen", "4"]),
        ]
    );
}

#[test]
fn blank_lines_between_records_are_skipped() {
    let text = "a,b\r\n\r\n   \r\n1,2\r\n";
    assert_eq!(csv_rows(text), vec![row(&["a", "b"]), row(&["1", "2"])]);
}

#[test]
fn tsv_still_splits_on_tabs_per_line() {
    let sheets = parse_sheets_from_text("a\tb\n\"x\ty\n", "tsv");
    assert_eq!(sheets.len(), 1);
    assert_eq!(sheets[0].name, "TSV");
    assert_eq!(sheets[0].rows, vec![row(&["a", "b"]), row(&["\"x", "y"])]);
}
