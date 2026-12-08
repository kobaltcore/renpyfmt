//! Built-in Screen Language displayables and their property groups.
//!
//! The declarations mirror sl2/sldisplayables.py and sl2/slproperties.py.
//! icon and iconbutton are registered by the bundled common scripts.
use super::super::atl::is_property;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Children {
    None,
    One,
    Many,
}

#[derive(Clone, Copy)]
pub(super) struct Displayable {
    pub(super) positionals: usize,
    pub(super) children: Children,
    pub(super) layout: bool,
    default_properties: bool,
    keywords: &'static str,
    styles: &'static str,
    groups: &'static [Group],
}

#[derive(Clone, Copy)]
enum Group {
    Window,
    Button,
    Text,
    Box,
    Grid,
    Bar,
    TextContent,
    Viewport,
    Atl,
    PublicAtl,
    IconContent,
}

const UI: &str = "at id style style_group style_prefix style_suffix focus default default_focus tooltip group_alt extra_alt";
const POSITION: &str = "anchor xanchor yanchor pos xpos ypos align xalign yalign offset xoffset yoffset maximum xmaximum ymaximum minimum xminimum yminimum area clipping xfill yfill xcenter ycenter xycenter xsize ysize xysize alt debug";
const TEXT: &str = "antialias vertical black_color bold color drop_shadow drop_shadow_color emoji_font first_indent font font_features size hyperlink_functions italic justify kerning language layout line_leading line_overlap_split line_spacing minwidth min_width newline_indent outlines outline_scaling prefer_emoji rest_indent ruby_style shaper slow_cps slow_cps_multiplier slow_abortable strikethrough textalign textshader text_align text_y_fudge underline hinting adjust_spacing mipmap axis instance";
const MARGIN: &str = "left_margin right_margin bottom_margin top_margin xmargin ymargin margin";
const WINDOW: &str = "background foreground size_group modal left_padding right_padding top_padding bottom_padding xpadding ypadding padding";
const BUTTON_KEYWORDS: &str =
    "action clicked hovered unhovered alternate selected sensitive keysym alternate_keysym";
const BUTTON_STYLES: &str =
    "sound mouse focus_mask child keyboard_focus keyboard_focus_insets key_events";
const BAR: &str = "bar_vertical bar_invert bar_resizing left_gutter right_gutter top_gutter bottom_gutter left_bar right_bar top_bar bottom_bar base_bar thumb thumb_align thumb_shadow thumb_offset mouse unscrollable keyboard_focus";
const BOX: &str = "box_align box_justify box_layout box_wrap box_wrap_spacing box_reverse justify order_reverse spacing first_spacing fit_first xfit yfit";
const VIEWPORT_KEYWORDS: &str = "child_size mousewheel arrowkeys pagekeys draggable edgescroll xadjustment yadjustment xinitial yinitial scrollbars spacing transpose";
const STATE_PREFIXES: &[&str] = &[
    "",
    "insensitive_",
    "hover_",
    "idle_",
    "activate_",
    "selected_",
    "selected_insensitive_",
    "selected_hover_",
    "selected_idle_",
    "selected_activate_",
];

pub(super) fn contains(words: &str, name: &str) -> bool {
    words.split_ascii_whitespace().any(|word| word == name)
}

fn style_matches(name: &str, styles: &str) -> bool {
    STATE_PREFIXES.iter().any(|prefix| {
        name.strip_prefix(prefix)
            .is_some_and(|property| contains(styles, property))
    })
}

fn prefixed_styles(name: &str, prefix: &str, styles: &str) -> bool {
    name.strip_prefix(prefix)
        .is_some_and(|property| style_matches(property, styles))
}

impl Group {
    fn accepts(self, name: &str) -> bool {
        match self {
            Self::Window => style_matches(name, WINDOW) || style_matches(name, MARGIN),
            Self::Button => contains(BUTTON_KEYWORDS, name) || style_matches(name, BUTTON_STYLES),
            Self::Text => name == "safe" || style_matches(name, TEXT),
            Self::Box => style_matches(name, BOX),
            Self::Grid => {
                style_matches(name, "spacing xspacing yspacing") || style_matches(name, MARGIN)
            }
            Self::Bar => style_matches(name, BAR),
            Self::TextContent => {
                name == "text_safe"
                    || prefixed_styles(name, "text_", TEXT)
                    || prefixed_styles(name, "text_", POSITION)
            }
            Self::Viewport => {
                contains(VIEWPORT_KEYWORDS, name)
                    || style_matches(name, "xminimum yminimum")
                    || prefixed_styles(name, "side_", "spacing")
                    || ["side_", "viewport_", "scrollbar_", "vscrollbar_"]
                        .iter()
                        .any(|prefix| prefixed_styles(name, prefix, POSITION))
                    || ["scrollbar_", "vscrollbar_"]
                        .iter()
                        .any(|prefix| prefixed_styles(name, prefix, BAR))
            }
            Self::IconContent => {
                prefixed_styles(name, "icon_", POSITION) || prefixed_styles(name, "icon_", "color")
            }
            Self::Atl | Self::PublicAtl => STATE_PREFIXES.iter().any(|prefix| {
                name.strip_prefix(prefix).is_some_and(|property| {
                    (!matches!(self, Self::PublicAtl) || !property.starts_with('_'))
                        && is_property(property)
                })
            }),
        }
    }
}

