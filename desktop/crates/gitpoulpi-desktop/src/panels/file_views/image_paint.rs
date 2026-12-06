//! Painting the image view: one pane (caption, the picture in its viewport over a checkerboard, the pointer
//! handling: drag, wheel, Ctrl+wheel zoom).

use crate::util::grab::Grab as _;
use crate::zoom::zpx;
use gitpoulpi_app::image_view::viewport::{Size, View, ZOOM_STEP};
use gitpoulpi_i18n::msg::image_view as iv;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    canvas, div, fill, img, point, px, size, AnyElement, Bounds, Context, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, SharedString,
    Styled as _,
};

use super::image::{place, ImagePanel, Side, CHECKER, KEY_PAN};
use crate::theme::Skin;

fn checker(skin: &Skin) -> (Hsla, Hsla) {
    let dark = skin.bg.l < 0.5;
    if dark {
        (
            gpui_kit::hsla(0.0, 0.0, 0.22, 1.0),
            gpui_kit::hsla(0.0, 0.0, 0.3, 1.0),
        )
    } else {
        (
            gpui_kit::hsla(0.0, 0.0, 0.82, 1.0),
            gpui_kit::hsla(0.0, 0.0, 0.94, 1.0),
        )
    }
}

impl ImagePanel {
    /// One pane: the caption, then the picture in its viewport.
    pub(super) fn pane(&self, i: usize, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let caption = {
            let side = self.spec.sides()[i];
            let place = side.map(place).unwrap_or_default();
            let name = match (i, side) {
                (_, None) if i == 0 => iv::NEW_FILE.get().to_string(),
                (_, None) => iv::DELETED_FILE.get().to_string(),
                (0, _) => iv::BEFORE.get().to_string(),
                _ if self.is_diff() => iv::AFTER.get().to_string(),
                _ => String::new(),
            };
            if place.is_empty() {
                name
            } else {
                iv::caption(name, place)
            }
        };
        let bounds = self.bounds[i].clone();
        let me = cx.weak_entity();
        let body: AnyElement = match &self.sides[i] {
            Side::Loading => centered(skin, iv::decoding(self.spec.path.display()), false),
            Side::Empty => centered(skin, String::new(), false),
            Side::Card(text) => centered(skin, text.clone(), true),
            Side::Ready(pic) => {
                let b = bounds.get();
                let pane = Size::new(
                    b.size.width.as_f32().max(1.0),
                    b.size.height.as_f32().max(1.0),
                );
                let img_size = Size::px(pic.info.width, pic.info.height);
                let reference = self
                    .pic(self.reference())
                    .map(|p| Size::px(p.info.width, p.info.height));
                let view: View = match reference {
                    Some(r) if self.synced() && i != self.reference() => {
                        self.viewport.view_synced(img_size, r, pane, false)
                    }
                    _ => self.viewport.view(img_size, pane, false),
                };
                let (left, top) = (
                    view.dst.0 - view.src.0 * view.scale,
                    view.dst.1 - view.src.1 * view.scale,
                );
                let (c1, c2) = checker(skin);
                let dst = view.dst;
                div()
                    .size_full()
                    .relative()
                    .child(
                        canvas(
                            |_, _, _| (),
                            move |b, _, window, _| {
                                let (x0, y0) =
                                    (b.origin.x.as_f32() + dst.0, b.origin.y.as_f32() + dst.1);
                                let (cols, rows) = (
                                    (dst.2 / CHECKER).ceil() as i32,
                                    (dst.3 / CHECKER).ceil() as i32,
                                );
                                for r in 0..rows {
                                    for c in 0..cols {
                                        let w = (dst.2 - c as f32 * CHECKER).min(CHECKER);
                                        let h = (dst.3 - r as f32 * CHECKER).min(CHECKER);
                                        window.paint_quad(fill(
                                            Bounds::new(
                                                point(
                                                    px(x0 + c as f32 * CHECKER),
                                                    px(y0 + r as f32 * CHECKER),
                                                ),
                                                size(px(w), px(h)),
                                            ),
                                            if (r + c) % 2 == 0 { c1 } else { c2 },
                                        ));
                                    }
                                }
                            },
                        )
                        .absolute()
                        .size_full(),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(left))
                            .top(px(top))
                            .w(px(pic.info.width as f32 * view.scale))
                            .h(px(pic.info.height as f32 * view.scale))
                            .child(img(pic.image.clone()).size_full()),
                    )
                    .into_any_element()
            }
        };
        let (down, drag, up, wheel) = (me.clone(), me.clone(), me.clone(), me.clone());
        v_flex()
            .id(("image-pane", i))
            .flex_1()
            .min_w_0()
            .h_full()
            .child(
                div()
                    .flex_none()
                    .px(zpx(8.0))
                    .h(zpx(22.0))
                    .flex()
                    .items_center()
                    .text_xs()
                    .text_color(skin.muted)
                    .child(SharedString::from(caption)),
            )
            .child(
                div()
                    .id(("image-view", i))
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .grab_hover()
                    .child(crate::util::grab::carrying(
                        "image-view",
                        self.last_drag.is_some(),
                    ))
                    .child(
                        canvas(
                            {
                                let (bounds, me) = (bounds.clone(), me.clone());
                                move |b, _, cx| {
                                    let old = bounds.get();
                                    bounds.set(b);
                                    if old.size != b.size {
                                        let me = me.clone();
                                        cx.defer(move |cx| {
                                            let _ = me.update(cx, |_, cx| cx.notify());
                                        });
                                    }
                                }
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .size_full(),
                    )
                    .child(body)
                    .on_mouse_down(MouseButton::Left, move |ev, window, cx| {
                        let at = ev.position;
                        let _ = down.update(cx, |p, cx| {
                            p.last_drag = Some(at);
                            p.focus.focus(window, cx);
                            cx.notify();
                        });
                    })
                    .on_mouse_move(move |ev, _, cx| {
                        if !ev.dragging() {
                            return;
                        }
                        let at = ev.position;
                        let _ = drag.update(cx, |p, cx| {
                            if let Some(last) = p.last_drag.replace(at) {
                                p.pan((last.x - at.x).as_f32(), (last.y - at.y).as_f32(), cx);
                            }
                        });
                    })
                    .on_mouse_up(MouseButton::Left, {
                        let up = up.clone();
                        move |_, _, cx| {
                            let _ = up.update(cx, |p, cx| {
                                p.last_drag = None;
                                cx.notify();
                            });
                        }
                    })
                    // Let go outside the picture: the pan (and its closed hand) ends too.
                    .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                        let _ = up.update(cx, |p, cx| {
                            if p.last_drag.take().is_some() {
                                cx.notify();
                            }
                        });
                    })
                    .on_scroll(move |ev, _, cx| {
                        let delta = ev.delta.pixel_delta(px(KEY_PAN / 3.0));
                        let (zoom, shift) = (ev.modifiers.control, ev.modifiers.shift);
                        let at = ev.position;
                        let _ = wheel.update(cx, |p, cx| {
                            if zoom {
                                let b = p.bounds[i].get();
                                let anchor =
                                    ((at.x - b.origin.x).as_f32(), (at.y - b.origin.y).as_f32());
                                let f = if delta.y.as_f32() > 0.0 {
                                    ZOOM_STEP
                                } else {
                                    1.0 / ZOOM_STEP
                                };
                                p.zoom(f, Some(anchor), cx);
                            } else if shift {
                                p.pan(-delta.y.as_f32(), 0.0, cx);
                            } else {
                                p.pan(-delta.x.as_f32(), -delta.y.as_f32(), cx);
                            }
                        });
                    }),
            )
            .into_any_element()
    }
}

pub(super) fn centered(skin: &Skin, text: String, wrap: bool) -> AnyElement {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .p(zpx(12.0))
        .text_color(skin.muted)
        .when(wrap, |d| d.text_center())
        .child(SharedString::from(text))
        .into_any_element()
}
