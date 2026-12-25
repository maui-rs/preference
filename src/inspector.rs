//! Optional, in-process preference editor. No listener or remote access.
use super::{Map, Options, Preference, Value};
use anyhow::{Result, ensure};
use maui::{Window, div, prelude::*, px, rgb, ui::TextField};

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
enum Kind {
    Bool,
    Int,
    Double,
    #[default]
    String,
    Strings,
}

impl Kind {
    fn parse(self, text: &str) -> Result<Value> {
        Ok(match self {
            Self::Bool => Value::Bool(text.trim().parse()?),
            Self::Int => Value::Int(text.trim().parse()?),
            Self::Double => Value::Double(text.trim().parse()?),
            Self::String => Value::String(text.to_owned()),
            Self::Strings => Value::Strings(serde_json::from_str(text)?),
        })
    }
    fn display(value: &Value) -> (Self, String) {
        match value {
            Value::Bool(v) => (Self::Bool, v.to_string()),
            Value::Int(v) => (Self::Int, v.to_string()),
            Value::Double(v) => (Self::Double, v.to_string()),
            Value::String(v) => (Self::String, v.clone()),
            Value::Strings(v) => (Self::Strings, serde_json::json!(v).to_string()),
        }
    }
}

/// Attach this view only to a developer UI. It can read and change application settings.
pub struct Inspector {
    store: Preference,
    values: Map,
    key: String,
    kind: Kind,
    text: String,
    status: String,
    loaded: bool,
    busy: bool,
    confirm_delete: bool,
}

#[derive(Clone, Copy)]
enum Action {
    Reload,
    Save,
    Delete,
}

impl Inspector {
    pub fn new(store: &Preference) -> Self {
        Self {
            store: store.clone(),
            values: Map::new(),
            key: String::new(),
            kind: Kind::String,
            text: String::new(),
            status: String::new(),
            loaded: false,
            busy: false,
            confirm_delete: false,
        }
    }

