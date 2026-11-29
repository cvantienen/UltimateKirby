//! Always-visible network-only overlay; Minus changes visibility, never transport state.
use imgui_api::bindings::*;
use std::{
    ffi::CString,
    sync::atomic::{AtomicPtr, Ordering},
};

/// Context owned by the separately installed imgui-smash host, not by this plugin.
/// Beginner explanation: the host lends us its drawing canvas through the setup callback.
static HOST_IMGUI_CONTEXT_POINTER: AtomicPtr<u64> = AtomicPtr::new(std::ptr::null_mut());
/// Menu state is owned through a nonblocking lock; drawing never waits for another thread.
static MENU_STATE: std::sync::Mutex<Option<crate::menu::MenuState>> = std::sync::Mutex::new(None);
static SAVE_SENDER: std::sync::Mutex<
    Option<std::sync::mpsc::SyncSender<crate::configuration::TransportConfiguration>>,
> = std::sync::Mutex::new(None);
/// Native full-key controller style: normally a Pro controller.
const NATIVE_FULL_KEY_CONTROLLER_STYLE_MASK: u32 = 0x1;
/// Native handheld style: controls attached to the console.
const NATIVE_HANDHELD_CONTROLLER_STYLE_MASK: u32 = 0x2;
/// Native paired Joy-Con style: both halves acting as one controller.
const NATIVE_PAIRED_JOY_CON_CONTROLLER_STYLE_MASK: u32 = 0x4;
/// Native single-left Joy-Con style: includes the physical Minus button.
const NATIVE_LEFT_JOY_CON_CONTROLLER_STYLE_MASK: u32 = 0x8;
/// Native single-right Joy-Con style: sampled consistently but has no Minus button.
const NATIVE_RIGHT_JOY_CON_CONTROLLER_STYLE_MASK: u32 = 0x10;
/// Nintendo's special HID identifier for the handheld controller.
const NATIVE_HANDHELD_CONTROLLER_IDENTIFIER: u32 = 0x20;
/// Read-only window flags prevent taking input focus or writing ImGui settings files.
const READ_ONLY_OVERLAY_WINDOW_FLAGS: i32 = (ImGuiWindowFlags_NoDecoration
    | ImGuiWindowFlags_NoSavedSettings
    | ImGuiWindowFlags_NoInputs
    | ImGuiWindowFlags_NoFocusOnAppearing
    | ImGuiWindowFlags_NoBringToFrontOnFocus) as i32;

/// Reads supported controller styles without touching fighter objects or controller outputs.
/// Beginner explanation: this checks a physical button, including outside battles.
unsafe fn controller_buttons(selected_player_index: u32) -> u64 {
    for controller_identifier in [
        selected_player_index,
        if selected_player_index == 0 {
            NATIVE_HANDHELD_CONTROLLER_IDENTIFIER
        } else {
            u32::MAX
        },
    ] {
        if controller_identifier == u32::MAX {
            continue;
        }
        let controller_style_flags = nnsdk::nn::hid::GetNpadStyleSet(&controller_identifier).flags;
        let mut native_controller_state = nnsdk::nn::hid::NpadHandheldState::default();
        if controller_style_flags & NATIVE_FULL_KEY_CONTROLLER_STYLE_MASK != 0 {
            nnsdk::nn::hid::GetNpadFullKeyState(
                &mut native_controller_state,
                &controller_identifier,
            );
        } else if controller_style_flags & NATIVE_HANDHELD_CONTROLLER_STYLE_MASK != 0 {
            nnsdk::nn::hid::GetNpadHandheldState(
                &mut native_controller_state,
                &controller_identifier,
            );
        } else if controller_style_flags & NATIVE_PAIRED_JOY_CON_CONTROLLER_STYLE_MASK != 0 {
            nnsdk::nn::hid::GetNpadJoyDualState(
                &mut native_controller_state,
                &controller_identifier,
            );
        } else if controller_style_flags & NATIVE_LEFT_JOY_CON_CONTROLLER_STYLE_MASK != 0 {
            nnsdk::nn::hid::GetNpadJoyLeftState(
                &mut native_controller_state,
                &controller_identifier,
            );
        } else if controller_style_flags & NATIVE_RIGHT_JOY_CON_CONTROLLER_STYLE_MASK != 0 {
            nnsdk::nn::hid::GetNpadJoyRightState(
                &mut native_controller_state,
                &controller_identifier,
            );
        } else {
            continue;
        }
        return native_controller_state.Buttons;
    }
    0
}

