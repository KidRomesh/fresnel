//! A tiny editor for KDE config files. It changes only the lines it is asked
//! to and leaves every other byte alone (comments, order, odd keys).
use anyhow::{Context, Result};
use std::fs;
use std::io::Write;
use std::path::Path;

#[derive(Clone, Debug, Default)]
pub struct Ini {
    lines: Vec<String>,
}

fn header(line: &str) -> Option<&str> {
    let t = line.trim();
    (t.starts_with('[') && t.ends_with(']')).then_some(t)
}

fn key_of(line: &str) -> Option<&str> {
    let t = line.trim_start();
    if t.starts_with('#') || t.starts_with('[') {
        return None;
    }
    t.split_once('=').map(|(k, _)| k.trim())
}

impl Ini {
    pub fn parse(text: &str) -> Self {
        Ini {
            lines: text.lines().map(str::to_owned).collect(),
        }
    }

    pub fn load(path: &Path) -> Result<Self> {
        match fs::read_to_string(path) {
            Ok(t) => Ok(Self::parse(&t)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
        }
    }

    pub fn text(&self) -> String {
        let mut s = self.lines.join("\n");
        if !s.is_empty() {
            s.push('\n');
        }
        s
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        write_atomic(path, self.text().as_bytes())
    }

    /// Line range of a group's body. `group` includes brackets: `[A][B]`.
    fn body(&self, group: &str) -> Option<(usize, usize)> {
        let start = self.lines.iter().position(|l| header(l) == Some(group))? + 1;
        let end = self.lines[start..]
            .iter()
            .position(|l| header(l).is_some())
            .map_or(self.lines.len(), |i| start + i);
        Some((start, end))
    }

    pub fn groups(&self) -> Vec<String> {
        self.lines
            .iter()
            .filter_map(|l| header(l))
            .map(str::to_owned)
            .collect()
    }

    pub fn get(&self, group: &str, key: &str) -> Option<String> {
        let (s, e) = self.body(group)?;
        self.lines[s..e]
            .iter()
            .find(|l| key_of(l) == Some(key))
            .and_then(|l| l.split_once('='))
            .map(|(_, v)| v.to_owned())
    }

    pub fn set(&mut self, group: &str, key: &str, value: &str) {
        let line = format!("{key}={value}");
        let Some((s, e)) = self.body(group) else {
            if self.lines.last().is_some_and(|l| !l.trim().is_empty()) {
                self.lines.push(String::new());
            }
            self.lines.push(group.to_owned());
            self.lines.push(line);
            return;
        };
        if let Some(i) = (s..e).find(|&i| key_of(&self.lines[i]) == Some(key)) {
            self.lines[i] = line;
            return;
        }
        let mut at = e;
        while at > s && self.lines[at - 1].trim().is_empty() {
            at -= 1;
        }
        self.lines.insert(at, line);
    }

    pub fn unset(&mut self, group: &str, key: &str) {
        if let Some((s, e)) = self.body(group)
            && let Some(i) = (s..e).find(|&i| key_of(&self.lines[i]) == Some(key))
        {
            self.lines.remove(i);
        }
    }

    /// Non-empty body lines of a group, or None if the group does not exist.
    pub fn group_lines(&self, group: &str) -> Option<Vec<String>> {
        let (s, e) = self.body(group)?;
        Some(
            self.lines[s..e]
                .iter()
                .filter(|l| !l.trim().is_empty())
                .cloned()
                .collect(),
        )
    }

    /// Replace a whole group (None removes it).
    pub fn put_group(&mut self, group: &str, body: Option<&[String]>) {
        match (self.body(group), body) {
            (Some((s, e)), Some(b)) => {
                let mut new = b.to_vec();
                if e < self.lines.len() {
                    new.push(String::new());
                }
                self.lines.splice(s..e, new);
            }
            (Some((s, e)), None) => {
                self.lines.drain(s - 1..e);
                while self.lines.last().is_some_and(|l| l.trim().is_empty()) {
                    self.lines.pop();
                }
            }
            (None, Some(b)) => {
                if self.lines.last().is_some_and(|l| !l.trim().is_empty()) {
                    self.lines.push(String::new());
                }
                self.lines.push(group.to_owned());
                self.lines.extend(b.iter().cloned());
            }
            (None, None) => {}
        }
    }
}

/// Write to a temp file, then rename, so a crash never leaves half a config.
/// Follows symlinks (dotfile setups) and keeps the file's permissions.
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    let real = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let dir = real.parent().context("path has no parent")?;
    fs::create_dir_all(dir)?;
    let name = real
        .file_name()
        .context("path has no file name")?
        .to_string_lossy();
    let tmp = dir.join(format!(".{name}.fresnel-{}", std::process::id()));
    let mut f = fs::File::create(&tmp).with_context(|| format!("writing {}", tmp.display()))?;
    f.write_all(data)?;
    f.sync_all()?;
    if let Ok(m) = fs::metadata(&real) {
        fs::set_permissions(&tmp, m.permissions())?;
    }
    fs::rename(&tmp, &real).with_context(|| format!("replacing {}", real.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    const T: &str = "# hi\n[A]\nx=1\ny[$i]=2\n\n[A][B]\nx=9\n\n[C]\nz=3\n";

    #[test]
    fn untouched_text_survives() {
        assert_eq!(Ini::parse(T).text(), T);
    }
    #[test]
    fn nested_groups_are_separate() {
        let mut i = Ini::parse(T);
        i.set("[A]", "x", "5");
        assert_eq!(i.get("[A][B]", "x").as_deref(), Some("9"));
        assert_eq!(i.get("[A]", "x").as_deref(), Some("5"));
    }
    #[test]
    fn set_then_unset_is_identity() {
        let mut i = Ini::parse(T);
        i.set("[A]", "new", "v");
        i.unset("[A]", "new");
        assert_eq!(i.text(), T);
    }
    #[test]
    fn group_replace_and_back() {
        let mut i = Ini::parse(T);
        let old = i.group_lines("[A][B]").unwrap();
        i.put_group("[A][B]", Some(&["q=1".into(), "r=2".into()]));
        i.put_group("[A][B]", Some(&old));
        assert_eq!(i.text(), T);
    }
}