    fn run(&mut self, action: Action, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        if matches!(action, Action::Delete) && !self.confirm_delete {
            self.confirm_delete = true;
            cx.notify();
            return;
        }
        self.busy = true;
        self.loaded = true;
        self.confirm_delete = false;
        let store = self.store.clone();
        let key = self.key.clone();
        let kind = self.kind;
        let text = self.text.clone();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result: Result<Map> = async {
                if !matches!(action, Action::Reload) {
                    ensure!(!key.is_empty(), "Enter a key");
                }
                match action {
                    Action::Reload => (),
                    Action::Save => store.set(&key, kind.parse(&text)?).await?,
                    Action::Delete => store.remove(&key).await?,
                }
                store.all().await
            }
            .await;
            let _ = this.update(cx, |view, cx| {
                view.busy = false;
                match result {
                    Ok(values) => {
                        view.values = values;
                        view.status = match view.values.len() {
                            1 => "1 key".to_owned(),
                            n => format!("{n} keys"),
                        };
                        if let Some(item) = view.values.get(&key) {
                            (view.kind, view.text) = Kind::display(item);
                        } else {
                            view.key.clear();
                            view.text.clear();
                        }
                    }
                    Err(error) => view.status = error.to_string(),
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for Inspector {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.loaded {
            self.run(Action::Reload, cx);
        }
        let row = || div().flex().flex_wrap().gap(px(6.));
        let button = |selected: bool| {
            div()
                .px(px(12.))
                .py(px(9.))
                .rounded(px(10.))
                .cursor_pointer()
                .bg(rgb(if selected { 0x2457d7 } else { 0xe6edff }))
                .text_color(rgb(if selected { 0xffffff } else { 0x163f9d }))
        };
        let mut stores = row();
        let options = self.store.opened.borrow().clone();
        for (i, option) in std::iter::once(Options::default())
            .chain(options)
            .enumerate()
        {
            let name = if option.store.is_empty() {
                "Default"
            } else {
                &option.store
            };
            stores = stores.child(
                button(option == self.store.options)
                    .id(("store", i))
                    .child(format!("{} · {name}", i + 1))
                    .on_click(cx.listener(move |view, _, _, cx| {
                        if view.busy {
                            return;
                        }
                        view.store.options = option.clone();
                        view.values.clear();
                        view.key.clear();
                        view.text.clear();
                        view.run(Action::Reload, cx);
                    })),
            );
        }
        let mut form = div().flex().flex_col().gap(px(8.));
        for (id, value, label) in [("key", &self.key, "Key"), ("value", &self.text, "Value")] {
            let owner = cx.entity().downgrade();
            let input = TextField::new(id, value.clone(), move |value, cx| {
                let _ = owner.update(cx, |view, cx| {
                    view.confirm_delete = false;
                    if id == "key" {
                        view.key = value
                    } else {
                        view.text = value
                    }
                    cx.notify();
                });
            })
            .label(label)
            .placeholder(label)
            .disabled(self.busy);
            form = form.child(
                div()
                    .bg(rgb(0xffffff))
                    .h(px(46.))
                    .rounded(px(8.))
                    .p(px(10.))
                    .child(input),
            );
        }
        let mut types = row();
        for (i, kind) in [
            Kind::String,
            Kind::Bool,
            Kind::Int,
            Kind::Double,
            Kind::Strings,
        ]
        .into_iter()
        .enumerate()
        {
            types = types.child(
                button(self.kind == kind)
                    .id(("type", i))
                    .child(format!("{kind:?}"))
                    .on_click(cx.listener(move |view, _, _, cx| {
                        if !view.busy {
                            view.kind = kind;
                            view.confirm_delete = false;
                            cx.notify();
                        }
                    })),
            );
        }
        let mut actions = row();
        let delete = if self.confirm_delete {
            "Confirm delete"
        } else {
            "Delete"
        };
        for (label, action) in [
            ("Save", Action::Save),
            ("Reload", Action::Reload),
            (delete, Action::Delete),
        ] {
            actions = actions.child(
                button(matches!(action, Action::Save))
                    .id(label)
                    .child(label)
                    .on_click(cx.listener(move |view, _, _, cx| view.run(action, cx))),
            );
        }
        let mut rows = div().flex().flex_col();
        for (i, (key, value)) in self.values.iter().enumerate() {
            let key = key.clone();
            let (kind, text) = Kind::display(value);
            rows = rows.child(
                div()
                    .id(("preference", i))
                    .p(px(10.))
                    .bg(rgb(0xffffff))
                    .cursor_pointer()
                    .child(format!("{key}    {kind:?}    {text}"))
                    .on_click(cx.listener(move |view, _, _, cx| {
                        if view.busy {
                            return;
                        }
                        view.key.clone_from(&key);
                        view.kind = kind;
                        view.text.clone_from(&text);
                        view.confirm_delete = false;
                        cx.notify();
                    })),
            );
        }
        div()
            .id("preference-inspector")
            .size_full()
            .overflow_y_scroll()
            .p(px(16.))
            .text_size(px(15.))
            .text_color(rgb(0x18243d))
            .bg(rgb(0xf5f7fc))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(stores)
                    .child(types)
                    .when(self.kind == Kind::Strings, |v| {
                        v.child("Enter a JSON array of strings.")
                    })
                    .child(form)
                    .child(actions)
                    .child(if self.busy {
                        "Working…".to_owned()
                    } else {
                        self.status.clone()
                    })
                    .child(rows),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn typed_edits_and_store_discovery() {
        let store = Preference::memory();
        for _ in 0..2 {
            store
                .open(Options {
                    store: "demo".into(),
                    ..Default::default()
                })
                .unwrap();
        }
        assert_eq!(store.opened.borrow().len(), 1);
        assert!(Preference::memory().opened.borrow().is_empty());
        for value in [
            Value::Int(i64::MAX),
            Value::Bool(false),
            Value::Double(1.5),
            Value::String("false".into()),
            Value::Strings(vec!["a,b".into(), "ok".into()]),
        ] {
            let (kind, text) = Kind::display(&value);
            assert_eq!(kind.parse(&text).unwrap(), value);
        }
        assert!(Kind::Strings.parse("[1]").is_err());
    }
}
