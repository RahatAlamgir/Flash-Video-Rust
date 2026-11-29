//! Only one pop-up at a time. Whatever opens last "claims" the screen; the others notice and close themselves.
//! (Canvas size, Export, the colour picker and the right-click menus.)

use eframe::egui::{Context, Id, Order};

pub const CANVAS: u64 = 1;
pub const EXPORT: u64 = 2;
/// A right-click menu (or anything else that is not one of the windows).
pub const MENU: u64 = 3;

fn key() -> Id {
    Id::NULL.with("exclusive-popup")
}

/// `owner` just opened: every other pop-up should close.
pub fn claim(ctx: &Context, owner: u64) {
    ctx.data_mut(|d| d.insert_temp(key(), owner));
}

/// True when something else opened after `me`, so `me` should close.
pub fn yields(ctx: &Context, me: u64) -> bool {
    let current: u64 = ctx.data(|d| d.get_temp(key())).unwrap_or(0);
    current != 0 && current != me
}

/// A right-click outside every window opens a menu: that counts as a new pop-up.
/// Call once per frame.
pub fn watch_right_click(ctx: &Context) {
    let click = ctx.input(|i| if i.pointer.button_pressed(eframe::egui::PointerButton::Secondary) { i.pointer.interact_pos() } else { None });
    if let Some(pos) = click {
        let on_window = ctx.layer_id_at(pos).is_some_and(|layer| layer.order == Order::Middle);
        if !on_window {
            claim(ctx, MENU);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_one_to_open_wins() {
        let ctx = Context::default();
        assert!(!yields(&ctx, CANVAS), "nobody has claimed yet");
        claim(&ctx, CANVAS);
        assert!(!yields(&ctx, CANVAS));
        assert!(yields(&ctx, EXPORT));
        claim(&ctx, EXPORT);
        assert!(yields(&ctx, CANVAS));
        assert!(!yields(&ctx, EXPORT));
    }
}
