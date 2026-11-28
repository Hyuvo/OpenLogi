//! App-wide main-wheel profiles shared by Settings and the Pointer panel.

use gpui::{
    App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Subscription, Window,
    prelude::FluentBuilder as _,
};
use gpui_kit::component::{
    Selectable as _, button::ButtonVariants as _, h_flex, slider::SliderState, v_flex,
};
use openlogi_core::config::VerticalScrollSensitivity;

use super::{AppCatalogPicker, ProfileIconCache, scroll_profile_scope_bar};
use crate::state::{AppState, StateEvent, StateEvents};
use crate::ui::commit_slider::{CommitSlider, SliderRange};
use crate::ui::components::{Toggle, control_button, toggle_row};
use crate::ui::slider_row::sensitivity_row;
use crate::ui::theme::{self, Typography as _};

/// Each window owns a view and its transient controls; the selected profile and
/// all persisted values belong to the shared AppState.
pub(crate) struct WheelProfileEditor {
    icons: ProfileIconCache,
    catalog: Entity<AppCatalogPicker>,
    _catalog_obs: Subscription,
    _state_obs: Subscription,
}

impl WheelProfileEditor {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let icons = ProfileIconCache::default();
        let catalog = cx.new(|cx| AppCatalogPicker::new(icons.clone(), window, cx));
        Self::with_catalog(icons, catalog, cx)
    }

    pub(crate) fn with_catalog(
        icons: ProfileIconCache,
        catalog: Entity<AppCatalogPicker>,
        cx: &mut Context<Self>,
    ) -> Self {
        let catalog_obs = cx.observe(&catalog, |_, _, cx| cx.notify());
        let state_obs = cx.subscribe(&AppState::global(cx), |_, _, event, cx| {
            if matches!(
                event,
                StateEvent::SettingsChanged
                    | StateEvent::ForegroundChanged
                    | StateEvent::LanguageChanged
            ) {
                cx.notify();
            }
        });
        Self {
            icons,
            catalog,
            _catalog_obs: catalog_obs,
            _state_obs: state_obs,
        }
    }
}

impl Render for WheelProfileEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let slider = profile_slider(window, cx);
        v_flex()
            .w_full()
            .min_w_0()
            .debug_selector(|| "main-wheel-profile-editor".into())
            .gap_3()
            .children(scroll_profile_scope_bar(&self.icons, &self.catalog, cx))
            .child(smooth_scrolling_row(cx))
            .child(vertical_sensitivity_row(&slider, cx))
    }
}

/// A new scope or an unmounted Pointer/Settings editor drops its previous drag
/// subscription. Releasing in an old scope also checks selection before saving.
fn profile_slider(window: &mut Window, cx: &mut App) -> Entity<SliderState> {
    let state = AppState::try_read(cx);
    let selected = state.and_then(AppState::editing_scroll_app);
    let value = state.map_or(
        VerticalScrollSensitivity::DEFAULT,
        AppState::editing_vertical_scroll_sensitivity,
    );
    let key = selected.map_or_else(
        || "main-wheel-default".to_owned(),
        |app| format!("main-wheel-app:{app}"),
    );
    let selected = selected.map(str::to_owned);
    let slider = window.use_keyed_state(key, cx, |_, cx| {
        CommitSlider::new(
            SliderRange::new(
                VerticalScrollSensitivity::MIN,
                VerticalScrollSensitivity::MAX,
            ),
            value,
            cx,
            move |_, sensitivity, cx| {
                apply_to_profile(selected.as_deref(), cx, |state| {
                    state.commit_editing_vertical_scroll_sensitivity(sensitivity)
                });
            },
        )
    });
    slider.update(cx, |slider, cx| {
        slider.sync(value, window, cx);
        slider.slider().clone()
    })
}

fn smooth_scrolling_row(cx: &App) -> gpui::Div {
    let pal = theme::palette(cx);
    let state = AppState::try_read(cx);
    let app = state.filter(|state| state.editing_scroll_app().is_some());
    let selected = state
        .and_then(AppState::editing_scroll_app)
        .map(str::to_owned);
    let overridden = app.is_some_and(AppState::editing_smooth_scroll_overridden);
    let title = tr!("pointer.smooth_scrolling");
    v_flex()
        .gap_1()
        .child(toggle_row(
            "smooth-scroll-profile-setting",
            pal,
            title.clone(),
            if app.is_some() {
                inheritance_description(overridden)
            } else {
                tr!("pointer.smooth_scrolling_profiles_description")
            },
            Toggle::new("smooth-scroll-profile-toggle")
                .selected(state.is_some_and(AppState::editing_smooth_scroll))
                .on_change(move |enabled, _, cx| {
                    apply_to_profile(selected.as_deref(), cx, |state| {
                        state.commit_editing_smooth_scroll(*enabled)
                    });
                }),
        ))
        .when(app.is_some(), |row| {
            row.child(inheritance_action(
                "smooth-scroll-profile-inheritance",
                &title,
                overridden,
                cx,
                move |state| {
                    if overridden {
                        state.reset_editing_smooth_scroll()
                    } else {
                        state.commit_editing_smooth_scroll(state.editing_smooth_scroll())
                    }
                },
            ))
        })
        .child(
            gpui::div()
                .text_caption()
                .text_color(pal.text_muted)
                .child(tr!("pointer.smooth_scrolling_hardware_description")),
        )
}

