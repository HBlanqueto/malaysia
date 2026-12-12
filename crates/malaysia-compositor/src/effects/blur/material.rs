use ctdesign::{MATERIAL, MaterialThickness, Rgba};
use limitless::server::effects::limitless_effects_v1::limitless_visual_effect_v1::Material as Wire;

use crate::protocols::effects::Kind;

#[derive(Clone, Copy)]
pub struct Edge {
    pub near: f32,
    pub near_length: f32,
    pub far: f32,
    pub far_reach: f32,
}

#[derive(Clone, Copy)]
pub struct Material {
    pub blur: f32,
    pub saturation: f32,
    pub veil: Rgba,
    pub cap: f32,
    pub floor: f32,
    pub solid: Rgba,
    pub reduced: Rgba,
    pub edge: Option<Edge>,
    pub halvings: usize,
    pub mix: [f32; 4],
    pub fade: [f32; 4],
}

const HALVINGS: usize = 3;
const UNMIXED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
const UNFADED: [f32; 4] = [0.0; 4];

#[derive(Clone, Copy)]
pub struct Trim {
    pub rim: [f32; 3],
    pub glow_depth: f32,
    pub outline: Rgba,
    pub mark: [f32; 4],
    pub mark_lift: f32,
}

pub const NO_TRIM: Trim = Trim {
    rim: [0.0; 3],
    glow_depth: 0.0,
    outline: Rgba::TRANSPARENT,
    mark: [0.0; 4],
    mark_lift: 0.0,
};

const fn dock(mix: [f32; 4]) -> Material {
    Material {
        blur: MATERIAL.regular.blur,
        saturation: 1.0,
        veil: Rgba::TRANSPARENT,
        cap: 1.0,
        floor: 0.0,
        solid: Rgba::TRANSPARENT,
        reduced: Rgba::TRANSPARENT,
        edge: None,
        halvings: HALVINGS,
        mix,
        fade: UNFADED,
    }
}

pub const DOCK: [Material; 2] = [
    dock(ctdesign::DOCK_REDUCED_MIX_LIGHT),
    dock(ctdesign::DOCK_REDUCED_MIX_DARK),
];

pub const DOCK_TRIM: [Trim; 2] = [
    Trim {
        rim: ctdesign::DOCK_REDUCED_RIM_LIGHT,
        glow_depth: ctdesign::DOCK_REDUCED_RIM_GLOW_DEPTH,
        outline: ctdesign::DOCK_REDUCED_OUTLINE_LIGHT,
        mark: [0.0; 4],
        mark_lift: ctdesign::DOCK_REDUCED_SEPARATOR_LIGHT,
    },
    Trim {
        rim: ctdesign::DOCK_REDUCED_RIM_DARK,
        glow_depth: ctdesign::DOCK_REDUCED_RIM_GLOW_DEPTH,
        outline: ctdesign::DOCK_REDUCED_OUTLINE_DARK,
        mark: [0.0; 4],
        mark_lift: ctdesign::DOCK_REDUCED_SEPARATOR_DARK,
    },
];

pub const STRIP: Material = Material {
    blur: ctdesign::SPACES_STRIP_BLUR,
    saturation: ctdesign::SPACES_STRIP_SATURATION,
    veil: ctdesign::SPACES_STRIP_TINT,
    cap: ctdesign::SPACES_STRIP_CAP,
    floor: 0.0,
    solid: ctdesign::SPACES_STRIP_TINT,
    reduced: ctdesign::SPACES_STRIP_TINT,
    edge: None,
    halvings: HALVINGS,
    mix: UNMIXED,
    fade: UNFADED,
};

