use super::*;
use std::cell::Cell;

#[derive(Clone)]
pub(super) struct Draft {
    url: Entity<InputState>,
    directory: Entity<InputState>,
    name: Entity<InputState>,
}

impl Draft {
    pub(super) fn new(w: &mut Window, cx: &mut Context<Shell>) -> Self {
        let mut input = |placeholder: &'static str| {
            cx.new(|cx| InputState::new(w, cx).placeholder(placeholder))
        };
        Self {
            url: input("https://"),
            directory: input(t::DEFAULT_DIR),
            name: input(t::AUTO_NAME),
        }
    }

    pub(super) fn open(&self, w: &mut Window, cx: &mut App) {
        if w.has_active_dialog(cx) {
            return;
        }
        let fields = self.clone();
        let first = Cell::new(true);
        w.open_dialog(cx, move |dialog, w, cx| {
            if first.replace(false) {
                fields.url.focus_handle(cx).focus(w, cx);
            }
            let url = fields.url.read(cx).value();
            dialog
                .title(t::NEW_TITLE)
                .w(w.rem_size() * 35.)
                .child(
                    v_flex()
                        .gap_4()
                        .child(field(t::URL, &fields.url).when(
                            !url.is_empty() && !has_http_host(&url),
                            |view| {
                                view.child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().danger)
                                        .child(t::INVALID_URL),
                                )
                            },
                        ))
                        .child(field(t::SAVE, &fields.directory))
                        .child(field(t::NAME, &fields.name))
                        .child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(t::DRAFT),
                        ),
                )
                .footer(
                    h_flex()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("close")
                                .outline()
                                .label(t::CLOSE)
                                .on_click(|_, w, cx| w.close_dialog(cx)),
                        )
                        .child(
                            Button::new("start")
                                .primary()
                                .disabled(true)
                                .label(t::START),
                        ),
                )
        });
    }
}

fn field(label: &'static str, input: &Entity<InputState>) -> Div {
    v_flex().gap_1().child(label).child(Input::new(input))
}

// Only an editing hint. The engine parses the URL before any request.
fn has_http_host(value: &str) -> bool {
    let Some((scheme, rest)) = value.trim().split_once("://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    (scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http"))
        && !host.is_empty()
        && !host.starts_with(':')
        && !host.contains('@')
        && !host.contains(char::is_whitespace)
}

#[cfg(test)]
mod tests {
    #[test]
    fn detects_missing_host_and_wrong_scheme() {
        for url in [
            "https://",
            "https:///file",
            "file:///test",
            "http://:80",
            "https://a b",
        ] {
            assert!(!super::has_http_host(url));
        }
        assert!(super::has_http_host("HTTPS://example.org/a b"));
    }
}
