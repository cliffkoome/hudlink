//! The GPUI window: live preview of the display, slot editor, metric picker, device and rate.
//!
//! Plain GPUI elements only: buttons, pickers and steppers, no text inputs. Labels come
//! from the metric picked for a slot; `config.toml` can still be hand-edited for custom labels.

use crate::config::Config;
use crate::engine::Engine;
use gpui::{
    div, prelude::*, px, rgb, ClickEvent, Context, Div, ElementId, FontWeight, IntoElement, Rgba, SharedString,
    Stateful, Window,
};
use hudlink_link::LinkStatus;
use hudlink_sources::layout::{Layout, SlotBinding};
use hudlink_sources::{Metric, Snapshot};
use std::time::Duration;

// Palette, matching the firmware.
const BG: u32 = 0x0B0E14;
const PANEL: u32 = 0x131821;
const RAISED: u32 = 0x1B2230;
const GRID: u32 = 0x262D3A;
const DIM: u32 = 0x8A93A6;
const TEXT: u32 = 0xE8ECF2;
const OK: u32 = 0x3DDC84;
const WARN: u32 = 0xFFB020;
const CRIT: u32 = 0xFF4D4F;
const ACCENT: u32 = 0x4FC3F7;
const STALE: u32 = 0x5A6170;

pub struct HudApp {
    engine: Engine,
    config: Config,
    snapshot: Snapshot,
    status: LinkStatus,
    selected: usize,
    /// Recent hero (slot 0) values for the preview sparkline.
    history: std::collections::VecDeque<f32>,
}

const HISTORY: usize = 72;

impl HudApp {
    pub fn new(engine: Engine, config: Config, cx: &mut Context<Self>) -> Self {
        // Refresh from the engine's watch channels. 4 Hz matches the default send rate.
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_millis(250)).await;
            let alive = this.update(cx, |app, cx| {
                app.snapshot = app.engine.snapshot.borrow().clone();
                app.status = app.engine.status();
                let hero = app.config.layout.slots[0].as_ref().map(|b| b.resolve(&app.snapshot)).unwrap_or(f32::NAN);
                if app.history.len() == HISTORY {
                    app.history.pop_front();
                }
                app.history.push_back(hero);
                cx.notify();
            });
            if alive.is_err() {
                break;
            }
        })
        .detach();
        Self {
            engine,
            config,
            snapshot: Snapshot::default(),
            status: LinkStatus::Idle,
            selected: 0,
            history: std::collections::VecDeque::with_capacity(HISTORY),
        }
    }

    fn commit_layout(&mut self) {
        self.engine.set_layout(&self.config.layout);
        self.config.save();
    }

    fn binding_mut(&mut self) -> Option<&mut SlotBinding> {
        self.config.layout.slots.get_mut(self.selected).and_then(|s| s.as_mut())
    }

    fn bind_metric(&mut self, m: &Metric) {
        let default = Layout::default().slots[self.selected].clone();
        let slot = &mut self.config.layout.slots[self.selected];
        let base = slot.clone().or(default).unwrap_or(SlotBinding {
            metric: None,
            role: None,
            label: String::new(),
            unit: String::new(),
            decimals: 0,
            min: 0.0,
            max: 100.0,
            warn: None,
            crit: None,
        });
        let same_unit = base.unit == m.unit;
        *slot = Some(SlotBinding {
            metric: Some(m.id.clone()),
            role: None,
            label: short_label(&m.label),
            unit: m.unit.chars().take(6).collect(),
            // Keep the scale/thresholds if the unit matches, otherwise guess from the value.
            decimals: if same_unit {
                base.decimals
            } else if m.value.abs() < 10.0 {
                1
            } else {
                0
            },
            min: if same_unit { base.min } else { 0.0 },
            max: if same_unit { base.max } else { guess_max(m.value) },
            warn: if same_unit { base.warn } else { None },
            crit: if same_unit { base.crit } else { None },
        });
        self.commit_layout();
    }
}