const SIDEBAR: [Material; 2] = [
    Material {
        blur: ctdesign::MATERIAL_SIDEBAR_BLUR,
        saturation: ctdesign::MATERIAL_SIDEBAR_SATURATION_LIGHT,
        veil: ctdesign::MATERIAL_SIDEBAR_TINT_LIGHT,
        cap: ctdesign::MATERIAL_SIDEBAR_CAP_LIGHT,
        floor: 0.0,
        solid: ctdesign::MATERIAL_SIDEBAR_INACTIVE_LIGHT,
        reduced: ctdesign::MATERIAL_SIDEBAR_REDUCED_LIGHT,
        edge: Some(Edge {
            near: ctdesign::MATERIAL_SIDEBAR_EDGE_NEAR_LIGHT,
            near_length: ctdesign::MATERIAL_SIDEBAR_EDGE_NEAR_LENGTH_LIGHT,
            far: ctdesign::MATERIAL_SIDEBAR_EDGE_FAR_LIGHT,
            far_reach: ctdesign::MATERIAL_SIDEBAR_EDGE_FAR_REACH,
        }),
        halvings: HALVINGS,
        mix: UNMIXED,
        fade: UNFADED,
    },
    Material {
        blur: ctdesign::MATERIAL_SIDEBAR_BLUR,
        saturation: ctdesign::MATERIAL_SIDEBAR_SATURATION_DARK,
        veil: ctdesign::MATERIAL_SIDEBAR_TINT_DARK,
        cap: 1.0,
        floor: ctdesign::MATERIAL_SIDEBAR_FLOOR_DARK,
        solid: ctdesign::MATERIAL_SIDEBAR_INACTIVE_DARK,
        reduced: ctdesign::MATERIAL_SIDEBAR_REDUCED_DARK,
        edge: Some(Edge {
            near: ctdesign::MATERIAL_SIDEBAR_EDGE_NEAR_DARK,
            near_length: ctdesign::MATERIAL_SIDEBAR_EDGE_NEAR_LENGTH_DARK,
            far: ctdesign::MATERIAL_SIDEBAR_EDGE_FAR_DARK,
            far_reach: ctdesign::MATERIAL_SIDEBAR_EDGE_FAR_REACH,
        }),
        halvings: HALVINGS,
        mix: UNMIXED,
        fade: UNFADED,
    },
];

const fn measured(
    blur: f32,
    saturation: [f32; 2],
    veils: [Rgba; 2],
    cap: [f32; 2],
    floor: [f32; 2],
    solids: [Rgba; 2],
    reduced: [Rgba; 2],
) -> [Material; 2] {
    [
        Material {
            blur,
            saturation: saturation[0],
            veil: veils[0],
            cap: cap[0],
            floor: floor[0],
            solid: solids[0],
            reduced: reduced[0],
            edge: None,
            halvings: HALVINGS,
            mix: UNMIXED,
            fade: UNFADED,
        },
        Material {
            blur,
            saturation: saturation[1],
            veil: veils[1],
            cap: cap[1],
            floor: floor[1],
            solid: solids[1],
            reduced: reduced[1],
            edge: None,
            halvings: HALVINGS,
            mix: UNMIXED,
            fade: UNFADED,
        },
    ]
}

const fn at(color: Rgba, tier: MaterialThickness) -> Rgba {
    Rgba {
        a: tier.opacity,
        ..color
    }
}

const MENU: [Material; 2] = measured(
    ctdesign::MATERIAL_MENU_BLUR,
    [
        ctdesign::MATERIAL_MENU_SATURATION_LIGHT,
        ctdesign::MATERIAL_MENU_SATURATION_DARK,
    ],
    [
        ctdesign::MATERIAL_MENU_TINT_LIGHT,
        ctdesign::MATERIAL_MENU_TINT_DARK,
    ],
    [
        ctdesign::MATERIAL_MENU_CAP_LIGHT,
        ctdesign::MATERIAL_MENU_CAP_DARK,
    ],
    [
        ctdesign::MATERIAL_MENU_FLOOR_LIGHT,
        ctdesign::MATERIAL_MENU_FLOOR_DARK,
    ],
    [
        ctdesign::MATERIAL_MENU_INACTIVE_LIGHT,
        ctdesign::MATERIAL_MENU_INACTIVE_DARK,
    ],
    [
        ctdesign::MATERIAL_MENU_REDUCED_LIGHT,
        ctdesign::MENU_DARK_OPAQUE.bg,
    ],
);

const POPOVER: [Material; 2] = measured(
    ctdesign::MATERIAL_POPOVER_BLUR,
    [
        ctdesign::MATERIAL_POPOVER_SATURATION_LIGHT,
        ctdesign::MATERIAL_POPOVER_SATURATION_DARK,
    ],
    [
        ctdesign::MATERIAL_POPOVER_TINT_LIGHT,
        ctdesign::MATERIAL_POPOVER_TINT_DARK,
    ],
    [
        ctdesign::MATERIAL_POPOVER_CAP_LIGHT,
        ctdesign::MATERIAL_POPOVER_CAP_DARK,
    ],
    [
        ctdesign::MATERIAL_POPOVER_FLOOR_LIGHT,
        ctdesign::MATERIAL_POPOVER_FLOOR_DARK,
    ],
    [
        ctdesign::MATERIAL_POPOVER_INACTIVE_LIGHT,
        ctdesign::MATERIAL_POPOVER_INACTIVE_DARK,
    ],
    [
        ctdesign::MATERIAL_POPOVER_REDUCED_LIGHT,
        ctdesign::MATERIAL_POPOVER_REDUCED_DARK,
    ],
);

