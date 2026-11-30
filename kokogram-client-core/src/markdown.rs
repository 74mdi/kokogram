//! Markdown-lite for chat, the same grammar as web/src/lib/markdown.ts: **bold**, *italic*, ~~strike~~, `code`,
//! ```fenced``` blocks, > quotes, ||spoilers|| and bare http(s) links. The result is flat: each span carries its
//! own style flags, so a client only has to draw a list of styled runs. Nothing here ever produces markup.

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
    pub spoiler: bool,
    pub link: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockKind {
    Para,
    Quote,
    Pre,
}

/// A quote keeps its lines joined with `\n` inside the spans. A code block is one plain span.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub kind: BlockKind,
    pub spans: Vec<Span>,
}

#[derive(Clone, Copy, Default)]
struct Style {
    bold: bool,
    italic: bool,
    strike: bool,
    spoiler: bool,
}

type Setter = fn(&mut Style);

fn push(out: &mut Vec<Span>, text: String, st: Style, code: bool, link: Option<String>) {
    if text.is_empty() {
        return;
    }
    let s = Span { text, bold: st.bold, italic: st.italic, strike: st.strike, code, spoiler: st.spoiler, link };
    if let Some(last) = out.last_mut() {
        if last.link.is_none() && s.link.is_none() && !last.code && !s.code && (last.bold, last.italic, last.strike, last.spoiler) == (s.bold, s.italic, s.strike, s.spoiler) {
            last.text.push_str(&s.text);
            return;
        }
    }
    out.push(s);
}

fn find(s: &[char], from: usize, pat: &[char]) -> Option<usize> {
    (from..s.len().saturating_sub(pat.len() - 1)).find(|&i| s[i..].starts_with(pat))
}

/// Only http and https links count, and trailing sentence punctuation stays outside the link.
fn url_at(s: &[char], i: usize) -> Option<String> {
    let rest: String = s[i..].iter().take_while(|c| !c.is_whitespace() && !matches!(c, '<' | '>' | '"' | '\'' | '`')).collect();
    let low = rest.to_ascii_lowercase();
    if !(low.starts_with("http://") || low.starts_with("https://")) {
        return None;
    }
    let t = rest.trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']']);
    (t.len() > low.find("//").map(|p| p + 2).unwrap_or(0)).then(|| t.to_string())
}

fn inline(s: &[char], st: Style, depth: u8, out: &mut Vec<Span>) {
    let mut buf = String::new();
    let mut i = 0;
    macro_rules! flush {
        () => {
            push(out, std::mem::take(&mut buf), st, false, None)
        };
    }
    while i < s.len() {
        if s[i] == '`' {
            if let Some(end) = (i + 1..s.len()).find(|&j| s[j] == '`').filter(|&e| e > i + 1) {
                flush!();
                push(out, s[i + 1..end].iter().collect(), st, true, None);
                i = end + 1;
                continue;
            }
        }
        let pairs: [(&[char], Setter); 3] = [(&['*', '*'], |t| t.bold = true), (&['~', '~'], |t| t.strike = true), (&['|', '|'], |t| t.spoiler = true)];
        let mut hit = false;
        for (mark, set) in pairs {
            if depth < 4 && s[i..].starts_with(mark) {
                if let Some(end) = find(s, i + 2, mark).filter(|&e| e > i + 2) {
                    flush!();
                    let mut inner = st;
                    set(&mut inner);
                    inline(&s[i + 2..end], inner, depth + 1, out);
                    i = end + 2;
                    hit = true;
                    break;
                }
            }
        }
        if hit {
            continue;
        }
        if depth < 4 && s[i] == '*' && s.get(i + 1).is_some_and(|c| *c != '*' && *c != ' ') {
            if let Some(end) = (i + 1..s.len()).find(|&j| s[j] == '*').filter(|&e| e > i + 1 && s[e - 1] != ' ') {
                flush!();
                inline(&s[i + 1..end], Style { italic: true, ..st }, depth + 1, out);
                i = end + 1;
                continue;
            }
        }
        if i == 0 || s[i - 1].is_whitespace() || s[i - 1] == '(' {
            if let Some(url) = url_at(s, i) {
                flush!();
                let n = url.chars().count();
                push(out, url.clone(), st, false, Some(url));
                i += n;
                continue;
            }
        }
        buf.push(s[i]);
        i += 1;
    }
    flush!();
}