impl Displayable {
    pub(super) fn accepts(&self, name: &str) -> bool {
        contains(self.keywords, name)
            || style_matches(name, self.styles)
            || self.groups.iter().any(|group| group.accepts(name))
            || (self.default_properties && (contains(UI, name) || style_matches(name, POSITION)))
            || contains("arguments properties", name)
            || (self.layout && name == "prefer_screen_to_id")
    }
}

pub(super) fn displayable(name: &str) -> Option<Displayable> {
    use Children::{Many, None as Leaf, One};
    use Group::*;

    let (positionals, children, keywords, styles, groups): (_, _, _, _, &[Group]) = match name {
        "null" => (0, Leaf, "width height", "", &[]),
        "text" => (1, Leaf, "slow slow_done substitute scope", "", &[Text]),
        "hbox" | "vbox" | "fixed" => (0, Many, "", "", &[Box]),
        "grid" => (
            2,
            Many,
            "transpose allow_underfull right_to_left bottom_to_top",
            "",
            &[Grid],
        ),
        "side" => (1, Many, "", "spacing", &[]),
        "_ime_candidates_placer" => (0, One, "", "", &[]),
        "window" | "frame" => (0, One, "", "", &[Window]),
        "key" => (1, Leaf, "action activate_sound capture", "", &[]),
        "timer" => (1, Leaf, "action repeat modal", "", &[]),
        "input" => (
            0,
            Leaf,
            "default length allow exclude copypaste prefix suffix changed pixel_width value mask caret_blink multiline action arrowkeys",
            "caret",
            &[Text],
        ),
        "button" => (0, One, "", "", &[Window, Button]),
        "imagebutton" => (
            0,
            Leaf,
            "auto idle hover insensitive selected_idle selected_hover selected_insensitive image_style",
            "",
            &[Window, Button],
        ),
        "textbutton" => (
            1,
            Leaf,
            "text_style substitute scope",
            "",
            &[Window, Button, TextContent],
        ),
        "label" => (1, Leaf, "text_style substitute", "", &[Window, TextContent]),
        "bar" | "vbar" => (
            0,
            Leaf,
            "adjustment range value changed hovered unhovered released action",
            "",
            &[Bar],
        ),
        "viewport" => (0, One, "", "", &[Viewport]),
        "vpgrid" => (0, Many, "rows cols allow_underfull", "", &[Viewport, Grid]),
        "imagemap" => (
            0,
            Many,
            "ground hover insensitive idle selected_hover selected_idle selected_insensitive auto alpha cache",
            "",
            &[Box],
        ),
        "hotspot" => (1, One, "", "", &[Window, Button]),
        "hotbar" => (1, Leaf, "adjustment range value", "", &[Bar]),
        "transform" => (0, One, "at id", "", &[Atl]),
        "add" | "image" => (1, Leaf, "at id alt", "", &[PublicAtl]),
        "drag" => (
            0,
            One,
            "activated drag_name draggable droppable drag_raise dragging dragged dropped drop_allowable drag_handle drag_joined drag_offscreen clicked hovered unhovered snapped focus_mask mouse_drop alternate",
            "child sound",
            &[],
        ),
        "draggroup" => (0, Many, "min_overlap", "", &[]),
        "mousearea" => (0, Leaf, "hovered unhovered", "focus_mask", &[]),
        "on" => (1, Leaf, "action", "", &[]),
        "nearrect" => (
            0,
            One,
            "rect focus prefer_top preferred_side invert_offsets",
            "",
            &[],
        ),
        "dismiss" => (0, Leaf, "action modal keysym", "alt sound", &[]),
        "areapicker" => (
            0,
            One,
            "rows cols position changed finished persist",
            "",
            &[],
        ),
        "icon" => (1, Many, "", "color", &[]),
        "iconbutton" => (
            0,
            One,
            "caption",
            "",
            &[Window, Button, TextContent, IconContent],
        ),
        _ => return None,
    };
    Some(Displayable {
        positionals,
        children,
        layout: name != "iconbutton",
        default_properties: !matches!(name, "add" | "image" | "transform" | "iconbutton"),
        keywords,
        styles,
        groups,
    })
}