/// Saves the host-supplied context rather than importing an optional context getter.
/// Beginner explanation: this follows the compatible setup-callback pattern from Kirby Assist.
unsafe extern "C" fn receive_host_drawing_context(host_context_pointer: *mut u64) {
    HOST_IMGUI_CONTEXT_POINTER.store(host_context_pointer, Ordering::Release);
}

/// Dynamic values are always passed as unformatted text, never as printf format strings.
unsafe fn text(value: &str) {
    if let Ok(value) = CString::new(value) {
        igPushTextWrapPos(0.0);
        igTextUnformatted(value.as_ptr(), std::ptr::null());
        igPopTextWrapPos();
    }
}

/// Builds an RGBA color used only while this menu is drawing.
/// Beginner explanation: each channel is a brightness from zero to one.
fn menu_color(red: f32, green: f32, blue: f32, opacity: f32) -> ImVec4_c {
    ImVec4_c {
        x: red,
        y: green,
        z: blue,
        w: opacity,
    }
}

/// Draws secondary text with a temporary color; restores the shared host style afterward.
unsafe fn colored_text(value: &str, color: ImVec4_c) {
    igPushStyleColor_Vec4(ImGuiCol_Text as _, color);
    text(value);
    igPopStyleColor(1);
}

/// Draws a geometry-based icon, so no external icon font or missing Unicode glyph is needed.
/// Beginner explanation: small colored shapes work with the renderer's existing font.
unsafe fn status_icon(color: ImVec4_c, square: bool) {
    let icon_position = igGetCursorScreenPos();
    let packed_color = igColorConvertFloat4ToU32(color);
    let draw_list = igGetWindowDrawList();
    if square {
        ImDrawList_AddRectFilled(
            draw_list,
            ImVec2_c {
                x: icon_position.x + 3.0,
                y: icon_position.y + 3.0,
            },
            ImVec2_c {
                x: icon_position.x + 15.0,
                y: icon_position.y + 15.0,
            },
            packed_color,
            3.0,
            0,
        );
    } else {
        ImDrawList_AddCircleFilled(
            draw_list,
            ImVec2_c {
                x: icon_position.x + 9.0,
                y: icon_position.y + 9.0,
            },
            5.0,
            packed_color,
            16,
        );
    }
    igDummy(ImVec2_c { x: 20.0, y: 18.0 });
    igSameLine(0.0, 8.0);
}

/// Consistent section headers separate content into calm, readable groups.
unsafe fn section_heading(title: &str, description: &str, accent_color: ImVec4_c) {
    igDummy(ImVec2_c { x: 0.0, y: 8.0 });
    status_icon(accent_color, true);
    colored_text(title, accent_color);
    colored_text(description, menu_color(0.56, 0.59, 0.65, 1.0));
    igDummy(ImVec2_c { x: 0.0, y: 4.0 });
}

/// A framed, read-only value tile; labels and values are visually separated.
unsafe fn value_card(label: &str, value: &str, width: f32, accent_color: ImVec4_c) {
    if let Ok(card_identifier) = CString::new(label) {
        if igBeginChild_Str(
            card_identifier.as_ptr(),
            ImVec2_c { x: width, y: 68.0 },
            ImGuiChildFlags_Borders as _,
            ImGuiWindowFlags_NoScrollbar as _,
        ) {
            colored_text(label, menu_color(0.56, 0.59, 0.65, 1.0));
            colored_text(value, accent_color);
        }
        igEndChild();
    }
}

/// Highlights the controller-selected row and scrolls it into view after navigation.
/// Beginner explanation: even a small saved window can reach every gallery example.
unsafe fn widget_heading(
    selected_row: usize,
    row_index: usize,
    title: &str,
    selection_changed: bool,
    accent_color: ImVec4_c,
) {
    let selected = selected_row == row_index;
    colored_text(
        &format!("{}  {title}", if selected { ">" } else { " " }),
        if selected {
            accent_color
        } else {
            menu_color(0.86, 0.88, 0.92, 1.0)
        },
    );
    if selected && selection_changed {
        igSetScrollHereY(0.15);
    }
}