pub fn parse_inline(src: &str) -> Vec<Span> {
    let chars: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    inline(&chars, Style::default(), 0, &mut out);
    out
}

pub fn parse(src: &str) -> Vec<Block> {
    let norm = src.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = norm.split('\n').collect();
    let mut blocks = Vec::new();
    let mut para: Vec<&str> = Vec::new();
    let flush = |para: &mut Vec<&str>, blocks: &mut Vec<Block>| {
        if !para.is_empty() {
            blocks.push(Block { kind: BlockKind::Para, spans: parse_inline(&para.join("\n")) });
            para.clear();
        }
    };
    let is_q = |l: &str| l.starts_with("> ") || l == ">";
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        if line.starts_with("```") {
            if let Some(close) = (i + 1..lines.len()).find(|&j| lines[j] == "```") {
                flush(&mut para, &mut blocks);
                let text = lines[i + 1..close].join("\n");
                blocks.push(Block { kind: BlockKind::Pre, spans: vec![Span { text, code: true, ..Span::default() }] });
                i = close + 1;
                continue;
            }
        }
        if is_q(line) {
            flush(&mut para, &mut blocks);
            let mut q = Vec::new();
            while i < lines.len() && is_q(lines[i]) {
                q.push(lines[i].get(2..).unwrap_or(""));
                i += 1;
            }
            blocks.push(Block { kind: BlockKind::Quote, spans: parse_inline(&q.join("\n")) });
            continue;
        }
        para.push(line);
        i += 1;
    }
    flush(&mut para, &mut blocks);
    blocks
}

/// Right-to-left when the message has letters and every letter is from an RTL script (Arabic, Hebrew, Syriac, Thaana, N'Ko).
pub fn is_rtl(text: &str) -> bool {
    let mut letters = 0;
    for c in text.chars().filter(|c| c.is_alphabetic()) {
        if !matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF) {
            return false;
        }
        letters += 1;
    }
    letters > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(s: &str) -> Vec<(String, String)> {
        parse_inline(s)
            .into_iter()
            .map(|p| {
                let mut f = String::new();
                for (on, c) in [(p.bold, 'b'), (p.italic, 'i'), (p.strike, 's'), (p.code, 'c'), (p.spoiler, 'x')] {
                    if on {
                        f.push(c);
                    }
                }
                if let Some(l) = p.link {
                    f.push_str(&format!("@{l}"));
                }
                (p.text, f)
            })
            .collect()
    }

    #[test]
    fn cases_match_the_shared_fixture() {
        let cases: serde_json::Value = serde_json::from_str(include_str!("../../docs/markdown-cases.json")).unwrap();
        for c in cases["inline"].as_array().unwrap() {
            let want: Vec<(String, String)> = c["out"].as_array().unwrap().iter().map(|p| (p[0].as_str().unwrap().into(), p[1].as_str().unwrap().into())).collect();
            assert_eq!(flat(c["in"].as_str().unwrap()), want, "{}", c["in"]);
        }
        for c in cases["rtl"].as_array().unwrap() {
            assert_eq!(is_rtl(c["in"].as_str().unwrap()), c["out"].as_bool().unwrap(), "{}", c["in"]);
        }
    }

    #[test]
    fn blocks() {
        let b = parse("> q1\n> q2\nafter\n```\nlet a = **1**\n```");
        assert_eq!(b.iter().map(|b| b.kind).collect::<Vec<_>>(), vec![BlockKind::Quote, BlockKind::Para, BlockKind::Pre]);
        assert_eq!(b[0].spans[0].text, "q1\nq2");
        assert_eq!(b[2].spans[0].text, "let a = **1**");
    }

    #[test]
    fn terminates_on_pathological_input() {
        let t = std::time::Instant::now();
        parse(&format!("{}{}{}{}", "*".repeat(5000), "`".repeat(5000), "|".repeat(5000), "> ".repeat(2000)));
        assert!(t.elapsed().as_secs() < 2);
    }
}
