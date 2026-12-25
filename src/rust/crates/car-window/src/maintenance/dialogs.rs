use crate::{
    display::Words,
    page::{Ask, Effect, Key},
    prompts,
};
use car_ui::{
    controls::button::Weight,
    dialog::{self, Dialog, Prompt},
};

pub(super) fn tell(w: &Words<'_>, body: String, out: &mut Vec<Effect>) {
    out.push(prompts::say(w.locale, "maintenance-notice", body, None))
}
pub(super) fn question(w: &Words<'_>, tag: Key, body: String) -> Effect {
    let (affirm, away, weight, start_on_cancel) = match tag {
        "stop" => (
            "action.stop_watcher",
            "action.cancel",
            Weight::Primary,
            true,
        ),
        "preview" => (
            "action.install_prerelease",
            "action.not_now",
            Weight::Plain,
            true,
        ),
        "notes" => ("installer.update", "action.not_now", Weight::Primary, false),
        "install-wait" => ("", "", Weight::Plain, false),
        _ => {
            return prompts::say(
                w.locale,
                tag,
                body,
                Some(&w.s(if tag == "repair" {
                    "action.repair"
                } else {
                    "action.install"
                })),
            );
        }
    };
    let (close, accept, cancel) = (w.s("action.close"), w.s(affirm), w.s(away));
    Effect::Ask(
        tag,
        Ask::Dialog(Box::new(move |setter, m, room, skin| {
            let answer = if tag == "install-wait" {
                dialog::Answer::Wait
            } else {
                dialog::Answer::Question {
                    accept: &accept,
                    cancel: &cancel,
                    weight,
                    start_on_cancel,
                }
            };
            Dialog::build(
                Prompt {
                    title: "Codex Auto Resume",
                    close: &close,
                    body: &body,
                    answer,
                },
                setter,
                m,
                room.flow,
                skin,
            )
        })),
    )
}
pub(crate) fn refused(w: &Words<'_>, out: &mut Vec<Effect>) -> bool {
    let Some(family) = w.data.stuck.as_deref() else {
        return false;
    };
    tell(
        w,
        w.field(
            "diag.inside_app",
            "app",
            car_platform::kernel::app_name(Some(family)),
        ),
        out,
    );
    true
}