const SHEET: [Material; 2] = measured(
    ctdesign::MATERIAL_SHEET_BLUR,
    [
        ctdesign::MATERIAL_SHEET_SATURATION_LIGHT,
        ctdesign::MATERIAL_SHEET_SATURATION_DARK,
    ],
    [
        ctdesign::MATERIAL_SHEET_TINT_LIGHT,
        ctdesign::MATERIAL_SHEET_TINT_DARK,
    ],
    [
        ctdesign::MATERIAL_SHEET_CAP_LIGHT,
        ctdesign::MATERIAL_SHEET_CAP_DARK,
    ],
    [
        ctdesign::MATERIAL_SHEET_FLOOR_LIGHT,
        ctdesign::MATERIAL_SHEET_FLOOR_DARK,
    ],
    [
        ctdesign::MATERIAL_SHEET_INACTIVE_LIGHT,
        ctdesign::MATERIAL_SHEET_INACTIVE_DARK,
    ],
    [
        ctdesign::MATERIAL_SHEET_REDUCED_LIGHT,
        ctdesign::MATERIAL_SHEET_REDUCED_DARK,
    ],
);

const ALERT: [Material; 2] = [
    SHEET[0],
    Material {
        veil: ctdesign::MATERIAL_ALERT_TINT_DARK,
        solid: ctdesign::MATERIAL_ALERT_TINT_DARK,
        reduced: ctdesign::MATERIAL_ALERT_TINT_DARK,
        ..SHEET[1]
    },
];

const HUD_WINDOW: [Material; 2] = measured(
    ctdesign::MATERIAL_HUD_WINDOW_BLUR,
    [
        ctdesign::MATERIAL_HUD_WINDOW_SATURATION_LIGHT,
        ctdesign::MATERIAL_HUD_WINDOW_SATURATION_DARK,
    ],
    [
        ctdesign::MATERIAL_HUD_WINDOW_TINT_LIGHT,
        ctdesign::MATERIAL_HUD_WINDOW_TINT_DARK,
    ],
    [
        ctdesign::MATERIAL_HUD_WINDOW_CAP_LIGHT,
        ctdesign::MATERIAL_HUD_WINDOW_CAP_DARK,
    ],
    [
        ctdesign::MATERIAL_HUD_WINDOW_FLOOR_LIGHT,
        ctdesign::MATERIAL_HUD_WINDOW_FLOOR_DARK,
    ],
    [
        ctdesign::MATERIAL_HUD_WINDOW_INACTIVE_LIGHT,
        ctdesign::MATERIAL_HUD_WINDOW_INACTIVE_DARK,
    ],
    [
        ctdesign::MATERIAL_HUD_WINDOW_REDUCED_LIGHT,
        ctdesign::MATERIAL_HUD_WINDOW_REDUCED_DARK,
    ],
);

const TOOL_TIP: [Material; 2] = measured(
    ctdesign::MATERIAL_TOOL_TIP_BLUR,
    [
        ctdesign::MATERIAL_TOOL_TIP_SATURATION_LIGHT,
        ctdesign::MATERIAL_TOOL_TIP_SATURATION_DARK,
    ],
    [
        ctdesign::MATERIAL_TOOL_TIP_TINT_LIGHT,
        ctdesign::MATERIAL_TOOL_TIP_TINT_DARK,
    ],
    [
        ctdesign::MATERIAL_TOOL_TIP_CAP_LIGHT,
        ctdesign::MATERIAL_TOOL_TIP_CAP_DARK,
    ],
    [
        ctdesign::MATERIAL_TOOL_TIP_FLOOR_LIGHT,
        ctdesign::MATERIAL_TOOL_TIP_FLOOR_DARK,
    ],
    [
        ctdesign::MATERIAL_TOOL_TIP_INACTIVE_LIGHT,
        ctdesign::MATERIAL_TOOL_TIP_INACTIVE_DARK,
    ],
    [
        ctdesign::MATERIAL_TOOL_TIP_REDUCED_LIGHT,
        ctdesign::MATERIAL_TOOL_TIP_REDUCED_DARK,
    ],
);

