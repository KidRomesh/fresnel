//! Fine-tuning the panels and the tray while they are up. Plasma keeps these
//! settings itself, so they are part of your arrangement like anything else.
use crate::plasma::{bus, evaluate};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

const TRAY: &str = "org.kde.plasma.systemtray";
/// Our own icons go by this and their name.
const OURS: &str = "fresnel:";

/// Every panel but the vitals, as JSON for the app.
pub fn list() -> Result<Value> {
    let said = evaluate(&format!(
        "print(JSON.stringify(panels().filter(p => !p.widgets('{}').length).map(p => ({{ id: p.id, edge: p.location, \
         size: p.height, hide: p.hiding, has: p.widgets().map(w => w.type) }}))));",
        crate::pane::VITALS
    ))?;
    let mut all: Vec<Value> =
        serde_json::from_str(said.trim()).with_context(|| format!("Plasma answered: {said}"))?;
    for p in &mut all {
        p["name"] = name(p).into();
        p.as_object_mut().map(|o| o.remove("has"));
    }
    Ok(json!({ "panels": all, "tray": tray().unwrap_or_default() }))
}

/// What a person would call it.
fn name(p: &Value) -> String {
    let has = |what: &str| {
        p["has"].as_array().is_some_and(|l| {
            l.iter()
                .any(|w| w.as_str().is_some_and(|w| w.ends_with(what)))
        })
    };
    let tasks = has("icontasks") || has("taskmanager");
    match (
        tasks,
        has("systemtray"),
        has("digitalclock") || has("fresnel.clock"),
    ) {
        (true, true, _) => "Taskbar".into(),
        (true, ..) => "Dock".into(),
        (_, true, true) => "Top bar".into(),
        (_, true, _) => "Tray".into(),
        (.., true) => "Clock".into(),
        _ => match p["edge"].as_str() {
            Some("top") => "Your panel, top".into(),
            Some("left") => "Your panel, left".into(),
            Some("right") => "Your panel, right".into(),
            _ => "Your panel, bottom".into(),
        },
    }
}

pub fn set(id: &str, key: &str, value: &str) -> Result<()> {
    let id: u32 = id
        .parse()
        .context("panels go by number, see `fresnel panels`")?;
    let change = match (key, value) {
        ("size", v) => {
            let n = v
                .parse::<u32>()
                .ok()
                .filter(|n| (24..=120).contains(n))
                .context("a panel can be 24 to 120 thick")?;
            format!("height = {n}")
        }
        ("hide", "never") => "hiding = 'none'".into(),
        ("hide", "always") => "hiding = 'autohide'".into(),
        ("hide", "dodge") => "hiding = 'dodgewindows'".into(),
        _ => bail!("Use: fresnel panels NUMBER size 24-120, or hide never|always|dodge"),
    };
    let said = evaluate(&format!(
        "panels().forEach(p => {{ if (p.id == {id}) {{ p.{change}; print('ok'); }} }});"
    ))?;
    if said.trim() != "ok" {
        bail!("there is no panel {id}. {said}");
    }
    Ok(())
}

/// Every icon the tray knows: Plasma's own and those of running apps.
fn tray() -> Result<Vec<Value>> {
    let said = evaluate(&format!(
        "panels().forEach(p => p.widgets('{TRAY}').forEach(w => {{ w.currentConfigGroup = ['General']; \
         print(JSON.stringify(['extraItems', 'hiddenItems'].map(k => String(w.readConfig(k, '')))) + '\\n'); }}));"
    ))?;
    let Some(line) = said.lines().find(|l| l.starts_with('[')) else {
        return Ok(Vec::new());
    };
    let kept: [String; 2] = serde_json::from_str(line)?;
    let [own, hidden] = kept.map(|l| {
        l.split(',')
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>()
    });
    let mut all: Vec<(String, String)> = own.into_iter().map(|id| (plain(&id), id)).collect();
    for (title, id) in running().unwrap_or_default() {
        if !all.iter().any(|a| a.1 == id) {
            all.push((title, id));
        }
    }
    // Tucked away by you, but its app isn't running now: still listed.
    for id in &hidden {
        if !all.iter().any(|a| a.1 == *id) {
            all.push((plain(id), id.clone()));
        }
    }
    let off = off()?;
    if off.is_some() {
        // KDE's bell only draws the pop-ups then.
        all.retain(|a| a.1 != crate::pane::BELL);
    }
    let seven = crate::pane::SEVEN.iter().filter(|_| off.is_some());
    let mut own: Vec<Value> = seven
        .map(|(file, name, _)| {
            let away = off.iter().flatten().any(|o| o == file);
            json!({ "shown": !away, "name": name, "id": format!("{OURS}{file}") })
        })
        .collect();
    all.sort_by_key(|a| a.0.to_lowercase());
    own.extend(
        all.into_iter()
            .map(|(name, id)| json!({ "shown": !hidden.contains(&id), "name": name, "id": id })),
    );
    Ok(own)
}

/// Which of our icons are away. None: ours aren't in any panel.
fn off() -> Result<Option<Vec<String>>> {
    let said = evaluate(&format!(
        "panels().forEach(p => p.widgets('{}').forEach(w => {{ w.currentConfigGroup = ['General']; \
         print('off ' + w.readConfig('off', '') + '\\n'); }}));",
        crate::pane::ICONS
    ))?;
    let line = said.lines().find_map(|l| l.strip_prefix("off "));
    Ok(line.map(|l| {
        let some = l.trim().split(',').filter(|s| !s.is_empty());
        some.map(str::to_owned).collect()
    }))
}

