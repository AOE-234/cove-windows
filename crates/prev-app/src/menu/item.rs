//! One menu item, with its label and shortcut.
use super::*;

fn action_of(id: &str) -> Option<Action> {
    ACTIONS
        .iter()
        .find(|(candidate, _)| *candidate == id)
        .map(|(_, action)| *action)
}

/// The item for action `id`, with its label and shortcut, recorded so
/// [`sync_menu_state`] can enable or disable it dynamically.
pub(super) fn item(
    id: &'static str,
    label: String,
    items: &mut HashMap<&'static str, MenuItem>,
) -> MenuItem {
    let key = action_of(id).and_then(accelerator);
    let entry = MenuItem::with_id(id, label, true, key);
    items.insert(id, entry.clone());
    entry
}

/// `title`, with the shortcut in words when a menu cannot show it.
pub(super) fn tool_label(title: String, action: Action) -> String {
    if accelerator(action).is_some() {
        title
    } else {
        shortcuts::hint(title, action)
    }
}

/// Tools ▸ Format: what the Markdown editor's formatting bar offers.
pub(super) fn format_menu(items: &mut HashMap<&'static str, MenuItem>) -> muda::Result<Submenu> {
    let menu = Submenu::new("Format", true);
    for &(action, id) in shortcuts::NAMES {
        if !matches!(action, Action::Format(_)) {
            continue;
        }
        if action == Action::Format(Format::Code) {
            menu.append(&PredefinedMenuItem::separator())?;
        }
        let title = shortcuts::title(action);
        let entry = MenuItem::with_id(id, title, true, accelerator(action));
        menu.append(&entry)?;
        items.insert(id, entry);
    }
    Ok(menu)
}

impl FormatMenus {
    /// While a note is edited Italic can have the Inspector's key, and only
    /// one of the two may show it.
    pub(super) fn show_inspector_key(&self, formatting: bool) -> muda::Result<()> {
        let key = accelerator(Action::Inspector);
        let taken = formatting && key == accelerator(Action::Format(Format::Italic));
        self.inspector.set_accelerator(key.filter(|_| !taken))
    }
}

/// Copy, Paste and Select All: items that send the standard shortcut to the
/// window, so text fields get them too; prev's own, with the shortcut the
/// settings give, when that changed.
pub(super) fn standard(
    id: &'static str,
    label: String,
    system: fn(Option<&str>) -> PredefinedMenuItem,
    standard: Code,
    items: &mut HashMap<&'static str, MenuItem>,
) -> Box<dyn IsMenuItem> {
    let action = action_of(id);
    let unchanged = action
        .and_then(accelerator)
        .is_some_and(|key| key == Accelerator::new(COMMAND, standard));
    if unchanged {
        Box::new(system(Some(&label)))
    } else {
        Box::new(item(id, label, items))
    }
}

/// Next File or Previous File, with the key that steps while nothing is typed.
pub(super) fn stepper(next: bool, items: &mut HashMap<&'static str, MenuItem>) -> MenuItem {
    let (id, label, action) = if next {
        (
            "next-file",
            crate::fl!("folder-next-file"),
            Action::NextFile,
        )
    } else {
        let label = crate::fl!("folder-previous-file");
        ("previous-file", label, Action::PreviousFile)
    };
    item(id, tool_label(label, action), items)
}
