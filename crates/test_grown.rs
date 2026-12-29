//! Small files with one place grown at a time: cut off, a number out of all
//! bounds, or a line repeated.

const NUMBERS: [&str; 6] = ["65536", "2147483647", "4294967297", "1e60", "-1", "0"];

/// What was done, and the result. `text` is plain ASCII.
pub fn grown(text: &str) -> Vec<(String, String)> {
    let cut = |part| {
        let end = text.len() * part / 12;
        (format!("cut after {end}"), text[..end].to_owned())
    };
    let mut all: Vec<_> = (1..12).map(cut).collect();

    let bytes = text.as_bytes();
    let word = |at: usize| {
        (bytes.get(at)).is_some_and(|b| b.is_ascii_alphanumeric() || b"#._<".contains(b))
    };
    let mut numbers = NUMBERS.iter().cycle();
    let mut at = 0;
    while at < bytes.len() {
        if !bytes[at].is_ascii_digit() || at > 0 && word(at - 1) {
            at += 1;
            continue;
        }
        let rest = text[at..].trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
        let end = text.len() - rest.len();
        if !word(end) {
            let number = numbers.next().unwrap();
            let result = format!("{}{number}{rest}", &text[..at]);
            all.push((format!("{number} at {at}"), result));
        }
        at = end;
    }

    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let (before, after) = (&text[..at], &text[at + line.len()..]);
        let result = format!("{before}{}{after}", line.repeat(400));
        all.push((format!("line at {at} repeated"), result));
        at += line.len();
    }
    all
}