fn short_label(label: &str) -> String {
    // "GPU temperature" -> "GPU temp", then hard-truncate to the protocol limit.
    let l = label.replace("temperature", "temp").replace("usage", "load").replace("Framerate", "FPS");
    l.chars().take(12).collect()
}

fn guess_max(v: f32) -> f32 {
    if !v.is_finite() || v <= 0.0 {
        return 100.0;
    }
    let mag = 10f32.powf((v * 1.5).log10().ceil());
    (mag / 2.0).max(v * 1.2).ceil()
}

fn level_color(b: &SlotBinding, v: f32, stale: bool) -> u32 {
    if stale || v.is_nan() {
        return STALE;
    }
    match (b.warn, b.crit) {
        (Some(w), Some(c)) if w <= c => {
            if v >= c {
                CRIT
            } else if v >= w {
                WARN
            } else {
                OK
            }
        }
        (Some(w), Some(c)) => {
            if v <= c {
                CRIT
            } else if v <= w {
                WARN
            } else {
                OK
            }
        }
        _ => ACCENT,
    }
}

fn fmt(b: &SlotBinding, v: f32) -> String {
    if v.is_finite() {
        format!("{:.*}", b.decimals as usize, v)
    } else {
        "--".into()
    }
}

fn c(hex: u32) -> Rgba {
    rgb(hex)
}

fn button(id: impl Into<ElementId>, label: impl Into<SharedString>, active: bool) -> Stateful<Div> {
    div()
        .id(id)
        .px_2()
        .py_1()
        .rounded_md()
        .text_sm()
        .cursor_pointer()
        .bg(c(if active { ACCENT } else { RAISED }))
        .text_color(c(if active { BG } else { TEXT }))
        .hover(|s| s.opacity(0.85))
        .child(label.into())
}

fn card(title: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .rounded_lg()
        .bg(c(PANEL))
        .child(div().text_xs().text_color(c(DIM)).font_weight(FontWeight::BOLD).child(title))
}