/// Displays general controls and layout samples, not extra transport demonstrations.
/// Beginner explanation: preview widgets here before using them in your own menu pages.
unsafe fn draw_widget_gallery(
    state: &mut crate::menu::MenuState,
    selection_changed: bool,
    accent_color: ImVec4_c,
) {
    section_heading(
        "COMPONENT GALLERY",
        "D-pad: choose a row / change preview. No gameplay effects.",
        accent_color,
    );
    widget_heading(
        state.selected_row,
        0,
        "Toggle / checkbox",
        selection_changed,
        accent_color,
    );
    igCheckbox(
        b"Enable preview feature\0".as_ptr().cast(),
        &mut state.demo_enabled,
    );
    igSeparator();
    widget_heading(
        state.selected_row,
        1,
        "Slider / progress indicator",
        selection_changed,
        accent_color,
    );
    igSliderFloat(
        b"Intensity\0".as_ptr().cast(),
        &mut state.demo_value,
        0.0,
        1.0,
        b"%.2f\0".as_ptr().cast(),
        0,
    );
    igProgressBar(
        state.demo_value,
        ImVec2_c { x: -1.0, y: 12.0 },
        b"\0".as_ptr().cast(),
    );
    igSeparator();
    widget_heading(
        state.selected_row,
        2,
        "Expandable details",
        selection_changed,
        accent_color,
    );
    text(if state.demo_expanded {
        "[-] Details open"
    } else {
        "[+] Details closed"
    });
    if state.demo_expanded {
        colored_text(
            "Keep related settings in one clearly labeled group.",
            menu_color(0.56, 0.59, 0.65, 1.0),
        );
    }
    igSeparator();
    widget_heading(
        state.selected_row,
        3,
        "Segmented choice",
        selection_changed,
        accent_color,
    );
    for (choice_index, choice_label) in ["Compact", "Balanced", "Spacious"].into_iter().enumerate()
    {
        if choice_index != 0 {
            igSameLine(0.0, 8.0);
        }
        let selected_choice = choice_index == state.demo_choice_index;
        igPushStyleColor_Vec4(
            ImGuiCol_Button as _,
            if selected_choice {
                menu_color(
                    accent_color.x * 0.25,
                    accent_color.y * 0.25,
                    accent_color.z * 0.25,
                    1.0,
                )
            } else {
                menu_color(0.10, 0.11, 0.13, 1.0)
            },
        );
        if let Ok(choice_label) = CString::new(choice_label) {
            igButton(choice_label.as_ptr(), ImVec2_c { x: 100.0, y: 30.0 });
        }
        igPopStyleColor(1);
    }
    igSeparator();
    widget_heading(
        state.selected_row,
        4,
        "Text field / read-only preview",
        selection_changed,
        accent_color,
    );
    igSetNextItemWidth(-1.0);
    igInputText(
        b"##sample-text-field\0".as_ptr().cast(),
        state.demo_textbox_buffer.as_mut_ptr().cast(),
        state.demo_textbox_buffer.len(),
        ImGuiInputTextFlags_ReadOnly as _,
        None,
        std::ptr::null_mut(),
    );
    colored_text(
        "Left/right selects sample text; no keyboard capture.",
        menu_color(0.56, 0.59, 0.65, 1.0),
    );
    igSeparator();
    widget_heading(
        state.selected_row,
        5,
        "Action button",
        selection_changed,
        accent_color,
    );
    igButton(
        b"Run preview\0".as_ptr().cast(),
        ImVec2_c { x: 150.0, y: 32.0 },
    );
    igSameLine(0.0, 12.0);
    text(&format!(
        "{} preview actions",
        state.demo_button_press_count
    ));
    igSeparator();
    widget_heading(
        state.selected_row,
        6,
        "Notification / status badge",
        selection_changed,
        accent_color,
    );
    if state.demo_notification_visible {
        status_icon(menu_color(0.30, 0.85, 0.58, 1.0), false);
        colored_text(
            "SUCCESS   Your preview is ready",
            menu_color(0.30, 0.85, 0.58, 1.0),
        );
    } else {
        text("Notification hidden");
    }
    igSeparator();
    widget_heading(
        state.selected_row,
        7,
        "Icon / color palette",
        selection_changed,
        accent_color,
    );
    for (color_label, icon_color) in [
        ("Ready", menu_color(0.30, 0.85, 0.58, 1.0)),
        ("Info", menu_color(0.35, 0.65, 1.0, 1.0)),
        ("Warning", menu_color(1.0, 0.73, 0.30, 1.0)),
        ("Error", menu_color(0.98, 0.38, 0.44, 1.0)),
    ] {
        status_icon(icon_color, false);
        colored_text(color_label, icon_color);
    }
}

