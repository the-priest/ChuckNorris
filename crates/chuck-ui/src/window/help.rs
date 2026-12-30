//! Every command and every key, in a window of its own: the conversation is
//! for what you say to each other.

use super::*;

/// (what it's called, what it does or how it's said, the command, what goes into the box)
type Row = (&'static str, &'static str, &'static str, &'static str);

const COMMANDS: &[(&str, &[Row])] = &[
    ("This computer and your devices", &[
        ("Check it", "What's wrong and what's fine. It changes nothing", "/check", "/check"),
        ("Fix it", "Say what's wrong, or leave that to the last check", "/fix", "/fix "),
        ("Connect one", "A phone by cable, a PC over the network", "/devices", "/devices"),
    ]),
    ("The job", &[
        ("Plan it first", "It looks at everything and says how it would do it. Nothing is changed until you say yes: /plan add a login. The map below the message box does the same", "/plan", "/plan "),
        ("Stop", "So does saying “stop”, the button, or Esc. What was done stays, and it can carry on", "/stop", "/stop"),
        ("Carry on", "A job that paused goes on exactly where it stopped. Add what you like", "/continue", "/continue "),
        ("What changed", "Every change the last job made", "/diff", "/diff"),
        ("Put it back", "The project as it was before the last job", "/undo", "/undo"),
    ]),
    ("Later, by itself", &[
        ("Remind me", "“in 20m: the oven”, “to call Mum friday at 15:00”, “on the 1st of every month: rent”", "/remind", "/remind in 20m: "),
        ("Do a job", "“every day at 8: sort my Downloads”", "/job", "/job every day at 8: "),
        ("Keep an eye on something", "“every 2h: is the site up?”, “when a service fails: why?”, “when disk / is above 90%: what grew?” It only looks, and tells you", "/daemon", "/daemon every 2h: "),
    ]),
    ("This conversation", &[
        ("Start a new one", "This one stays in the list on the left", "/clear", "/clear"),
        ("Go on in a second one", "It begins with all of this, and this one stays as it is. From an earlier answer: right-click it", "/branch", "/branch"),
        ("Give it a name", "Or right-click it in the list", "/rename", "/rename "),
        ("Save it as a file", "As Markdown, in the folder you're in", "/export", "/export"),
        ("What it cost", "This window, today and this month", "/cost", "/cost"),
    ]),
    ("Chuck", &[
        ("Which AI thinks", "Or say its name at once: /model deepseek-v4.1", "/model", "/model"),
        ("How hard it thinks", "Auto, off, low, medium, high or max: /effort max", "/effort", "/effort"),
        ("His personality", "Views of his own when you ask for them, or none: /personality conservative, /personality off", "/personality", "/personality"),
        ("Your key", "The service Chuck thinks with", "/connect", "/connect"),
        ("Skills: how-tos it reads", "Start one yourself: / and its name, then what it's about, like /debugging the login test fails", "/skills", "/skills"),
        ("What it may do without asking", "Or say it at once: /access full, /access ask, /access look", "/access", "/access"),
        ("Where it works", "Or say it at once: /folder ~/code/shop", "/folder", "/folder"),
        ("Does everything it needs work?", "", "/doctor", "/doctor"),
        ("Is the AI any good at this?", "It does twelve small jobs, and each is checked. Costs a few cents", "/bench", "/bench"),
        ("What keeps getting in its way", "", "/snags", "/snags"),
        ("Get the newest version", "A row on the left says when there is one", "/update", "/update"),
    ]),
];

const KEYS: &[(&str, &[&str])] = &[
    ("Find anything", &["Ctrl+K"]),
    ("A new conversation", &["Ctrl+N"]),
    ("Find a conversation", &["Ctrl+F"]),
    ("The conversation above, or below", &["Alt+↑", "Alt+↓"]),
    ("Plan first, or do things at once", &["Alt+P"]),
    ("Write down what you say", &["Ctrl+M"]),
    ("A hands-free talk", &["Ctrl+T"]),
    ("Send, or start a new line", &["Enter", "Shift+Enter"]),
    ("What you said last, once more", &["↑"]),
    ("Name a file or a folder of where you work", &["@"]),
    ("Paste a picture or a file", &["Ctrl+V"]),
    ("Bigger text, smaller, as it was", &["Ctrl +", "Ctrl −", "Ctrl 0"]),
    ("Stop everything", &["Esc"]),
    ("Hide or show the left side, the right side", &["F9", "Shift+F9"]),
    ("Settings, this list", &["Ctrl+,", "F1"]),
    ("Close Chuck", &["Ctrl+Q"]),
];

/// (command, what it does), for the list that comes up while one is typed.
pub(super) fn commands() -> impl Iterator<Item = (String, String)> {
    COMMANDS.iter().flat_map(|g| g.1).map(|(name, what, cmd, _)| (cmd.to_string(), format!("{name}. {what}").trim_end_matches(". ").to_string()))
}

fn cap(text: &str, class: &str) -> gtk::Label {
    let l = label(text, &[class]);
    l.set_wrap(false);
    l.set_valign(gtk::Align::Center);
    l
}

pub(super) fn help(shared: &Shared) {
    let page = adw::PreferencesPage::new();
    let window = adw::Dialog::builder().title("Commands and keys").content_width(620).content_height(680).build();
    page.add(&adw::PreferencesGroup::builder().description("Just say what you want. These are only shortcuts: click one to use it.").build());
    for (title, rows) in COMMANDS {
        let group = adw::PreferencesGroup::builder().title(*title).build();
        for (name, what, cmd, typed) in *rows {
            let row = adw::ActionRow::builder().title(md::escape(name)).subtitle(md::escape(what)).activatable(true).build();
            row.add_suffix(&cap(cmd, "cmd"));
            let (sh, w) = (shared.clone(), window.clone());
            row.connect_activated(move |_| {
                w.close();
                type_in(&sh, typed);
            });
            group.add(&row);
        }
        page.add(&group);
    }
    let group = adw::PreferencesGroup::builder().title("Keys").build();
    for (name, keys) in KEYS {
        let row = adw::ActionRow::builder().title(*name).build();
        for k in *keys {
            row.add_suffix(&cap(&crate::keys(k), "key"));
        }
        group.add(&row);
    }
    page.add(&group);
    let view = adw::ToolbarView::new();
    let head = crate::head();
    head.add_css_class("set-head");
    view.add_top_bar(&head);
    view.set_content(Some(&page));
    window.set_child(Some(&view));
    // (a dialog that may get narrow says how narrow)
    window.set_width_request(360);
    window.set_height_request(300);
    let on = shared.borrow().ui.window.clone();
    window.present(Some(&on));
}

/// Words for the box you type in, with the cursor after them. (What was
/// written there comes back with Ctrl+Z.)
pub(super) fn type_in(shared: &Shared, text: &str) {
    let input = shared.borrow().ui.input.clone();
    let buf = input.buffer();
    buf.begin_user_action();
    buf.delete(&mut buf.start_iter(), &mut buf.end_iter());
    buf.insert(&mut buf.start_iter(), text);
    buf.end_user_action();
    buf.place_cursor(&buf.end_iter());
    input.grab_focus();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_command_is_one() {
        let src = include_str!("slash.rs");
        for (_, _, cmd, typed) in COMMANDS.iter().flat_map(|g| g.1) {
            assert!(typed.starts_with(cmd) && (src.contains(&format!("\"{cmd}\"")) || *cmd == "/continue"), "{cmd}");
        }
    }
}
