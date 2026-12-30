//! How one transcript differs from another: every line that is not the same, and of a line only the part that is not.

/// "" for the same transcript. Nothing that differs is left out: with the first one at hand the second can be told whole.
pub fn between(usual: &str, other: &str, it: Option<String>) -> String {
    let (one, two): (Vec<_>, Vec<_>) = (usual.lines().collect(), other.lines().collect());
    let shared = shared(&one, &two);
    let (mut i, mut j, mut told) = (0, 0, String::new());
    while i < one.len() || j < two.len() {
        if i < one.len() && j < two.len() && one[i] == two[j] {
            (i, j) = (i + 1, j + 1);
            continue;
        }
        let (from, start) = (i, j);
        while i < one.len() || j < two.len() {
            if i < one.len() && j < two.len() && one[i] == two[j] {
                break;
            }
            if j == two.len() || (i < one.len() && shared[i + 1][j] >= shared[i][j + 1]) {
                i += 1;
            } else {
                j += 1;
            }
        }
        // Where the changed lines begin, and how many of the usual ones they stand for.
        told += &format!("@{from} {}\n", i - from);
        for (at, line) in two[start..j].iter().enumerate() {
            if i - from == j - start {
                told += &part(one[from + at], line, it.as_deref());
            } else {
                told += line.trim_start();
            }
            told.push('\n');
        }
    }
    told
}

/// How many lines the rest of both have in common, from every pair of lines on.
fn shared(one: &[&str], two: &[&str]) -> Vec<Vec<usize>> {
    let mut found = vec![vec![0; two.len() + 1]; one.len() + 1];
    for i in (0..one.len()).rev() {
        for j in (0..two.len()).rev() {
            found[i][j] = if one[i] == two[j] {
                found[i + 1][j + 1] + 1
            } else {
                found[i + 1][j].max(found[i][j + 1])
            };
        }
    }
    found
}

fn part(one: &str, two: &str, it: Option<&str>) -> String {
    let (a, b): (Vec<char>, Vec<char>) = (one.chars().collect(), two.chars().collect());
    let least = a.len().min(b.len());
    let mut head = (0..least).take_while(|&at| a[at] == b[at]).count();
    while head > 0 && !" ,([{=".contains(a[head - 1]) {
        head -= 1;
    }
    let mut tail = (1..=least - head)
        .take_while(|&at| a[a.len() - at] == b[b.len() - at])
        .count();
    while tail > 0 && !" ,)]}".contains(a[a.len() - tail]) {
        tail -= 1;
    }
    let text = |chars: &[char]| chars.iter().collect::<String>();
    let is = text(&b[head..b.len() - tail]);
    let is = if it == Some(is.as_str()) { "<it>" } else { &is };
    format!(
        "{}<{}> {is}",
        text(&b[head.saturating_sub(24)..head]).trim_start(),
        text(&a[head..a.len() - tail]),
    )
}

#[test]
fn a_change_is_told_by_the_part_that_differs() {
    let usual = "done\n    get(KEY)\n    log(1, 2)\n    end";
    let told = |other: &str| between(usual, other, Some("null".into()));
    assert_eq!(told(usual), "");
    let other = "done\n    get(KEY)\n    log(null, 2)\n    end";
    assert_eq!(told(other), "@2 1\nlog(<1> <it>\n");
    assert_eq!(told("done\n    end"), "@1 2\n");
    let more = "raised\n    get(KEY)\n    log(1, 2)\n    more\n    end";
    assert_eq!(told(more), "@0 1\n<done> raised\n@3 0\nmore\n");
}