fn vertical_sensitivity_row(slider: &Entity<SliderState>, cx: &App) -> gpui::Div {
    let pal = theme::palette(cx);
    let app = AppState::try_read(cx).filter(|state| state.editing_scroll_app().is_some());
    let title = tr!("pointer.vertical_scroll_sensitivity");
    v_flex()
        .gap_1()
        .child(sensitivity_row(
            title.clone(),
            tr!("pointer.vertical_scroll_sensitivity_description"),
            slider,
            VerticalScrollSensitivity::MAX,
            (VerticalScrollSensitivity::DEFAULT, "1×".into()),
            cx,
        ))
        .when_some(app, |row, state| {
            let overridden = state.editing_vertical_scroll_sensitivity_overridden();
            row.child(
                gpui::div()
                    .text_caption()
                    .text_color(pal.text_muted)
                    .child(inheritance_description(overridden)),
            )
            .child(inheritance_action(
                "vertical-scroll-profile-inheritance",
                &title,
                overridden,
                cx,
                move |state| {
                    if overridden {
                        state.reset_editing_vertical_scroll_sensitivity()
                    } else {
                        state.commit_editing_vertical_scroll_sensitivity(
                            state.editing_vertical_scroll_sensitivity(),
                        )
                    }
                },
            ))
        })
}

fn inheritance_description(overridden: bool) -> SharedString {
    if overridden {
        tr!("pointer.smooth_scrolling_override_description")
    } else {
        tr!("pointer.smooth_scrolling_inherited_description")
    }
}

fn inheritance_action(
    id: &'static str,
    setting: &str,
    overridden: bool,
    cx: &App,
    apply: impl Fn(&mut AppState) -> StateEvents + 'static,
) -> gpui::Div {
    let selected = AppState::try_read(cx)
        .and_then(AppState::editing_scroll_app)
        .map(str::to_owned);
    let label = if overridden {
        tr!("profiles.restore_inherited_setting")
    } else {
        tr!("profiles.use_current_value_for_app")
    };
    h_flex().child(
        control_button(id)
            .ghost()
            .accessibility_label(format!("{setting} — {label}"))
            .label(label)
            .debug_selector(move || id.into())
            .on_click(move |_, _, cx| apply_to_profile(selected.as_deref(), cx, &apply)),
    )
}

/// The other window can select a different app before this control releases.
fn apply_to_profile(
    app: Option<&str>,
    cx: &mut App,
    edit: impl FnOnce(&mut AppState) -> StateEvents,
) {
    if AppState::try_read(cx).is_some_and(|state| state.editing_scroll_app() == app) {
        AppState::apply(cx, edit);
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::OnceCell, rc::Rc};

    use gpui::TestAppContext;
    use gpui_kit::component::slider::SliderEvent;
    use openlogi_core::config::Config;

    use super::*;
    use crate::app::tests::click_control;
    use crate::services::assets::AssetResolver;
    use crate::state::Sources;

    #[gpui::test]
    fn a_late_slider_release_cannot_overwrite_the_new_profile(cx: &mut TestAppContext) {
        let old = Rc::new(OnceCell::new());
        let _observer = cx.update(|cx| {
            gpui_kit::init(cx);
            theme::register_builtin_themes(cx);
            let (commands, _) = tokio::sync::mpsc::unbounded_channel();
            let mut config = Config::ephemeral();
            let _ = config.set_app_vertical_scroll_sensitivity(
                "com.netease.nshm",
                VerticalScrollSensitivity::try_new(22).unwrap(),
            );
            let resolver = AssetResolver::new();
            let sources = Sources::in_memory(config, &resolver, commands);
            AppState::set_global(cx.new(|_| AppState::new(sources)), cx);
            // Retain the original owner so its release subscription stays live
            // even after switching profiles unmounts the old control.
            let old = old.clone();
            cx.observe_new::<CommitSlider<VerticalScrollSensitivity>>(move |_, _, cx| {
                old.get_or_init(|| cx.entity());
            })
        });
        let (_, visual) = cx.add_window_view(WheelProfileEditor::new);
        visual.update(|window, cx| window.draw(cx).clear(cx));
        let old = old.get().unwrap();
        let slider = old.read_with(visual, |old, _| old.slider().clone());
        slider.update(visual, |_, cx| cx.emit(SliderEvent::Change(81.0.into())));

        click_control(visual, "scroll-profile:app:com.netease.nshm");
        slider.update(visual, |_, cx| cx.emit(SliderEvent::Release(81.0.into())));
        visual.run_until_parked();
        visual.update(|_, cx| {
            assert_eq!(
                old.read(cx).seated().into_inner(),
                81,
                "the late release arrived"
            );
            let state = AppState::try_read(cx).unwrap();
            assert_eq!(state.editing_scroll_app(), Some("com.netease.nshm"));
            assert_eq!(state.editing_vertical_scroll_sensitivity().into_inner(), 22);
            assert_eq!(
                state.app_settings().vertical_scroll_sensitivity,
                VerticalScrollSensitivity::DEFAULT
            );
        });
    }
}
