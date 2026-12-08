//! The Adjust tab: the tools in a row, one slider for the chosen one (its drag shown live, one undo step).

use crate::Res;
use gallery_edit::{History, Tool};
use kompoz::prelude::*;
use crate::ui::slider::ValueSlider;

pub(crate) fn icon(t: Tool) -> ImageVector {
    match t {
        Tool::Exposure => Icons::Filled::Exposure(),
        Tool::Contrast => Icons::Filled::Contrast(),
        Tool::Highlights => Icons::Filled::WbSunny(),
        Tool::Shadows => Icons::Filled::Gradient(),
        Tool::Temperature => Icons::Filled::Thermostat(),
        Tool::Tint => Icons::Filled::InvertColors(),
        Tool::Saturation => Icons::Filled::Opacity(),
        Tool::Sharpness => Icons::Filled::Details(),
        Tool::Vignette => Icons::Filled::Vignette(),
    }
}

pub(crate) fn label(t: Tool) -> StringResource {
    match t {
        Tool::Exposure => Res::string::tool_exposure(),
        Tool::Contrast => Res::string::tool_contrast(),
        Tool::Highlights => Res::string::tool_highlights(),
        Tool::Shadows => Res::string::tool_shadows(),
        Tool::Temperature => Res::string::tool_temperature(),
        Tool::Tint => Res::string::tool_tint(),
        Tool::Saturation => Res::string::tool_saturation(),
        Tool::Sharpness => Res::string::tool_sharpness(),
        Tool::Vignette => Res::string::tool_vignette(),
    }
}

#[kompozable]
pub fn AdjustTools(history: MutableState<History>) {
    let tool = remember(|| mutable_state_of(Tool::Exposure));
    let value = history.get().shown().adjust.get(tool.get());
    Column(
        modifier = Modifier.fill_max_width().padding_hv(16.dp(), 8.dp()),
        content = move || {
            let (h1, h2, t) = (history.clone(), history.clone(), tool.get());
            Row(
                modifier = Modifier.fill_max_width(),
                vertical_alignment = Alignment::CenterVertically,
                content = move || {
                    Text(string_resource(label(t)), color = Color::White, modifier = Modifier.weight(1.0));
                    Text(format!("{:+.0}", value * 100.0), color = Color::White);
                },
            );
            ValueSlider(
                value,
                on_value_change = move |v| {
                    let mut h = h1.get();
                    let mut s = h.shown().clone();
                    s.adjust = s.adjust.with(t, v);
                    h.set_live(s);
                    h1.set(h);
                },
                value_range = -1.0..=1.0,
                on_value_change_finished = Some(std::rc::Rc::new(move || {
                    let mut h = h2.get();
                    h.commit_live();
                    h2.set(h);
                })),
            );
            let (tool, history) = (tool.clone(), history.clone());
            super::tiles::TileRow(std::rc::Rc::new(move |this: &mut LazyListScope| {
                for x in Tool::ALL {
                    let (tool, history) = (tool.clone(), history.clone());
                    this.item(content = move || {
                        let changed = history.get().shown().adjust.get(x) != 0.0;
                        let t = tool.clone();
                        super::tiles::ToolTile(
                            icon(x),
                            string_resource(label(x)),
                            Color::White,
                            std::rc::Rc::new(move || t.set(x)),
                            selected = tool.get() == x,
                            marked = changed,
                        );
                    });
                }
            }));
        },
    );
}
