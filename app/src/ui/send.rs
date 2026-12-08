//! "Send to computer" through AirLink (docs/airlink-contract.md): to the computer chosen in the settings, else straight to the one computer online, a sheet to
//! pick when there are several, AirLink's own choice when none is online (it says why if it can't).

use crate::Res;
use crate::platform::bridge;
use gallery_index::MediaItem;
use gallery_index::airlink::{AirLinkStatus, SendTarget, send_target, send_target_to};
use kompoz::prelude::*;
use std::rc::Rc;

/// Whether the button shows: AirLink is there with a paired computer.
pub fn can_send(status: &Option<AirLinkStatus>) -> bool {
    status.as_ref().is_some_and(|s| send_target(s) != SendTarget::Hidden)
}

/// What the button does; `pick` opens the sheet.
pub fn send(status: &Option<AirLinkStatus>, items: &[MediaItem], pick: &dyn Fn()) {
    let Some(s) = status else { return };
    match send_target_to(s, crate::settings::get().computer.as_deref()) {
        SendTarget::Hidden => {}
        SendTarget::Direct(id) => bridge().send_to_computer(items, Some(&id)),
        SendTarget::Fallback => bridge().send_to_computer(items, None),
        SendTarget::Pick => pick(),
    }
}

#[kompozable]
pub fn ComputerSheet(status: AirLinkStatus, items: Vec<MediaItem>, on_done: Rc<dyn Fn()>) {
    let dismiss = on_done.clone();
    ModalBottomSheet(
        on_dismiss_request = move || dismiss(),
        content = move || {
            Column(
                modifier = Modifier.fill_max_width().padding_sides(start = 24.dp(), end = 24.dp(), bottom = 32.dp()),
                content = || {
                    Text(string_resource(Res::string::choose_computer()), style = MaterialTheme::typography().title_medium);
                    for c in status.computers.clone() {
                        let (items, done, id) = (items.clone(), on_done.clone(), c.id.clone());
                        let offline = string_resource(Res::string::computer_offline());
                        ListItem(
                            headline_content = { let n = c.name.clone(); move || Text(n.clone()) },
                            supporting_content = if c.online { None } else { Some(Rc::new(move || Text(offline.clone())) as Rc<dyn Fn()>) },
                            leading_content = Some(Rc::new(|| VectorIcon(Icons::Filled::Computer(), None)) as Rc<dyn Fn()>),
                            modifier = Modifier.clickable(on_click = move || {
                                bridge().send_to_computer(&items, Some(&id));
                                done();
                            }),
                        );
                    }
                },
            );
        },
    );
}
