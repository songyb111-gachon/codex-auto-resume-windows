//! InstallerProgress.Updating. No elapsed-time estimate.
const MILESTONES: &[(&str, u8, &str)] = &[
    ("Asking github.com which release is newest", 5, "ask"),
    (
        "Asking api.github.com for this repository's list of releases",
        5,
        "ask",
    ),
    (
        "Asking api.github.com for this repository's whole list of releases",
        5,
        "ask",
    ),
    ("Downloading v", 10, "download"),
    ("SHA-256 ", 25, "verify"),
    ("[ok] SHA-256", 25, "verify"),
    ("[ok] Archive contents verified", 30, "verify"),
    ("Installing", 35, "prepare"),
    ("[ok] Found Codex", 40, "prepare"),
    ("Updating program files", 45, "prepare"),
    ("Installing program files", 45, "prepare"),
    ("Stopping the running watcher", 50, "watcher"),
    ("Closing the Dashboard", 53, "dashboard"),
    ("Copying the program files into place", 57, "files"),
    ("[ok] Bundled Python", 65, "plugin"),
    ("[ok] The program files are in place", 65, "plugin"),
    ("Registering the Codex plugin", 68, "plugin"),
    ("Setting up the watcher", 80, "setup"),
    ("Checking the installation", 92, "check"),
];
fn count(line: &str) -> Option<(&str, f64)> {
    let (step, count) = line.strip_prefix("progress: ")?.split_once(' ')?;
    if step.is_empty() || !step.bytes().all(|b| b == b'_' || b.is_ascii_lowercase()) {
        return None;
    }
    let (d, t) = count.split_once('/')?;
    let n = |s: &str| {
        s.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| s.parse::<i32>().ok())
            .flatten()
    };
    let (done, total) = (n(d)?, n(t)?);
    (total > 0 && done <= total).then(|| (step, f64::from(done) / f64::from(total)))
}
#[derive(Default)]
pub(super) struct Progress {
    pub at: f64,
    place: u8,
    step: &'static str,
}
impl Progress {
    pub fn line(&mut self, line: &str) -> bool {
        let line = line.trim();
        if let Some((step, part)) = count(line) {
            if step == self.step {
                let next = MILESTONES
                    .iter()
                    .find(|m| m.1 > self.place)
                    .map_or(100, |m| m.1);
                let at = (f64::from(self.place) + part * f64::from(next - self.place)) / 100.;
                self.at = self.at.max(at.min(0.99));
            }
            return true;
        }
        if let Some(&(_, at, step)) = MILESTONES.iter().find(|m| line.starts_with(m.0))
            && at > self.place
        {
            self.place = at;
            self.step = step;
            self.at = self.at.max(f64::from(at) / 100.);
        }
        false
    }
}
