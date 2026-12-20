pub mod bindings {
    use super::*;
    #[derive(Clone, Copy)]
    pub struct ImVec2_c {
        pub x: f32,
        pub y: f32,
    }
    #[derive(Clone, Copy)]
    pub struct ImVec4_c {
        pub x: f32,
        pub y: f32,
        pub z: f32,
        pub w: f32,
    }
    pub const ImGuiCond_Always: i32 = 1;
    pub const ImGuiStyleVar_WindowPadding: i32 = 0;
    pub const ImGuiCol_Text: i32 = 0;
    pub const ImGuiCol_WindowBg: i32 = 1;
    pub const ImGuiCol_Border: i32 = 2;
    pub const ImGuiCol_Separator: i32 = 3;
    pub const ImGuiCol_FrameBg: i32 = 4;
    pub const ImGuiCol_PlotHistogram: i32 = 5;
    pub const ImGuiCol_TableRowBgAlt: i32 = 6;
    pub const ImGuiCol_CheckMark: i32 = 7;
    pub const ImGuiCol_Button: i32 = 8;
    pub const ImGuiCol_Header: i32 = 9;
    pub const ImGuiCol_SliderGrab: i32 = 10;
    pub const ImGuiCol_PopupBg: i32 = 11;
    pub const ImGuiCol_TextDisabled: i32 = 12;
    pub const ImGuiCol_ChildBg: i32 = 13;
    pub const ImGuiSliderFlags_NoInput: i32 = 128;
    pub const ImGuiStyleVar_FrameRounding: i32 = 5;
    pub const ImGuiStyleVar_GrabRounding: i32 = 6;
    pub const ImGuiStyleVar_WindowRounding: i32 = 1;
    pub const ImGuiStyleVar_WindowBorderSize: i32 = 2;
    pub const ImGuiStyleVar_ItemSpacing: i32 = 3;
    pub const ImGuiStyleVar_FramePadding: i32 = 4;
    pub const ImGuiWindowFlags_NoBackground: i32 = 128;
    pub const ImGuiTableFlags_RowBg: i32 = 1;
    pub const ImGuiTableFlags_BordersInnerH: i32 = 2;
    pub const ImGuiTableFlags_BordersInnerV: i32 = 4;
    pub const ImGuiTableFlags_SizingStretchSame: i32 = 4 << 13;
    pub const ImGuiTableFlags_SizingStretchProp: i32 = 3 << 13;
    pub const ImGuiTableColumnFlags_WidthStretch: i32 = 1 << 3;
    pub unsafe fn igGetTextLineHeight() -> f32 {
        TRACE.with(|t| t.borrow().font_sizes.last().copied().unwrap_or(16.0))
    }
    pub unsafe fn igTableSetupColumn(_: *const c_char, _: i32, weight: f32, _: u32) {
        record(|t| t.table_weights.last_mut().unwrap().push(weight));
    }
    pub unsafe fn igPushStyleVar_Float(_: i32, _: f32) {
        record(|t| {
            t.vars += 1;
            t.spacing_stack.push(t.spacing);
        });
    }
    pub unsafe fn igSeparator() {
        record(|t| {
            let spacing = t.spacing;
            if let Some(r) = t.regions.last_mut() {
                r.y += spacing + 1.0;
            }
        });
    }
    pub unsafe fn igSpacing() {
        record(|t| {
            let spacing = t.spacing;
            if let Some(r) = t.regions.last_mut() {
                r.y += spacing;
            }
        });
    }
    pub unsafe fn igBullet() {}
    pub unsafe fn igIndent(_: f32) {}
    pub unsafe fn igUnindent(_: f32) {}
    pub unsafe fn igPushID_Int(_: i32) {
        record(|t| t.ids += 1);
    }
    pub unsafe fn igPopID() {
        record(|t| {
            t.ids -= 1;
            assert!(t.ids >= 0);
        });
    }
    pub unsafe fn igGetContentRegionAvail() -> ImVec2_c {
        TRACE.with(|t| {
            let t = t.borrow();
            t.regions
                .last()
                .map_or(ImVec2_c { x: 600.0, y: 400.0 }, |r| ImVec2_c {
                    x: r.width,
                    y: (r.height - r.y).max(0.0),
                })
        })
    }
    pub unsafe fn igGetCursorPosX() -> f32 {
        0.0
    }
    pub unsafe fn igSetCursorPosX(_: f32) {}
    pub unsafe fn igGetCursorScreenPos() -> ImVec2_c {
        ImVec2_c {
            x: 0.0,
            y: igGetCursorPosY(),
        }
    }
    pub unsafe fn igGetCursorPosY() -> f32 {
        TRACE.with(|t| t.borrow().regions.last().map_or(0.0, |r| r.y))
    }
    pub unsafe fn igGetScrollMaxY() -> f32 {
        TRACE.with(|t| t.borrow().regions.last().map_or(0.0, |r| (r.content_max_y - r.height).max(0.0)))
    }
    pub unsafe fn igGetScrollY() -> f32 {
        TRACE.with(|t| t.borrow().regions.last().map_or(0.0, |r| r.scroll))
    }
    pub unsafe fn igSetScrollY(y: f32) {
        record(|t| {
            if let Some(r) = t.regions.last_mut() {
                r.scroll = y;
            }
        });
    }
    pub unsafe fn igSetScrollHereY(_: f32) {
        record(|t| {
            if let Some(r) = t.regions.last_mut() {
                r.scroll = ((r.last_start + r.last_end - r.height) * 0.5).max(0.0);
            }
        });
    }
    pub unsafe fn igGetTextLineHeightWithSpacing() -> f32 {
        TRACE.with(|t| {
            let t = t.borrow();
            t.font_sizes.last().copied().unwrap_or(16.0) + t.spacing
        })
    }
    pub unsafe fn igGetFrameHeight() -> f32 {
        TRACE.with(|t| t.borrow().font_sizes.last().copied().unwrap_or(16.0) + 4.0)
    }
    pub unsafe fn igGetWindowPos() -> ImVec2_c {
        TRACE.with(|t| {
            let position = t.borrow().position;
            ImVec2_c {
                x: position[0],
                y: position[1],
            }
        })
    }
    pub unsafe fn igGetWindowHeight() -> f32 {
        TRACE.with(|t| {
            let t = t.borrow();
            t.regions
                .last()
                .map_or(t.window_size[1], |region| region.height)
        })
    }
    pub unsafe fn igGetWindowDrawList() -> *mut c_void {
        std::ptr::null_mut()
    }
    pub unsafe fn igGetColorU32_Vec4(_: ImVec4_c) -> u32 {
        0
    }
    pub unsafe fn ImDrawList_AddCircleFilled(
        _: *mut c_void,
        center: ImVec2_c,
        radius: f32,
        _: u32,
        _: i32,
    ) {
        assert!(center.x.is_finite() && center.y.is_finite() && radius.is_finite() && radius > 0.0);
    }
    pub unsafe fn ImDrawList_AddRectFilled(
        _: *mut c_void,
        a: ImVec2_c,
        b: ImVec2_c,
        _: u32,
        _: f32,
        _: i32,
    ) {
        assert!(a.x.is_finite() && a.y.is_finite() && b.x.is_finite() && b.y.is_finite());
        assert!(b.x >= a.x && b.y >= a.y);
        record(|t| t.rectangles += 1);
    }
    pub unsafe fn igCalcTextSize(
        text: *const c_char,
        _: *const c_char,
        _: bool,
        wrap: f32,
    ) -> ImVec2_c {
        let size = TRACE.with(|t| t.borrow().font_sizes.last().copied().unwrap_or(16.0));
        let text = CStr::from_ptr(text).to_str().unwrap();
        let rows = text
            .lines()
            .map(|line| {
                (line.chars().count() as f32 * size * 0.55 / wrap.max(1.0))
                    .ceil()
                    .max(1.0)
            })
            .sum::<f32>()
            .max(1.0);
        ImVec2_c {
            x: (text.chars().count() as f32 * size * 0.55).min(wrap),
            y: rows * size,
        }
    }
    pub unsafe fn igBeginChild_Str(
        name: *const c_char,
        size: ImVec2_c,
        _: i32,
        flags: i32,
    ) -> bool {
        assert!(size.y >= 0.0 && size.y.is_finite());
        assert_ne!(flags & ImGuiWindowFlags_NoInputs, 0);
        let avail = igGetContentRegionAvail();
        let mut shown = false;
        record(|t| {
            // ImGui places a same-line child at the previous item's top and
            // advances the parent by the taller of the adjacent children.
            if t.same_line {
                if let Some(parent) = t.regions.last_mut() {
                    parent.y = parent.last_start;
                }
                t.same_line = false;
                t.join_text = false;
            }
            t.children += 1;
            t.child_flags
                .push((CStr::from_ptr(name).to_str().unwrap().into(), flags));
            shown = !t.clip_children;
            t.regions.push(Region {
                name: CStr::from_ptr(name).to_str().unwrap().into(),
                width: if size.x > 0.0 { size.x } else { avail.x },
                height: if size.y > 0.0 { size.y } else { avail.y },
                ..Default::default()
            });
        });
        shown
    }
    pub unsafe fn igEndChild() {
        record(|t| {
            t.children -= 1;
            assert!(t.children >= 0);
            let child = t.regions.pop().unwrap();
            child.check_cursor_boundary();
            if let Some(parent) = t.regions.last_mut() {
                parent.last_start = parent.y;
                parent.last_end = (parent.y + child.height).max(parent.last_end);
                parent.submit_item(parent.last_end);
                parent.y = parent.last_end + t.spacing;
            }
            t.finished.push(child);
        });
    }
    pub unsafe fn igBeginTable(
        name: *const c_char,
        columns: i32,
        flags: i32,
        _: ImVec2_c,
        _: f32,
    ) -> bool {
        let mut shown = false;
        record(|t| {
            shown = !t.clip_tables;
            if shown {
                t.tables += 1;
                // Auto-resizing windows default to content-sized columns. On the
                // first frame, a width-dependent widget has no measured width.
                let content_sized = t.auto_resize_tables
                    && t.flags & ImGuiWindowFlags_AlwaysAutoResize != 0
                    && flags & (7 << 13) == 0;
                t.table_weights.push(Vec::new());
                t.table_names
                    .push(CStr::from_ptr(name).to_string_lossy().into_owned());
                let r = t.regions.last_mut().unwrap();
                let column_width = if content_sized {
                    1.0
                } else {
                    r.width / columns as f32
                };
                t.table_layout.push((r.y, r.y, r.width, column_width, 0));
                r.width = column_width;
            }
        });
        shown
    }
    pub unsafe fn igEndTable() {
        record(|t| {
            t.tables -= 1;
            assert!(t.tables >= 0);
            let (_, max, width, _, _) = t.table_layout.pop().unwrap();
            t.table_weights.pop();
            t.table_names.pop();
            let r = t.regions.last_mut().unwrap();
            r.check_cursor_boundary();
            r.y = r.y.max(max);
            r.submit_item(r.y);
            r.width = width;
        });
    }
    pub unsafe fn igTableNextRow(_: i32, _: f32) {
        record(|t| {
            if let Some((start, max, _, _, column)) = t.table_layout.last_mut() {
                let r = t.regions.last_mut().unwrap();
                r.check_cursor_boundary();
                *max = max.max(r.y);
                *start = *max;
                r.y = *start;
                *column = 0;
            }
        });
    }
    pub unsafe fn igTableNextColumn() -> bool {
        record(|t| {
            if let Some((start, max, width, default_width, column)) = t.table_layout.last_mut() {
                let r = t.regions.last_mut().unwrap();
                r.check_cursor_boundary();
                *max = max.max(r.y);
                if *column > 0 {
                    r.y = *start;
                }
                let weights = t.table_weights.last().unwrap();
                let index = *column as usize;
                r.width = if weights.is_empty() {
                    *default_width
                } else {
                    *width * weights[index % weights.len()] / weights.iter().sum::<f32>()
                };
                t.column_widths
                    .push((t.table_names.last().unwrap().clone(), index, r.width));
                *column += 1;
            }
        });
        true
    }
    pub unsafe fn igSetCursorPosY(y: f32) {
        record(|t| {
            if let Some(r) = t.regions.last_mut() {
                r.y = y;
                r.cursor_explicit = true;
            }
        });
    }
    pub unsafe fn igSetNextItemWidth(width: f32) {
        assert!(width.is_finite() && width > 0.0);
        record(|t| t.item_widths.push(width));
    }
    fn widget(kind: &'static str, height: f32) {
        record(|t| {
            if t.same_line {
                if let Some(region) = t.regions.last_mut() { region.y = region.last_start; }
                t.same_line = false;
                t.join_text = false;
            }
            t.widgets.push(kind);
            let spacing = t.spacing;
            if let Some(r) = t.regions.last_mut() {
                r.last_start = r.y;
                r.submit_item(r.y + height);
                r.y += height + spacing;
                r.last_end = r.y;
            }
        });
    }
    pub unsafe fn igDummy(size: ImVec2_c) {
        assert!(size.x.is_finite() && size.y.is_finite());
        widget("dummy", size.y);
    }
    pub unsafe fn igButton(_: *const c_char, size: ImVec2_c) -> bool {
        assert!(size.x > 0.0 && size.y > 0.0);
        record(|t| {
            t.button_bounds
                .push([size.x, size.y, t.regions.last().map_or(0.0, |r| r.y)])
        });
        widget("button", size.y);
        false
    }
    pub unsafe fn igBeginCombo(_: *const c_char, preview: *const c_char, _: i32) -> bool {
        record(|t| t.widgets.push("combo"));
        igTextUnformatted(preview, std::ptr::null());
        false
    }
    pub unsafe fn igEndCombo() {
        panic!("read-only combo must not open without controller state");
    }
    pub unsafe fn igBeginListBox(label: *const c_char, size: ImVec2_c) -> bool {
        record(|t| t.widgets.push("listbox"));
        let shown = igBeginChild_Str(label, size, 0, ImGuiWindowFlags_NoInputs);
        if !shown {
            igEndChild();
        }
        shown
    }
    pub unsafe fn igEndListBox() {
        igEndChild();
    }
    pub unsafe fn igSelectable_Bool(_: *const c_char, _: bool, _: i32, size: ImVec2_c) -> bool {
        widget("selectable", size.y);
        false
    }
    pub unsafe fn igSliderFloat(
        _: *const c_char,
        value: *mut f32,
        min: f32,
        max: f32,
        _: *const c_char,
        _: i32,
    ) -> bool {
        assert!((*value).is_finite() && (min..=max).contains(&*value));
        widget("slider", igGetTextLineHeightWithSpacing());
        false
    }
    pub unsafe fn igCheckbox(_: *const c_char, _: *mut bool) -> bool {
        widget("checkbox", igGetTextLineHeightWithSpacing());
        false
    }
    pub unsafe fn igProgressBar(fraction: f32, _: ImVec2_c, label: *const c_char) {
        assert!((0.0..=1.0).contains(&fraction));
        igTextUnformatted(label, std::ptr::null());
    }
    pub const ImGuiWindowFlags_NoDecoration: i32 = 1;
    pub const ImGuiWindowFlags_NoScrollbar: i32 = 2;
    pub const ImGuiWindowFlags_AlwaysAutoResize: i32 = 4;
    pub const ImGuiWindowFlags_NoSavedSettings: i32 = 8;
    pub const ImGuiWindowFlags_NoInputs: i32 = 16;
    pub const ImGuiWindowFlags_NoFocusOnAppearing: i32 = 32;
    pub const ImGuiWindowFlags_NoBringToFrontOnFocus: i32 = 64;
    pub unsafe fn igSetNextWindowPos(position: ImVec2_c, _: i32, _: ImVec2_c) {
        record(|t| t.position = [position.x, position.y]);
    }
    pub unsafe fn igSetNextWindowSize(size: ImVec2_c, _: i32) {
        record(|t| {
            t.width = size.x;
            t.window_size = [size.x, size.y];
        });
    }
    pub unsafe fn igSetNextWindowSizeConstraints(
        _: ImVec2_c,
        _: ImVec2_c,
        _: Option<unsafe extern "C" fn()>,
        _: *mut c_void,
    ) {
    }
    pub unsafe fn igPushStyleVar_Vec2(slot: i32, value: ImVec2_c) {
        record(|t| {
            t.style_vectors.push((slot, [value.x, value.y]));
            t.vars += 1;
            t.spacing_stack.push(t.spacing);
            if slot == ImGuiStyleVar_ItemSpacing {
                t.spacing = value.y;
            }
        });
    }
    pub unsafe fn igPopStyleVar(n: i32) {
        record(|t| {
            t.vars -= n;
            for _ in 0..n {
                t.spacing = t.spacing_stack.pop().unwrap();
            }
            assert!(t.vars >= 0);
        });
    }
    pub unsafe fn igPushStyleColor_Vec4(slot: i32, color: ImVec4_c) {
        record(|t| {
            t.colors += 1;
            if slot == ImGuiCol_WindowBg || slot == ImGuiCol_TableRowBgAlt {
                t.surfaces.push([color.x, color.y, color.z, color.w]);
            }
            t.color_stack.push((slot, color));
        });
    }
    pub unsafe fn igPopStyleColor(n: i32) {
        record(|t| {
            t.colors -= n;
            assert!(t.colors >= 0);
            for _ in 0..n {
                t.color_stack.pop().unwrap();
            }
        });
    }
    pub unsafe fn igPushFont(_: *mut c_void, size: f32) {
        record(|t| {
            t.fonts += 1;
            t.font_sizes.push(size);
            if t.smallest_font == 0.0 || size < t.smallest_font {
                t.smallest_font = size;
            }
        });
    }
    pub unsafe fn igPopFont() {
        record(|t| {
            t.fonts -= 1;
            t.font_sizes.pop();
            assert!(t.fonts >= 0);
        });
    }
    pub unsafe fn igPushTextWrapPos(_: f32) {
        record(|t| t.wraps += 1);
    }
    pub unsafe fn igPopTextWrapPos() {
        record(|t| {
            t.wraps -= 1;
            assert!(t.wraps >= 0);
        });
    }
    pub unsafe fn igBegin(name: *const c_char, _: *mut bool, flags: i32) -> bool {
        let mut open = false;
        record(|t| {
            t.begins += 1;
            t.windows.push((t.window_size, t.position));
            t.window_bounds.push((t.window_size, t.position));
            t.regions.push(Region {
                name: CStr::from_ptr(name).to_str().unwrap().into(),
                width: if t.window_size[0] > 0.0 {
                    t.window_size[0] - 32.0
                } else {
                    600.0
                },
                height: if t.window_size[1] > 0.0 {
                    t.window_size[1] - 24.0
                } else {
                    600.0
                },
                ..Default::default()
            });
            t.flags = flags;
            open = !t.collapse;
        });
        open
    }
    pub unsafe fn igEnd() {
        record(|t| {
            t.ends += 1;
            t.windows.pop();
            if let Some((size, position)) = t.windows.last().copied() {
                t.window_size = size;
                t.position = position;
            }
            if let Some(r) = t.regions.pop() {
                r.check_cursor_boundary();
                t.finished.push(r);
            }
        });
    }
    pub unsafe fn igSameLine(offset: f32, spacing: f32) {
        record(|t| {
            t.join_text = offset == 0.0 && spacing == 0.0;
            t.same_line = true;
        });
    }
    pub unsafe fn igTextUnformatted(text: *const c_char, end: *const c_char) {
        let s = if end.is_null() {
            CStr::from_ptr(text).to_str().unwrap().to_owned()
        } else {
            std::str::from_utf8(std::slice::from_raw_parts(
                text.cast(),
                end.offset_from(text) as usize,
            ))
            .unwrap()
            .to_owned()
        };
        record(|t| {
            let tint = t
                .color_stack
                .iter()
                .rev()
                .find(|(slot, _)| *slot == ImGuiCol_Text)
                .map(|(_, c)| [c.x, c.y, c.z, c.w])
                .unwrap_or([1.0; 4]);
            let font = t.font_sizes.last().copied().unwrap_or(16.0);
            if let Some(r) = t.regions.last_mut() {
                let rows = s
                    .lines()
                    .map(|line| {
                        (line.chars().count() as f32 * font * 0.55 / r.width.max(1.0))
                            .ceil()
                            .max(1.0)
                    })
                    .sum::<f32>()
                    .max(1.0);
                let height = rows * font;
                if t.same_line {
                    r.y = r.last_start;
                }
                r.last_start = r.y;
                r.last_end = r.y + height;
                r.submit_item(r.last_end);
                t.layout_text.push((r.name.clone(), s.clone(), r.y, height));
                if !t.join_text {
                    r.y += height + t.spacing;
                }
            }
            t.colored_text.push((s.clone(), tint));
            if t.join_text {
                t.text.last_mut().unwrap().push_str(&s);
            } else {
                t.text.push(s);
            }
            t.join_text = false;
            t.same_line = false;
        });
    }
}
