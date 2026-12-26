//! Root GPUI dual-workspace shell for RT-PN.

use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::Sizable as _;
use gpui_kit::*;
use rt_pn_core::{EngineHealth, probe_all_engines};

use crate::ptpn_sim_view::{PtpnSimView, SendReportEvent};
use crate::theme;
use crate::triage_view::{BridgeElfEvent, TriageView};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActiveWorkspace {
    TextTriage,
    PtpnSimulator,
}

pub struct RtPnApp {
    active: ActiveWorkspace,
    zh: bool,
    engines: Vec<EngineHealth>,
    triage: Entity<TriageView>,
    ptpn: Entity<PtpnSimView>,
    _subs: Vec<Subscription>,
}

impl RtPnApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let zh = true;
        let triage = cx.new(|cx| TriageView::new(zh, window, cx));
        let ptpn = cx.new(|cx| PtpnSimView::new(zh, cx));

        let sub_report = cx.subscribe(&ptpn, |this, _, ev: &SendReportEvent, cx| {
            this.triage.update(cx, |view, cx| {
                view.load_document(ev.title.clone(), None, ev.text.clone(), cx);
            });
            this.active = ActiveWorkspace::TextTriage;
            cx.notify();
        });

        let sub_bridge = cx.subscribe(&triage, |this, _, ev: &BridgeElfEvent, cx| {
            this.ptpn.update(cx, |view, cx| {
                view.load_bridged_elf_candidates(ev.candidates.clone(), cx);
            });
            this.active = ActiveWorkspace::PtpnSimulator;
            cx.notify();
        });

        // Probe engine health off the UI thread so window startup is instant.
        cx.spawn(async move |this, cx| {
            let list = cx
                .background_spawn(async move { probe_all_engines() })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.engines = list;
                cx.notify();
            });
        })
        .detach();

        Self {
            active: ActiveWorkspace::TextTriage,
            zh,
            engines: Vec::new(),
            triage,
            ptpn,
            _subs: vec![sub_report, sub_bridge],
        }
    }

    fn toggle_lang(&mut self, cx: &mut Context<Self>) {
        self.zh = !self.zh;
        let zh = self.zh;
        self.triage.update(cx, |v, cx| {
            v.zh = zh;
            cx.notify();
        });
        self.ptpn.update(cx, |v, cx| {
            v.zh = zh;
            cx.notify();
        });
        cx.notify();
    }
}

impl Render for RtPnApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let zh = self.zh;

        let mut engine_pills = div().flex().items_center().gap_2();
        for eng in &self.engines {
            let ok = eng.source != "missing";
            let ver = eng.version.as_deref().unwrap_or(if ok { "ok" } else { "missing" });
            engine_pills = engine_pills.child(
                div()
                    .px_2()
                    .py_0p5()
                    .rounded_sm()
                    .border_1()
                    .border_color(if ok {
                        theme::border_strong()
                    } else {
                        theme::accent_red()
                    })
                    .bg(theme::bg_elevated())
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .text_xs()
                    .child(
                        div()
                            .w(px(6.0))
                            .h(px(6.0))
                            .rounded_full()
                            .bg(if ok {
                                theme::accent_green()
                            } else {
                                theme::accent_red()
                            }),
                    )
                    .child(
                        div()
                            .text_color(theme::text_secondary())
                            .child(format!("{} ({})", eng.name, ver)),
                    ),
            );
        }

        let header = div()
            .h(px(44.0))
            .px_3()
            .bg(rgb(0x090d13))
            .border_b_1()
            .border_color(theme::border_strong())
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(
                                div()
                                    .px_1p5()
                                    .py_0p5()
                                    .rounded_sm()
                                    .bg(theme::tint_cyan())
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme::accent_cyan())
                                    .child("RT-PN"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme::text_muted())
                                    .child("GPUI Native"),
                            ),
                    )
                    .child(
                        Button::new("tab-triage")
                            .small()
                            .with_variant(if self.active == ActiveWorkspace::TextTriage {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Ghost
                            })
                            .label(if zh {
                                "① 万行 TXT 分类审查 (ELF / 报告)"
                            } else {
                                "1. High-Speed Text Triage (ELF / Reports)"
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.active = ActiveWorkspace::TextTriage;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("tab-ptpn")
                            .small()
                            .with_variant(if self.active == ActiveWorkspace::PtpnSimulator {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Ghost
                            })
                            .label(if zh {
                                "② P-TPN 交互式模拟执行与调度验证"
                            } else {
                                "2. P-TPN Interactive Simulator"
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.active = ActiveWorkspace::PtpnSimulator;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(engine_pills)
                    .child(
                        Button::new("lang-toggle")
                            .xsmall()
                            .ghost()
                            .label(if zh { "中文 / EN" } else { "EN / 中文" })
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_lang(cx))),
                    ),
            );

        let body = match self.active {
            ActiveWorkspace::TextTriage => self.triage.clone().into_any_element(),
            ActiveWorkspace::PtpnSimulator => self.ptpn.clone().into_any_element(),
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::bg_canvas())
            .text_color(theme::text_primary())
            .child(header)
            .child(div().flex_1().overflow_hidden().child(body))
    }
}