/// Is there a clipboard icon of ours to open?
pub fn clip_shown() -> bool {
    let off = off().ok().flatten();
    off.is_some_and(|o| !o.iter().any(|i| i == "Clipboard"))
}

/// Show an icon in the tray, or tuck it behind the tray's arrow.
pub fn tuck(id: &str, show: bool) -> Result<()> {
    if let Some(own) = id.strip_prefix(OURS) {
        if !crate::pane::SEVEN.iter().any(|s| s.0 == own) {
            bail!("there is no icon of ours called {own}");
        }
        let said = evaluate(&format!(
            "panels().forEach(p => p.widgets('{}').forEach(w => {{ w.currentConfigGroup = ['General']; \
             var off = String(w.readConfig('off', '')).split(',').filter(x => x && x != '{own}'); \
             if (!{show}) off.push('{own}'); w.writeConfig('off', off); print('ok '); }}));",
            crate::pane::ICONS
        ))?;
        if !said.starts_with("ok") {
            bail!("our icons aren't in any panel. {said}");
        }
        return Ok(());
    }
    let said = evaluate(&format!(
        "var id = {}, show = {show}; panels().forEach(p => p.widgets('{TRAY}').forEach(w => {{ \
         w.currentConfigGroup = ['General']; \
         var get = k => String(w.readConfig(k, '')).split(',').filter(x => x && x != id); \
         var hidden = get('hiddenItems'), shown = get('shownItems'); if (!show) hidden.push(id); \
         w.writeConfig('hiddenItems', hidden); w.writeConfig('shownItems', shown); print('ok '); }}));",
        serde_json::to_string(id)?
    ))?;
    if !said.starts_with("ok") {
        bail!("there is no tray to change. {said}");
    }
    Ok(())
}

/// Icons of running apps, by the name the tray files them under.
fn running() -> Result<Vec<(String, String)>> {
    let bus = bus()?;
    let ask = |to: &str, at: &str, group: &str, key: &str| -> Result<zbus::zvariant::OwnedValue> {
        Ok(bus
            .call_method(
                Some(to),
                at,
                Some("org.freedesktop.DBus.Properties"),
                "Get",
                &(group, key),
            )?
            .body()
            .deserialize()?)
    };
    let items = Vec::<String>::try_from(ask(
        "org.kde.StatusNotifierWatcher",
        "/StatusNotifierWatcher",
        "org.kde.StatusNotifierWatcher",
        "RegisteredStatusNotifierItems",
    )?)?;
    Ok(items
        .iter()
        .filter_map(|item| {
            let cut = item.find('/').unwrap_or(item.len());
            let (to, at) = item.split_at(cut);
            let at = if at.is_empty() {
                "/StatusNotifierItem"
            } else {
                at
            };
            let text =
                |key| String::try_from(ask(to, at, "org.kde.StatusNotifierItem", key).ok()?).ok();
            let id = text("Id").filter(|i| !i.is_empty())?;
            // Electron and Chrome apps invent a new name each time; nothing to file.
            if id.starts_with("chrome_status_icon_") || id.starts_with("dropbox-client-") {
                return None;
            }
            let title = text("Title").filter(|t| !t.trim().is_empty());
            Some((title.unwrap_or_else(|| plain(&id)), id))
        })
        .collect())
}

fn plain(id: &str) -> String {
    match id {
        crate::pane::ID => return "Fresnel".into(),
        "org.kde.plasma.networkmanagement" => return "Wi-Fi".into(),
        "org.kde.plasma.volume" => return "Sound".into(),
        "org.kde.plasma.mediacontroller" => return "Now playing".into(),
        "org.kde.plasma.devicenotifier" => return "Disks".into(),
        "org.kde.plasma.keyboardlayout" => return "Keyboard layout".into(),
        "org.kde.plasma.keyboardindicator" => return "Caps Lock".into(),
        "org.kde.plasma.manage-inputmethod" => return "Virtual keyboard".into(),
        "org.kde.plasma.cameraindicator" => return "Camera".into(),
        "org.kde.kscreen" => return "Displays".into(),
        "org.kde.plasma.printmanager" => return "Printers".into(),
        "org.kde.kdeconnect" => return "KDE Connect".into(),
        _ => {}
    }
    let last = id.rsplit('.').next().unwrap_or(id).replace(['-', '_'], " ");
    let mut c = last.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_people_use() {
        let p = |edge: &str, has: &[&str]| name(&json!({ "edge": edge, "has": has }));
        assert_eq!(
            p(
                "bottom",
                &["org.kde.plasma.kickerdash", "org.kde.plasma.icontasks"]
            ),
            "Dock"
        );
        assert_eq!(p("bottom", &["org.kde.plasma.icontasks", TRAY]), "Taskbar");
        assert_eq!(p("top", &["org.kde.plasma.digitalclock"]), "Clock");
        assert_eq!(p("left", &["raaga"]), "Your panel, left");
        assert_eq!(plain("org.kde.plasma.battery"), "Battery");
        assert_eq!(plain("spotify-client"), "Spotify client");
    }
}