const GLASS: [Material; 2] = measured(
    MATERIAL.regular.blur,
    [1.0, 1.0],
    [
        ctdesign::TOOLGROUP_BG_LIGHT,
        at(ctdesign::TOOLGROUP_BG_DARK, MATERIAL.regular),
    ],
    [1.0, 1.0],
    [0.0, 0.0],
    [
        ctdesign::TOOLGROUP_BG_LIGHT_OPAQUE,
        ctdesign::TOOLGROUP_BG_DARK_OPAQUE,
    ],
    [
        ctdesign::TOOLGROUP_BG_LIGHT_OPAQUE,
        ctdesign::TOOLGROUP_BG_DARK_OPAQUE,
    ],
);

const INSPECTOR: [Material; 2] = measured(
    ctdesign::MATERIAL_INSPECTOR_BLUR,
    [ctdesign::MATERIAL_INSPECTOR_SATURATION; 2],
    [
        ctdesign::MATERIAL_INSPECTOR_TINT_LIGHT,
        ctdesign::MATERIAL_INSPECTOR_TINT_DARK,
    ],
    [1.0, 1.0],
    [0.0, 0.0],
    [
        ctdesign::MATERIAL_INSPECTOR_INACTIVE_LIGHT,
        ctdesign::GLASS_INSPECTOR_INACTIVE_DARK,
    ],
    [
        ctdesign::MATERIAL_INSPECTOR_REDUCED_LIGHT,
        ctdesign::MATERIAL_INSPECTOR_REDUCED_DARK,
    ],
);

const fn pocket(scale: f32, offset: f32, reduced: Rgba) -> Material {
    let opacity = 1.0 - scale;
    let level = offset / opacity;
    Material {
        blur: ctdesign::SCROLL_POCKET_BLUR,
        saturation: 1.0,
        veil: Rgba {
            r: level,
            g: level,
            b: level,
            a: opacity,
        },
        cap: 1.0,
        floor: 0.0,
        solid: Rgba::TRANSPARENT,
        reduced,
        edge: None,
        halvings: 1,
        mix: UNMIXED,
        fade: UNFADED,
    }
}

pub const SOFT_POCKET: [Material; 2] = [
    Material {
        veil: Rgba::TRANSPARENT,
        ..POCKET[0]
    },
    Material {
        veil: Rgba::TRANSPARENT,
        ..POCKET[1]
    },
];

pub const POCKET: [Material; 2] = [
    pocket(
        ctdesign::SCROLL_POCKET_SCALE_LIGHT,
        ctdesign::SCROLL_POCKET_OFFSET_LIGHT,
        ctdesign::BG_WINDOW_LIGHT,
    ),
    pocket(
        ctdesign::SCROLL_POCKET_SCALE_DARK,
        ctdesign::SCROLL_POCKET_OFFSET_DARK,
        ctdesign::BG_WINDOW_DARK,
    ),
];

impl Material {
    pub const fn flat(&self, transparency_reduced: bool) -> Rgba {
        if transparency_reduced {
            self.reduced
        } else {
            self.solid
        }
    }
}

pub fn material(kind: Kind, dark: bool) -> Material {
    (match kind {
        Kind::Material(Wire::Menu) => MENU,
        Kind::Material(Wire::Popover) => POPOVER,
        Kind::Material(Wire::Sheet) => SHEET,
        Kind::Material(Wire::HudWindow) => HUD_WINDOW,
        Kind::Material(Wire::ToolTip) => TOOL_TIP,
        Kind::Material(Wire::Inspector) => INSPECTOR,
        Kind::Material(Wire::Alert) => ALERT,
        Kind::Material(_) => SIDEBAR,
        Kind::Glass(_) => GLASS,
    })[usize::from(dark)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pocket_veil_maps_each_level_to_scale_times_level_plus_offset() {
        let tones = [
            (
                ctdesign::SCROLL_POCKET_SCALE_LIGHT,
                ctdesign::SCROLL_POCKET_OFFSET_LIGHT,
            ),
            (
                ctdesign::SCROLL_POCKET_SCALE_DARK,
                ctdesign::SCROLL_POCKET_OFFSET_DARK,
            ),
        ];
        for (material, (scale, offset)) in POCKET.iter().zip(tones) {
            let [veil, .., opacity] = material.veil.premultiplied();
            for level in [0.0, 0.3, 1.0] {
                assert!((veil + level * (1.0 - opacity) - (scale * level + offset)).abs() < 1e-6);
            }
        }
    }
}