/// Draws a controller-driven menu without handing input focus to the shared ImGui host.
unsafe extern "C" fn draw_network_status_overlay() {
    let context = HOST_IMGUI_CONTEXT_POINTER.load(Ordering::Acquire);
    if context.is_null() {
        return;
    }
    let Ok(mut state_guard) = MENU_STATE.try_lock() else {
        return;
    };
    let Some(state) = state_guard.as_mut() else {
        return;
    };
    let previous_selection = (state.page, state.selected_row);
    if state.navigate(controller_buttons(
        state.configuration.overlay_controller_player_index,
    )) {
        let result = SAVE_SENDER.try_lock().ok().and_then(|sender| {
            sender
                .as_ref()
                .map(|sender| sender.try_send(state.configuration))
        });
        if let Ok(mut status) = crate::settings_storage::SAVE_STATUS.try_lock() {
            *status = match result {
                Some(Ok(())) => "Saving to SD card...".into(),
                _ => "Save unavailable/busy; changes remain in memory. Try again.".into(),
            };
        }
    }
    if !state.visible {
        return;
    }
    igSetCurrentContext(context.cast());
    let appearance = state.configuration.menu;
    let accent = match appearance.accent_color {
        1 => (0.35, 0.65, 1.0),
        2 => (0.72, 0.50, 1.0),
        3 => (1.0, 0.73, 0.30),
        _ => (0.25, 0.88, 0.75),
    };
    // Every push is paired with a pop so other plugins retain their own host theme.
    igPushStyleColor_Vec4(
        ImGuiCol_WindowBg as _,
        ImVec4_c {
            x: 0.018,
            y: 0.020,
            z: 0.026,
            w: appearance.opacity,
        },
    );
    igPushStyleColor_Vec4(
        ImGuiCol_Text as _,
        ImVec4_c {
            x: 0.91,
            y: 0.94,
            z: 0.98,
            w: 1.0,
        },
    );
    igPushStyleColor_Vec4(
        ImGuiCol_CheckMark as _,
        ImVec4_c {
            x: accent.0,
            y: accent.1,
            z: accent.2,
            w: 1.0,
        },
    );
    igPushStyleColor_Vec4(
        ImGuiCol_SliderGrab as _,
        ImVec4_c {
            x: accent.0,
            y: accent.1,
            z: accent.2,
            w: 1.0,
        },
    );
    igPushStyleColor_Vec4(
        ImGuiCol_PlotHistogram as _,
        ImVec4_c {
            x: accent.0,
            y: accent.1,
            z: accent.2,
            w: 1.0,
        },
    );
    let accent_color = menu_color(accent.0, accent.1, accent.2, 1.0);
    for (style_slot, style_color) in [
        (ImGuiCol_ChildBg, menu_color(0.045, 0.048, 0.060, 1.0)),
        (ImGuiCol_FrameBg, menu_color(0.09, 0.10, 0.12, 1.0)),
        (ImGuiCol_Button, menu_color(0.11, 0.12, 0.15, 1.0)),
        (ImGuiCol_Border, menu_color(0.18, 0.19, 0.23, 0.65)),
        (ImGuiCol_Separator, menu_color(0.18, 0.19, 0.23, 0.65)),
    ] {
        igPushStyleColor_Vec4(style_slot as _, style_color);
    }
    igPushStyleVar_Vec2(
        ImGuiStyleVar_ItemSpacing as _,
        ImVec2_c { x: 12.0, y: 10.0 },
    );
    igPushStyleVar_Vec2(
        ImGuiStyleVar_FramePadding as _,
        ImVec2_c { x: 12.0, y: 7.0 },
    );
    igPushStyleVar_Float(ImGuiStyleVar_ChildRounding as _, 10.0);
    igPushStyleVar_Float(ImGuiStyleVar_WindowRounding as _, appearance.rounding);
    igPushStyleVar_Float(ImGuiStyleVar_FrameRounding as _, 7.0);
    igPushStyleVar_Vec2(
        ImGuiStyleVar_WindowPadding as _,
        ImVec2_c { x: 22.0, y: 20.0 },
    );
    // Keep the window fully inside the standard 1280x720 canvas even with saved offsets.
    igSetNextWindowPos(
        ImVec2_c {
            x: appearance.position_x.min(1280.0 - appearance.width),
            y: appearance.position_y.min(720.0 - appearance.height),
        },
        ImGuiCond_Always as _,
        ImVec2_c { x: 0.0, y: 0.0 },
    );
    igSetNextWindowSize(
        ImVec2_c {
            x: appearance.width,
            y: appearance.height,
        },
        ImGuiCond_Always as _,
    );
    if igBegin(
        b"AutoSmash starter menu\0".as_ptr().cast(),
        std::ptr::null_mut(),
        READ_ONLY_OVERLAY_WINDOW_FLAGS,
    ) {
        status_icon(accent_color, true);
        colored_text("AUTOSMASH  /  STARTER STUDIO", accent_color);
        colored_text(
            crate::menu::PAGE_NAMES[state.page],
            menu_color(0.92, 0.94, 0.98, 1.0),
        );
        igSeparator();
        // Compact page labels wrap instead of overflowing narrow saved window sizes.
        for (page_index, page_label) in ["LINK", "DATA", "WIDGETS", "STYLE", "ABOUT"]
            .into_iter()
            .enumerate()
        {
            if page_index != 0 && page_index != 3 {
                igSameLine(0.0, 12.0);
            }
            colored_text(
                &format!(
                    "{} {page_label}",
                    if state.page == page_index { ">" } else { " " }
                ),
                if state.page == page_index {
                    accent_color
                } else {
                    menu_color(0.48, 0.51, 0.57, 1.0)
                },
            );
        }
        let content_visible = igBeginChild_Str(
            b"page-content\0".as_ptr().cast(),
            ImVec2_c { x: 0.0, y: -60.0 },
            0,
            0,
        );
        if previous_selection.0 != state.page {
            igSetScrollY(0.0);
        }
        if state.content_scroll_steps != 0 {
            igSetScrollY((igGetScrollY() + state.content_scroll_steps as f32 * 60.0).max(0.0));
            state.content_scroll_steps = 0;
        }
        if content_visible {
            match state.page {
            0 => {
                section_heading("CONNECTION", "Always-on transport / local network", accent_color);
                let metrics_snapshot = crate::transport::CONNECTION_METRICS.try_lock().ok().map(|metrics| metrics.clone());
                if let Some(metrics) = metrics_snapshot {
                    let connected = metrics.last_received_packet_instant.is_some_and(|received| received.elapsed() < std::time::Duration::from_secs(3));
                    let connection_color = if connected { menu_color(0.30, 0.85, 0.58, 1.0) } else { menu_color(1.0, 0.73, 0.30, 1.0) };
                    status_icon(connection_color, false);
                    colored_text(if connected { "LIVE / BOTH DIRECTIONS" } else { "WAITING FOR DESKTOP" }, connection_color);
                    text(&metrics.worker_status_message);
                    let switch_address = metrics.switch_local_ipv4_address.map_or_else(|| "Unavailable / network offline".into(), |address| address.to_string());
                    let desktop_address = metrics.active_computer_address.map_or_else(|| "No desktop connected".into(), |address| address.ip().to_string());
                    let available_width = igGetContentRegionAvail().x;
                    value_card("SWITCH LAN IP / :4244", &switch_address, available_width, accent_color);
                    value_card("DESKTOP / :4245", &desktop_address, available_width, menu_color(0.70, 0.55, 1.0, 1.0));
                    section_heading("STREAM HEALTH", "Fresh snapshots continue while this menu is hidden.", accent_color);
                    let half_width = (available_width - 12.0) * 0.5;
                    value_card("SENT", &metrics.successfully_sent_packet_count.to_string(), half_width, accent_color);
                    igSameLine(0.0, 12.0);
                    value_card("RECEIVED", &metrics.accepted_received_packet_count.to_string(), half_width, accent_color);
                    let round_trip = metrics.latest_round_trip_milliseconds.map_or_else(|| "Waiting".into(), |delay| format!("{delay:.2} ms"));
                    let jitter = metrics.latest_jitter_milliseconds.map_or_else(|| "Waiting".into(), |delay| format!("{delay:.2} ms"));
                    value_card("ROUND TRIP", &round_trip, half_width, accent_color);
                    igSameLine(0.0, 12.0);
                    value_card("JITTER", &jitter, half_width, accent_color);
                    text(&format!("Target: {} packets/sec | Gaps: {}\nReordered: {} | Rejected: {}", metrics.outgoing_packets_per_second, metrics.observed_sequence_gap_count, metrics.reordered_or_duplicate_packet_count, metrics.rejected_packet_count));
                } else { text("Connection snapshot busy; refreshing next frame."); }
            }
            1 => {
                section_heading("OBSERVATIONS", "Read-only snapshots / no gameplay writes", accent_color);
                if let Ok(context) = crate::observation::GAME_CONTEXT_OBSERVATION.try_lock() {
                    match context.filter(|sample| sample.sampled_instant.elapsed() <= crate::observation::OBSERVATION_MAXIMUM_AGE) {
                        Some(context) => text(&format!("Stage native ID: {} | ready/go: {} | results: {}\nFighter entries: {}", context.stage_identifier, context.ready_go, context.result_mode, context.fighter_entry_count)),
                        None => text("Game context unavailable; exact menu is not identified."),
                    }
                }
                if let Ok(samples) = crate::observation::FIGHTER_OBSERVATIONS.try_lock() {
                    for sample in samples.iter().flatten().filter(|sample| sample.sampled_instant.elapsed() <= crate::observation::OBSERVATION_MAXIMUM_AGE).take(4) {
                        let fighter = sample.observation;
                        text(&format!("P{} | kind ID {} | damage {:.1}% | stocks {:?}\nPosition {:.1}, {:.1} | status ID {} | situation ID {}", fighter.player_entry_identifier + 1,
                            fighter.fighter_kind, fighter.damage_percent, fighter.remaining_stocks,
                            fighter.position_x, fighter.position_y, fighter.status_kind, fighter.situation_kind));
                    }
                }
                text("Raw native IDs are identified here; readable mappings are on desktop.");
            }
            2 => draw_widget_gallery(state, previous_selection != (state.page, state.selected_row), accent_color),
            3 => {
                section_heading("APPEARANCE", "Customize your workspace / explicit save to SD", accent_color);
                let menu = state.configuration.menu;
                let values = [format!("{:.0} px", menu.width), format!("{:.0} px", menu.height),
                    format!("{:.0} px", menu.position_x), format!("{:.0} px", menu.position_y),
                    format!("{:.0}%", menu.opacity * 100.0), format!("{:.0} px", menu.rounding),
                    ["Teal", "Blue", "Violet", "Amber"][menu.accent_color as usize].into(),
                    "Left/right to save".into(), "Left/right to reset".into()];
                for (row, name) in crate::menu::SETTING_NAMES.iter().enumerate() {
                    widget_heading(state.selected_row, row, name, previous_selection != (state.page, state.selected_row), accent_color);
                    colored_text(&values[row], menu_color(0.56, 0.59, 0.65, 1.0));
                }
                text(if state.dirty { "Unsaved appearance changes" } else { "No newly edited appearance changes" });
                if let Ok(status) = crate::settings_storage::SAVE_STATUS.try_lock() { text(&status); }
            }
            _ => text("Standalone Skyline + Dear ImGui starter\nASMS v1 / ASCT v1 / ASOB v2\nRead-only observations; no controller output writes.\nMenu settings: sd:/ultimate/autosmash/config.toml\nTransport settings load at startup.\nMenu buttons also reach Smash; use carefully outside menus.\nNo exact menu/CSS identification or complete item tracking."),
        }
        }
        igEndChild();
        igSeparator();
        colored_text(
            "Minus: hide/show   R3: page   D-pad: select/change",
            menu_color(0.65, 0.68, 0.74, 1.0),
        );
        colored_text(
            &format!(
                "{:02} / {:02}   Input also reaches Smash",
                state.page + 1,
                crate::menu::PAGE_NAMES.len()
            ),
            menu_color(0.48, 0.51, 0.57, 1.0),
        );
    }
    igEnd();
    igPopStyleVar(6);
    igPopStyleColor(10);
}

/// Shares the existing renderer context; a bounded save worker owns SD-card writes.
pub fn install(configuration: crate::configuration::TransportConfiguration) {
    if let Ok(mut state) = MENU_STATE.lock() {
        *state = Some(crate::menu::MenuState::new(configuration));
    }
    match crate::settings_storage::start_save_worker() {
        Ok(sender) => {
            if let Ok(mut slot) = SAVE_SENDER.lock() {
                *slot = Some(sender);
            }
        }
        Err(error) => {
            if let Ok(mut status) = crate::settings_storage::SAVE_STATUS.lock() {
                *status = format!("Settings worker unavailable: {error}");
            }
        }
    }
    imgui_api::imgui_setup_context(receive_host_drawing_context);
    imgui_api::imgui_smash_add_on_draw_frame(
        draw_network_status_overlay as *const std::ffi::c_void,
    );
}