impl HudApp {
    fn render_header(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let (text, color): (String, u32) = match &self.status {
            LinkStatus::Idle => ("Paused".into(), STALE),
            LinkStatus::NoAdapter(e) => (format!("No Bluetooth: {e}"), CRIT),
            LinkStatus::Scanning => ("Searching for display...".into(), WARN),
            LinkStatus::Connecting { name, .. } => (format!("Connecting to {name}..."), WARN),
            LinkStatus::Connected { name, id, info } => (format!("Connected: {name} ({id}) {info}"), OK),
            LinkStatus::Retrying { reason, in_secs } => (format!("{reason}; retrying in {in_secs}s"), CRIT),
        };
        let enabled = self.config.enabled;
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .px_4()
            .py_2()
            .bg(c(PANEL))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(div().text_lg().font_weight(FontWeight::BOLD).text_color(c(TEXT)).child("HUDLink"))
                    .child(div().size(px(8.)).rounded_full().bg(c(color)))
                    .min_w_0()
                    .child(div().text_sm().text_color(c(DIM)).truncate().child(text)),
            )
            .child(button("enable", if enabled { "Streaming" } else { "Paused" }, enabled).on_click(cx.listener(
                |this, _: &ClickEvent, _, cx| {
                    this.config.enabled = !this.config.enabled;
                    this.engine.set_enabled(this.config.enabled);
                    this.config.save();
                    cx.notify();
                },
            )))
    }

    /// 1:1 copy of the device layout (320x240) with live values. Click a slot to edit it.
    fn render_preview(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let stale = !matches!(self.status, LinkStatus::Connected { .. });
        let layout = &self.config.layout;
        let value = |i: usize| layout.slots[i].as_ref().map(|b| b.resolve(&self.snapshot)).unwrap_or(f32::NAN);
        let sel = self.selected;
        let outline = |d: Stateful<Div>, i: usize| {
            d.border_1().border_color(if sel == i { c(ACCENT) } else { c(BG) }).cursor_pointer()
        };
        let select = |i: usize| {
            cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| {
                this.selected = i;
                cx.notify();
            })
        };

        let hero = {
            let main = layout.slots[0].as_ref();
            let sub = layout.slots[1].as_ref();
            let v0 = value(0);
            let v1 = value(1);
            outline(div().id("slot-0"), 0)
                .w(px(160.))
                .h(px(96.))
                .p_2()
                .flex()
                .flex_col()
                .justify_between()
                .on_click(select(0))
                .child(div().text_xs().text_color(c(DIM)).child(main.map(|b| b.label.clone()).unwrap_or_default()))
                .child(
                    div()
                        .text_3xl()
                        .font_weight(FontWeight::BOLD)
                        .text_color(c(main.map(|b| level_color(b, v0, stale)).unwrap_or(STALE)))
                        .child(main.map(|b| fmt(b, v0)).unwrap_or_default()),
                )
                .child(
                    div()
                        .id("slot-1")
                        .text_xs()
                        .cursor_pointer()
                        .text_color(if sel == 1 { c(ACCENT) } else { c(DIM) })
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.selected = 1;
                            cx.stop_propagation();
                            cx.notify();
                        }))
                        .child(
                            sub.map(|b| format!("{}  {} {}", b.label, fmt(b, v1), b.unit))
                                .unwrap_or("+ sub value".into()),
                        ),
                )
        };

        // Sparkline of slot 0 as thin bars, scaled like the device (min..max of the slot).
        let link_box = {
            let (min, max) = layout.slots[0].as_ref().map(|b| (b.min, b.max)).unwrap_or((0.0, 100.0));
            let color = c(if stale { STALE } else { ACCENT });
            let bars = self.history.iter().map(move |&v| {
                let f = if v.is_finite() && max > min { ((v - min) / (max - min)).clamp(0.0, 1.0) } else { 0.0 };
                div().w(px(2.)).h(px(66. * f)).bg(color)
            });
            div()
                .w(px(160.))
                .h(px(96.))
                .p_2()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .text_xs()
                        .text_color(c(DIM))
                        .child(format!("{} Hz", self.config.rate_hz)),
                )
                .child(
                    div()
                        .h(px(66.))
                        .border_1()
                        .border_color(c(GRID))
                        .flex()
                        .items_end()
                        .justify_end()
                        .overflow_hidden()
                        .children(bars),
                )
        };

        let tile = |i: usize| {
            let b = layout.slots[i].as_ref();
            let v = value(i);
            let col = b.map(|b| level_color(b, v, stale)).unwrap_or(STALE);
            let frac = b
                .filter(|b| b.max > b.min && v.is_finite())
                .map(|b| ((v - b.min) / (b.max - b.min)).clamp(0.0, 1.0))
                .unwrap_or(0.0);
            outline(div().id(("slot", i)), i)
                .w(px(80.))
                .h(px(72.))
                .p_1()
                .bg(c(PANEL))
                .flex()
                .flex_col()
                .justify_between()
                .on_click(select(i))
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .text_xs()
                        .text_color(c(DIM))
                        .child(b.map(|b| b.label.clone()).unwrap_or("+".into()))
                        .child(b.map(|b| b.unit.clone()).unwrap_or_default()),
                )
                .child(
                    div()
                        .flex()
                        .justify_center()
                        .text_lg()
                        .font_weight(FontWeight::BOLD)
                        .text_color(if stale { c(STALE) } else { c(TEXT) })
                        .child(b.map(|b| fmt(b, v)).unwrap_or_default()),
                )
                .child(
                    div()
                        .h(px(4.))
                        .rounded_full()
                        .bg(c(GRID))
                        .child(div().h_full().rounded_full().w(px(70. * frac)).bg(c(col))),
                )
        };

        div()
            .w(px(322.))
            .h(px(242.))
            .border_1()
            .border_color(c(GRID))
            .bg(c(BG))
            .flex()
            .flex_col()
            .child(div().flex().child(hero).child(link_box))
            .child(div().flex().children((2..6).map(tile)))
            .child(div().flex().children((6..10).map(tile)))
    }

    fn render_slot_editor(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let i = self.selected;
        let mut card = card("SLOT").child(div().text_sm().text_color(c(TEXT)).child(match i {
            0 => "Slot 0: hero value (also drives the sparkline)".to_string(),
            1 => "Slot 1: hero sub-value".to_string(),
            n => format!("Slot {n}: tile {}", n - 1),
        }));
        let actions = div()
            .flex()
            .gap_2()
            .child(button("reset", "Default", false).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.config.layout.slots[i] = Layout::default().slots[i].clone();
                this.commit_layout();
                cx.notify();
            })))
            .child(button("hide", "Hide", false).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.config.layout.slots[i] = None;
                this.commit_layout();
                cx.notify();
            })));

        let Some(b) = self.config.layout.slots[i].clone() else {
            return card
                .child(div().text_sm().text_color(c(DIM)).child("Hidden. Pick a metric on the right to show it."))
                .child(actions);
        };

        let source = match (&b.metric, b.role) {
            (Some(id), _) => id.clone(),
            (None, Some(r)) => format!("auto: {r:?} (from whichever source provides it)"),
            _ => "unbound".into(),
        };
        card = card.child(div().text_xs().text_color(c(DIM)).child(format!("{} [{}]  <-  {source}", b.label, b.unit)));

        let step = ((b.max - b.min) / 50.0).max(1.0).round();
        let stepper = |name: &'static str, val: Option<f32>, get: fn(&mut SlotBinding) -> &mut Option<f32>| {
            let row =
                div().flex().items_center().gap_2().child(div().w(px(44.)).text_sm().text_color(c(DIM)).child(name));
            match val {
                None => row.child(button(SharedString::from(format!("{name}-on")), "off", false).on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if let Some(b) = this.binding_mut() {
                            let frac = if name == "warn" { 0.75 } else { 0.9 };
                            *get(b) = Some((b.min + (b.max - b.min) * frac).round());
                        }
                        this.commit_layout();
                        cx.notify();
                    }),
                )),
                Some(v) => row
                    .child(button(SharedString::from(format!("{name}-dn")), "-", false).on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            if let Some(b) = this.binding_mut() {
                                *get(b) = get(b).map(|x| x - step);
                            }
                            this.commit_layout();
                            cx.notify();
                        },
                    )))
                    .child(div().w(px(56.)).text_sm().text_color(c(TEXT)).child(format!("{v}")))
                    .child(button(SharedString::from(format!("{name}-up")), "+", false).on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            if let Some(b) = this.binding_mut() {
                                *get(b) = get(b).map(|x| x + step);
                            }
                            this.commit_layout();
                            cx.notify();
                        },
                    )))
                    .child(button(SharedString::from(format!("{name}-off")), "clear", false).on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            if let Some(b) = this.binding_mut() {
                                *get(b) = None;
                            }
                            this.commit_layout();
                            cx.notify();
                        },
                    ))),
            }
        };

        let max_row = div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().w(px(44.)).text_sm().text_color(c(DIM)).child("max"))
            .child(button("max-dn", "-", false).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                if let Some(b) = this.binding_mut() {
                    b.max = (b.max - step * 5.0).max(b.min + 1.0);
                }
                this.commit_layout();
                cx.notify();
            })))
            .child(div().w(px(56.)).text_sm().text_color(c(TEXT)).child(format!("{}", b.max)))
            .child(button("max-up", "+", false).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                if let Some(b) = this.binding_mut() {
                    b.max += step * 5.0;
                }
                this.commit_layout();
                cx.notify();
            })));

        let decimals = div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().w(px(44.)).text_sm().text_color(c(DIM)).child("dp"))
            .children((0..=2u8).map(|d| {
                button(("dp", d as usize), d.to_string(), b.decimals == d).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        if let Some(b) = this.binding_mut() {
                            b.decimals = d;
                        }
                        this.commit_layout();
                        cx.notify();
                    },
                ))
            }));

        card.child(stepper("warn", b.warn, |b| &mut b.warn))
            .child(stepper("crit", b.crit, |b| &mut b.crit))
            .child(max_row)
            .child(decimals)
            .child(div().text_xs().text_color(c(STALE)).child("warn > crit means lower is worse (e.g. FPS)"))
            .child(actions)
    }

    fn render_metrics(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let bound: Option<String> = self.config.layout.slots[self.selected].as_ref().and_then(|b| b.metric.clone());
        let rows = self.snapshot.metrics.iter().enumerate().map(|(ix, m)| {
            let m2 = m.clone();
            let active = bound.as_deref() == Some(m.id.as_str());
            div()
                .id(("metric", ix))
                .flex()
                .justify_between()
                .gap_2()
                .px_2()
                .py_1()
                .rounded_md()
                .cursor_pointer()
                .when(active, |d| d.bg(c(RAISED)))
                .hover(|s| s.bg(c(RAISED)))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.bind_metric(&m2);
                    cx.notify();
                }))
                .child(div().text_sm().text_color(c(TEXT)).child(m.label.clone()))
                .child(div().text_sm().text_color(c(DIM)).child(if m.value.is_finite() {
                    format!("{:.1} {}", m.value, m.unit)
                } else {
                    format!("-- {}", m.unit)
                }))
        });
        let status = self.snapshot.status.iter().map(|(name, st)| {
            let (txt, col) = match st {
                Ok(n) => (format!("{name}: {n} metrics"), OK),
                Err(e) => (format!("{name}: {e}"), WARN),
            };
            div().text_xs().text_color(c(col)).child(txt)
        });
        card("METRICS (click to put in the selected slot)")
            .flex_1()
            .min_h_0()
            .child(div().id("metric-list").flex().flex_col().flex_1().overflow_y_scroll().children(rows))
            .children(status)
    }

    fn render_device(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let scan = self.engine.scan.lock().unwrap().clone();
        let saved = self.config.device.clone();
        let mut card = card("DISPLAY").child(
            div()
                .flex()
                .gap_2()
                .child(button("scan", if scan.is_none() { "Scanning..." } else { "Scan" }, false).on_click(
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.engine.start_scan();
                        cx.notify();
                    }),
                ))
                .child(button("any", "Any HUDLink", saved.is_none()).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        this.config.device = None;
                        this.engine.set_device(None);
                        this.config.save();
                        cx.notify();
                    },
                ))),
        );
        match scan {
            Some(Ok(found)) => {
                for (ix, f) in found.into_iter().enumerate() {
                    let id = f.id.clone();
                    let active = saved.as_deref() == Some(id.as_str());
                    card = card.child(
                        button(("dev", ix), format!("{}  {}  {} dBm", f.name, f.id, f.rssi.unwrap_or(0)), active)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.config.device = Some(id.clone());
                                this.engine.set_device(Some(id.clone()));
                                this.config.save();
                                cx.notify();
                            })),
                    );
                }
            }
            Some(Err(e)) => card = card.child(div().text_xs().text_color(c(CRIT)).child(e)),
            None => {}
        }
        if let Some(d) = &saved {
            card = card.child(div().text_xs().text_color(c(DIM)).child(format!("Saved: {d}")));
        }
        let rates =
            div().flex().items_center().gap_2().child(div().text_sm().text_color(c(DIM)).child("Rate")).children(
                [1.0f32, 2.0, 4.0, 8.0].into_iter().map(|hz| {
                    button(("rate", hz as usize), format!("{hz} Hz"), self.config.rate_hz == hz).on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            this.config.rate_hz = hz;
                            this.engine.set_rate(hz);
                            this.config.save();
                            cx.notify();
                        },
                    ))
                }),
            );
        card.child(rates)
    }
}

impl Render for HudApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().flex().flex_col().bg(c(BG)).text_color(c(TEXT)).child(self.render_header(cx)).child(
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .gap_3()
                .p_3()
                .child(
                    div()
                        .id("left")
                        .flex()
                        .flex_col()
                        .flex_none()
                        .gap_3()
                        .w(px(360.))
                        .overflow_y_scroll()
                        .child(card("PREVIEW (click a slot)").child(self.render_preview(cx)))
                        .child(self.render_slot_editor(cx)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h_0()
                        .min_w_0()
                        .gap_3()
                        .child(self.render_device(cx))
                        .child(self.render_metrics(cx)),
                ),
        )
    }
}
